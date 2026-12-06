fn litematica_sunrise_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::litematica_sunrise as lm;
    mods.push(crate::game::native_hooks::NativeMod {
        id: lm::ID.into(),
        title: format!("Litematica Sunrise {}", lm::VERSION),
        description: lm::DESCRIPTION.into(),
        keys: Vec::new(),
    });
}
