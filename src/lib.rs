//! Litematica Sunrise native-mod entry point.
//!
//! The parser is currently a foundation only. File import, UI, world preview,
//! transforms, and placement guidance are not implemented yet.

pub mod litematic;

#[derive(Default)]
pub struct LitematicaSunrise;

#[mod_api::sunrise_mod]
impl mod_api::Hooks for LitematicaSunrise {}
