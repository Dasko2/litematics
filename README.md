# Litematica for Starling 0.9.0

A native client-side mod project for Minecraft 26.3 on Starling 0.9.0.

## Current build

This branch targets Starling 0.9.0's Horizon mod API and produces a source .hmod package. It has no native mixin entries or extra Rust crates, so it is intended for Starling's per-mod Compile route.

## Current features

- Reads gzip-compressed or raw NBT .litematic files.
- Loads the first .litematic file in the instance's litematica/ folder.
- Shows up to 300 non-air block outlines using Starling's custom world-geometry hook.
- Touch-friendly mod screen with Load, Clear and Close buttons.
- Press M in a world to open the mod screen.
- Bounded NBT parsing and a preview limit for large schematics.

## Install

1. Put a .litematic file in the Starling instance folder's litematica/ directory.
2. Import Litematica-Starling-0.9.0.hmod into Starling.
3. Turn on Litematica in Mods, then use Compile.
4. Enter a world and press M.

## Important limits in this first build

This is an outline-preview foundation, not full Litematica yet. The preview is placed at a fixed world-axis offset near the camera because Starling 0.9.0's custom-geometry view exposes camera position but not camera yaw. It does not yet render real translucent block models, verify placed blocks, offer layers or area saving, or place blocks automatically.

Native code runs with the game's permissions. Build only source you trust.
