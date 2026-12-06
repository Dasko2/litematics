# Litematica Sunrise — Starling 0.9.0

This folder is the native-source `.hmod` project for Starling 0.9.0 / Minecraft 26.3.

## Current prototype
- Uses Horizon's native-mod manifest (`horizon-mod.toml`) and pinned game/mixins revisions.
- Opens a basic Litematica Sunrise screen with F8.
- Shows the target game version and implementation status.

## Not implemented yet
This is **not a finished Litematica replacement**. It does not load `.litematic` files, parse palettes, render ghost blocks, support placement/easy-place, or provide a touchscreen shortcut. Those features still need implementation and testing against the pinned Starling build.

## Install
The `.hmod` archive contains these files at its root: `horizon-mod.toml`, `Cargo.toml`, and `src/lib.rs`. Import it into Starling 0.9.0, allow native-code compilation only if you trust the source, then use Starling's Mods page to compile it against the pinned game.

Native mods run with the game's permissions. Only install source you trust.
