# Litematica Sunrise

A native Sunrise mod project for bringing Litematica-style schematic support to Starling Preview 8 (Minecraft Java 26.3).

> **Current status: native project scaffold committed; not yet compiled or installable.** The repository now has a Sunrise native manifest, a Rust crate entry point, and the renderer-independent `.litematic` parser foundation. It does not yet provide an in-game file picker, schematic preview, transforms, or placement guidance.

## Target

- Starling Preview 8, release tag `preview-2026.12.05`.
- Native Sunrise package: `.smod`.
- The native manifest pins the exact source commit used by the Preview 8 release.

## Build

The project is structured for the official Sunrise native-mod tool:

```sh
cargo sunrise-mod check
cargo sunrise-mod build --update-lock
```

The tool fetches the pinned SDK into `.sunrise/sdk/`, checks the mod against that build, resolves and records registry dependency checksums in `Cargo.lock`, and writes the package to `target/sunrise-mod/litematica_sunrise.smod`.

**Important:** These commands have not been run in this environment. The first successful check/build is still required before this project can be called installable. Do not rename a source archive to `.smod`; that does not create a valid mod.

## Implemented source

- `src/litematic.rs`: gzip/raw NBT parsing, metadata/region/palette models, bounded region-volume validation, and packed palette-index decoding foundation.
- `src/lib.rs`: native Sunrise mod entry point.
- `sunrise-mod.toml` and `Cargo.toml`: Preview 8 native project configuration.

## Still to implement

1. Verify packed-state decoding against real `.litematic` fixtures and the exact Litematica packing mode.
2. Add safe schematic file import and a UI for listing/selecting regions.
3. Add an in-world translucent schematic preview using documented Sunrise client drawing APIs.
4. Add rotate/mirror controls and layer visibility.
5. Add placement hints only; no automatic block placement.

The uploaded Fabric Litematica and MaLiLib JARs are reference material, not libraries that can be loaded by Sunrise. Their behavior must be ported to the Sunrise Rust API.

## Safety and trust

Native mods run with the player's permissions and are not sandboxed. Only build and install source you trust.
