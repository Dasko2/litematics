fn litematica_sunrise_page(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    if mod_id == crate::game::litematica_sunrise::ID {
        buttons.extend(game.litematica_settings());
    }
}
