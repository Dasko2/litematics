//! Litematica-style schematic viewer for Starling / Sunrise.
pub mod litematic;

use mod_api::client::widgets::Button;
use mod_api::{
    ClientHost, Hooks, InputKeyEvent, KeyAction, ScreenInitPostEvent, Text,
    WorldDepth, WorldDrawContext, WorldLine, WorldRenderView,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MOD_ID: &str = "litematica_sunrise";
const MAX_PREVIEW_BLOCKS: usize = 300;

#[derive(Default)]
struct PreviewState {
    blocks: Vec<[f64; 3]>,
    source_name: Option<String>,
    status: String,
}

#[derive(Default)]
pub struct LitematicaSunrise {
    preview: Arc<Mutex<PreviewState>>,
}

fn load_first_schematic(state: &Arc<Mutex<PreviewState>>, instance_dir: PathBuf) {
    let folder = instance_dir.join("litematica");
    let result = (|| -> Result<(String, Vec<[f64; 3]>), String> {
        std::fs::create_dir_all(&folder).map_err(|e| format!("Folder error: {e}"))?;
        let mut files = std::fs::read_dir(&folder)
            .map_err(|e| format!("Folder error: {e}"))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("litematic")))
            .collect::<Vec<_>>();
        files.sort();
        let path = files.into_iter().next().ok_or_else(|| "No .litematic file found in instance/litematica".to_owned())?;
        let bytes = std::fs::read(&path).map_err(|e| format!("Read error: {e}"))?;
        if bytes.len() > 64 * 1024 * 1024 {
            return Err("Schematic is larger than 64 MiB".into());
        }
        let file = litematic::parse(&bytes).map_err(|e| format!("Invalid schematic: {e:?}"))?;
        let mut blocks = Vec::new();
        for region in file.regions.values() {
            let sx = region.size.x.unsigned_abs() as usize;
            let _sy = region.size.y.unsigned_abs() as usize;
            let sz = region.size.z.unsigned_abs() as usize;
            let indices = region.decode_palette_indices(MAX_PREVIEW_BLOCKS.saturating_sub(blocks.len()).max(1))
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
                if blocks.len() >= MAX_PREVIEW_BLOCKS {
                    break;
                }
            }
            if blocks.len() >= MAX_PREVIEW_BLOCKS {
                break;
            }
        }
        if blocks.is_empty() {
            return Err("Schematic contains no visible blocks".into());
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("schematic.litematic").to_owned();
        Ok((name, blocks))
    })();

    if let Ok(mut preview) = state.lock() {
        match result {
            Ok((name, blocks)) => {
                preview.status = format!("Loaded {} preview blocks", blocks.len());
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

fn block_edges(origin: [f64; 3], block: [f64; 3], yaw: f32) -> [WorldLine; 12] {
    let angle = f64::from(yaw).to_radians();
    let forward = [-angle.sin(), 0.0, angle.cos()];
    let right = [angle.cos(), 0.0, angle.sin()];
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
    let points = local.map(|p| {
        let x = p[0] - block[0];
        let y = p[1] - block[1];
        let z = p[2] - block[2];
        [
            origin[0] + forward[0] * 3.0 + right[0] * x + forward[0] * z,
            origin[1] - 1.4 + y,
            origin[2] + forward[2] * 3.0 + right[2] * x + forward[2] * z,
        ]
    });
    let pairs = [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)];
    pairs.map(|(a,b)| WorldLine::new(points[a], points[b], 0xD000_FFFF, 1.5, WorldDepth::ThroughWalls))
}

#[mod_api::sunrise_mod]
impl Hooks for LitematicaSunrise {
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if event.action == KeyAction::Press && event.key == "key.keyboard.f8" && host.playing() {
            host.mod_screen_open(MOD_ID);
        }
    }

    fn screen_init_post(&self, host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        // Android players usually have no physical F8 key. Put a real,
        // touch-friendly entry button on the normal Pause screen.
        if event.screen.id == "pause" {
            let width = event.screen.rect[2];
            let x = (width - 156.0).max(8.0);
            event.widgets.add_button(Button::new(
                [x, 8.0, 148.0, 22.0],
                Text::literal("Litematica Sunrise"),
                |_, host| {
                    let _ = host.mod_screen_open(MOD_ID);
                },
            ));
            return;
        }

        if host.mod_screen() != Some(MOD_ID) {
            return;
        }

        let state = Arc::clone(&self.preview);
        event.widgets.add_button(Button::new(
            [12.0, 42.0, 190.0, 22.0],
            Text::literal("Load first .litematic"),
            move |_, host| load_first_schematic(&state, host.instance_dir()),
        ));
        let state = Arc::clone(&self.preview);
        event.widgets.add_button(Button::new(
            [12.0, 70.0, 190.0, 22.0],
            Text::literal("Clear schematic preview"),
            move |_, _host| {
                if let Ok(mut preview) = state.lock() {
                    preview.blocks.clear();
                    preview.source_name = None;
                    preview.status = "Preview cleared".into();
                }
            },
        ));
        event.widgets.add_button(Button::new(
            [12.0, 98.0, 190.0, 22.0],
            Text::literal("Close"),
            |_, host| {
                host.mod_screen_close(MOD_ID);
            },
        ));
    }

    fn submit_custom_geometry(&self, _host: &dyn ClientHost, event: &mut mod_api::SubmitCustomGeometryEvent<'_>) {
        let Ok(preview) = self.preview.lock() else { return };
        if preview.blocks.is_empty() {
            return;
        }
        let origin = event.view.camera.position;
        let mut lines = Vec::with_capacity(preview.blocks.len() * 12);
        for &block in &preview.blocks {
            lines.extend(block_edges(origin, block, event.view.camera.yaw));
        }
        let _ = event.draw.lines(&lines);
    }
}
