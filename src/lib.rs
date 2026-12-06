//! Litematica: a touch-friendly schematic outline preview for Starling 0.9.0.
mod litematic;

use mod_api::client::widgets::{Button, Outcome, WidgetId, Widgets};
use mod_api::{
    ClientHost, ClientTickPostEvent, Flow, Hooks, InputKeyEvent, KeyAction,
    ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenRenderPostEvent, SubmitCustomGeometryEvent, Text, WorldDepth, WorldLine,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MOD_ID: &str = "litematica";
const MAX_PREVIEW_BLOCKS: usize = 300;

#[derive(Default)]
struct PreviewState {
    blocks: Vec<[f64; 3]>,
    source_name: Option<String>,
    status: String,
}

struct UiState {
    widgets: Widgets,
    load: WidgetId,
    clear: WidgetId,
    close: WidgetId,
    close_requested: bool,
}

impl UiState {
    fn new() -> Self {
        let mut widgets = Widgets::new();
        let load = widgets.add_button(Button::new(
            [12.0, 42.0, 190.0, 22.0],
            Text::literal("Load first .litematic"),
        ));
        let clear = widgets.add_button(Button::new(
            [12.0, 70.0, 190.0, 22.0],
            Text::literal("Clear preview"),
        ));
        let close = widgets.add_button(Button::new(
            [12.0, 98.0, 190.0, 22.0],
            Text::literal("Close"),
        ));
        Self { widgets, load, clear, close, close_requested: false }
    }
}

pub struct Litematica {
    preview: Arc<Mutex<PreviewState>>,
    ui: Mutex<UiState>,
}

impl Default for Litematica {
    fn default() -> Self {
        Self {
            preview: Arc::new(Mutex::new(PreviewState::default())),
            ui: Mutex::new(UiState::new()),
        }
    }
}

fn load_first_schematic(state: &Arc<Mutex<PreviewState>>, instance_dir: PathBuf) {
    let folder = instance_dir.join("litematica");
    let result = (|| -> Result<(String, Vec<[f64; 3]>), String> {
        std::fs::create_dir_all(&folder).map_err(|e| format!("Folder error: {e}"))?;
        let mut files = std::fs::read_dir(&folder)
            .map_err(|e| format!("Folder error: {e}"))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file()
                && path.extension().and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("litematic")))
            .collect::<Vec<_>>();
        files.sort();
        let path = files.into_iter().next()
            .ok_or_else(|| "Put a .litematic file in the instance/litematica folder".to_owned())?;
        let bytes = std::fs::read(&path).map_err(|e| format!("Read error: {e}"))?;
        if bytes.len() > 64 * 1024 * 1024 {
            return Err("Schematic is larger than 64 MiB".into());
        }
        let file = litematic::parse(&bytes).map_err(|e| format!("Invalid schematic: {e:?}"))?;
        let mut blocks = Vec::new();
        for region in file.regions.values() {
            let sx = region.size.x.unsigned_abs() as usize;
            let sz = region.size.z.unsigned_abs() as usize;
            let remaining = MAX_PREVIEW_BLOCKS.saturating_sub(blocks.len());
            if remaining == 0 { break; }
            let indices = region.decode_palette_indices(remaining)
                .map_err(|e| format!("Could not decode region: {e:?}"))?;
            for (i, palette_index) in indices.into_iter().enumerate() {
                let Some(block_state) = region.palette.get(palette_index) else { continue };
                if block_state.name.ends_with(":air") || block_state.name == "air" {
                    continue;
                }
                let x = i % sx;
                let z = (i / sx) % sz;
                let y = i / (sx * sz);
                blocks.push([
                    f64::from(region.position.x) + x as f64,
                    f64::from(region.position.y) + y as f64,
                    f64::from(region.position.z) + z as f64,
                ]);
                if blocks.len() >= MAX_PREVIEW_BLOCKS { break; }
            }
            if blocks.len() >= MAX_PREVIEW_BLOCKS { break; }
        }
        if blocks.is_empty() {
            return Err("Schematic contains no visible blocks".into());
        }
        let name = path.file_name().and_then(|n| n.to_str())
            .unwrap_or("schematic.litematic").to_owned();
        Ok((name, blocks))
    })();

    if let Ok(mut preview) = state.lock() {
        match result {
            Ok((name, blocks)) => {
                preview.status = format!("Loaded {} outline blocks", blocks.len());
                preview.source_name = Some(name);
                preview.blocks = blocks;
            }
            Err(message) => {
                preview.status = message;
                preview.source_name = None;
                preview.blocks.clear();
            }
        }
    }
}

fn block_edges(origin: [f64; 3], block: [f64; 3]) -> [WorldLine; 12] {
    let local = [
        [block[0], block[1], block[2]],
        [block[0] + 1.0, block[1], block[2]],
        [block[0] + 1.0, block[1] + 1.0, block[2]],
        [block[0], block[1] + 1.0, block[2]],
        [block[0], block[1], block[2] + 1.0],
        [block[0] + 1.0, block[1], block[2] + 1.0],
        [block[0] + 1.0, block[1] + 1.0, block[2] + 1.0],
        [block[0], block[1] + 1.0, block[2] + 1.0],
    ];
    let points = local.map(|p| [origin[0] + p[0], origin[1] + p[1], origin[2] + p[2]]);
    let pairs = [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)];
    pairs.map(|(a,b)| WorldLine::new(points[a], points[b], 0xD000_FFFF, 1.5, WorldDepth::ThroughWalls))
}

#[mod_api::horizon_mod]
impl Hooks for Litematica {
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if event.action == KeyAction::Press && event.key == "key.keyboard.m" && host.playing() {
            let _ = host.mod_screen_open(MOD_ID);
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        let should_close = if let Ok(mut ui) = self.ui.lock() {
            std::mem::take(&mut ui.close_requested)
        } else {
            false
        };
        if should_close {
            host.mod_screen_close(MOD_ID);
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() != Some(MOD_ID) { return; }
        if let Ok(mut ui) = self.ui.lock() {
            let _ = ui.widgets.draw(&mut *event.draw, host, event.screen.mouse);
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) { return Flow::Continue; }
        let outcome = {
            let Ok(mut ui) = self.ui.lock() else { return Flow::Continue; };
            ui.widgets.mouse_pressed(host, event.screen.mouse, event.button, event.modifiers)
        };
        if let Outcome::Pressed(id) = outcome {
            let action = if let Ok(mut ui) = self.ui.lock() {
                if id == ui.load { 1 }
                else if id == ui.clear { 2 }
                else if id == ui.close { ui.close_requested = true; 3 }
                else { 0 }
            } else { 0 };
            match action {
                1 => load_first_schematic(&self.preview, host.instance_dir()),
                2 => if let Ok(mut preview) = self.preview.lock() {
                    preview.blocks.clear();
                    preview.source_name = None;
                    preview.status = "Preview cleared".into();
                },
                _ => {}
            }
        }
        if outcome.handled() { Flow::Cancel } else { Flow::Continue }
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) { return Flow::Continue; }
        let outcome = self.ui.lock().map(|mut ui| ui.widgets.mouse_released(event.button))
            .unwrap_or(Outcome::Ignored);
        if outcome.handled() { Flow::Cancel } else { Flow::Continue }
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) || event.key == "key.keyboard.escape" {
            return Flow::Continue;
        }
        let outcome = self.ui.lock()
            .map(|mut ui| ui.widgets.key_pressed(host, event.key, event.modifiers))
            .unwrap_or(Outcome::Ignored);
        if outcome.handled() { Flow::Cancel } else { Flow::Continue }
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) { return Flow::Continue; }
        let outcome = self.ui.lock()
            .map(|mut ui| ui.widgets.char_typed(host, event.c))
            .unwrap_or(Outcome::Ignored);
        if outcome.handled() { Flow::Cancel } else { Flow::Continue }
    }

    fn submit_custom_geometry(&self, _host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
        let Ok(preview) = self.preview.lock() else { return; };
        if preview.blocks.is_empty() { return; }
        // Starling 0.9.0 exposes camera position but not yaw in this hook.
        // The first preview therefore uses a fixed world-axis offset near the camera.
        let camera = event.view.camera;
        let origin = [camera[0] + 2.0, camera[1] - 1.4, camera[2] + 3.0];
        let mut lines = Vec::with_capacity(preview.blocks.len() * 12);
        for &block in &preview.blocks {
            lines.extend(block_edges(origin, block));
        }
        let _ = event.draw.lines(&lines);
    }
}
