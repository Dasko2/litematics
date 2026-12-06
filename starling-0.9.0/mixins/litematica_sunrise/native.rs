use super::Game;

impl Game<'_> {
    /// The first settings-page milestone: show the expected schematic folder
    /// and make the preview state explicit until the world renderer is ported.
    pub(super) fn litematica_settings(&self) -> Vec<String> {
        let enabled = self.native_setting(crate::game::litematica_sunrise::ID, "preview")
            .as_deref() != Some("off");
        vec![
            "Schematic folder: instance/litematica".to_owned(),
            format!("Schematic preview: {}", if enabled { "ON" } else { "OFF" }),
        ]
    }

    pub(super) fn litematica_settings_click(&self, button: usize) {
        if button == 1 {
            let id = crate::game::litematica_sunrise::ID;
            let enabled = self.native_setting(id, "preview").as_deref() != Some("off");
            self.native_set_setting(id, "preview", if enabled { "off" } else { "on" });
        }
    }
}
