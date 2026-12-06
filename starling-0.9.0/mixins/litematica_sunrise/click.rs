fn litematica_sunrise_click(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    button: usize,
) {
    if mod_id == crate::game::litematica_sunrise::ID {
        game.litematica_settings_click(button);
    }
}
