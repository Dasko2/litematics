# Litematica — Starling 0.9.0 standalone build

This package is adapted for Starling 0.9.0's standalone native-mod compiler.

## Included
- Starling 0.9.0 / Minecraft 26.3 target
- F8 opens a basic Litematica panel
- Transform (rotation/mirror), selection bounds and verification data structures
- Only the `horizon-mod-api` dependency; no custom mixins, build script, Cargo features, or extra crates

## Not included yet
This is a **starter build**, not full Litematica. It does not yet import `.litematic`, `.schem`, `.schematic`, or `.nbt` files, render ghost blocks, provide placement guidance, or place blocks. Those require further implementation and testing.

## Build on Starling
Import the generated `.hmod` into Starling 0.9.0, then use Options > Mods > Compile on a supported 64-bit ARM build. Starling's compiler must accept and build it before it can be called install-ready.
