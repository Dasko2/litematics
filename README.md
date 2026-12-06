# Litematica Sunrise

A native Sunrise mod project to bring Litematica-style schematic preview and placement assistance to Starling / Sunrise (Minecraft Java 26.3).

> **Status: early source scaffold — not an installable .smod yet.** The Fabric Litematica and MaLiLib JARs are references only. Their Java code cannot be loaded as a Sunrise native mod; the behavior must be ported to Rust and compiled against the exact Sunrise SDK.

## Planned features

- Read `.litematic` schematic files (gzip-compressed NBT).
- List schematic regions and show dimensions.
- Decode block palettes and packed block-state indices.
- Preview a selected schematic in-world.
- Rotate / mirror the preview and adjust placement position.
- Layer filtering and placement guidance.

## Target

- Starling / Sunrise Preview 8, game 26.3.
- Native `.smod` package, not a Fabric `.jar`.

## Bootstrap the native project

Install the official `cargo sunrise-mod` tool, then generate the native template for the exact Preview 8 build. Do not hand-write the Sunrise commit in the manifest; the tool pins the matching SDK:

```sh
cargo sunrise-mod new litematica-sunrise-native --template native --sunrise preview-2026.12.05
```

The template creates `sunrise-mod.toml`, `Cargo.toml`, `src/lib.rs`, and the matching local SDK. Keep the generated `sunrise-mod.toml` and the SDK path in `Cargo.toml`; do not commit `.sunrise/`.

Then add the parser module from this repository to the generated crate and wire it into the mod. Check the exact Preview 8 API before implementing game rendering; do not guess hook names or renderer calls.

```sh
cargo sunrise-mod check
cargo sunrise-mod build
```

The resulting package is written to `target/sunrise-mod/litematica_sunrise.smod`.

## Source files

- `src/litematic.rs`: schematic data model and safe packed-palette decoding foundation.
- `docs/PORTING_PLAN.md`: staged implementation plan.

## Important

Native mods run with the player's permissions and are not sandboxed. Only install source you trust. This repository does not currently contain a compiled or tested `.smod`.
