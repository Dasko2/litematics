use mod_api::{
    self, ClientHost, ClientTickPreEvent, Flow, Hooks, InputKeyEvent, KeyAction,
    ScreenRenderPostEvent, Text,
};
use std::sync::atomic::{AtomicBool, Ordering};

const ID: &str = "litematica_sunrise";
static OPEN: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct LitematicaSunrise;

#[mod_api::horizon_mod]
impl Hooks for LitematicaSunrise {
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if event.action == KeyAction::Press && event.key == "key.keyboard.f8" && host.playing() {
            if host.mod_screen() == Some(ID) {
                host.mod_screen_close(ID);
                OPEN.store(false, Ordering::Relaxed);
            } else {
                host.mod_screen_open(ID);
                OPEN.store(true, Ordering::Relaxed);
            }
        }
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        if !host.playing() && OPEN.swap(false, Ordering::Relaxed) {
            host.mod_screen_close(ID);
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() != Some(ID) {
            return;
        }
        let [width, height] = event.draw.size();
        let panel_width = 250.0_f32.min(width - 20.0);
        let x = (width - panel_width) / 2.0;
        let y = (height - 94.0) / 2.0;
        event.draw.fill([x, y, panel_width, 94.0], 0xE0181028);
        event.draw.fill([x, y, panel_width, 2.0], 0xFF9B68FF);
        event.draw.text(
            Text::literal("Litematica Sunrise"),
            [x + 12.0, y + 12.0],
            0xFFFFFFFF,
        );
        event.draw.text(
            Text::literal("Starling 0.9.0 | Minecraft 26.3"),
            [x + 12.0, y + 34.0],
            0xFFD6C8F2,
        );
        event.draw.text(
            Text::literal("Schematic preview is not implemented yet."),
            [x + 12.0, y + 54.0],
            0xFFFFD58A,
        );
        event.draw.text(
            Text::literal("Press F8 again to close"),
            [x + 12.0, y + 74.0],
            0xFFB8A8D0,
        );
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(ID) && event.key == "key.keyboard.escape" {
            OPEN.store(false, Ordering::Relaxed);
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}
