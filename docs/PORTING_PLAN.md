# Porting plan

## Stage 1 — file format

- [x] Accept gzip-compressed and raw NBT byte streams.
- [x] Model metadata, regions, block palettes and packed state arrays.
- [x] Validate region dimensions with a caller-supplied block limit.
- [x] Decode continuous packed palette indices with bounds checks.
- [ ] Verify packing mode against sample files exported by the target Litematica version.
- [ ] Add fixtures covering negative region sizes, multiple regions, and palette boundaries.

## Stage 2 — native Sunrise integration

- [ ] Generate the native project using `cargo sunrise-mod new --template native` for the exact Preview 8 build.
- [ ] Inspect the generated SDK and API reference; use only documented hooks and client-side APIs.
- [ ] Add a file-selection/import flow supported by the target client.
- [ ] Keep parsing off the render path and enforce compressed/decompressed file-size limits.

## Stage 3 — preview

- [ ] Convert region coordinates into a stable preview model.
- [ ] Render a translucent block outline / schematic preview using supported client rendering APIs.
- [ ] Add layer visibility and region selection.
- [ ] Add rotate and mirror transforms and test their coordinate mappings.

## Stage 4 — placement assistance

- [ ] Show target block and player-facing placement hints.
- [ ] Do not automatically place or modify blocks.
- [ ] Test in a local world and on a server with permissions respected.

## Release gate

A release is not ready until `cargo sunrise-mod check` and `cargo sunrise-mod build` pass against the exact Preview 8 SDK, the resulting `.smod` is tested in Starling, and the supported Litematica packing format is verified with real fixtures.
