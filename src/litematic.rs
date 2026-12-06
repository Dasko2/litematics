//! Safe, renderer-independent Litematic parsing primitives.
//!
//! This module intentionally does not call game APIs. Rendering and placement
//! must be implemented against the exact Sunrise SDK pinned by the native
//! project generator.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

#[derive(Debug)]
pub enum SchematicError {
    Io(std::io::Error),
    Nbt(fastnbt::error::Error),
    InvalidDimensions,
    PaletteTooLarge,
    MissingPackedData,
    PackedDataTooShort,
    PaletteIndexOutOfRange { index: usize, palette_len: usize },
}

impl From<std::io::Error> for SchematicError {
    fn from(value: std::io::Error) -> Self { Self::Io(value) }
}
impl From<fastnbt::error::Error> for SchematicError {
    fn from(value: fastnbt::error::Error) -> Self { Self::Nbt(value) }
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BlockState {
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Properties", default)]
    pub properties: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Region {
    #[serde(rename = "Position")]
    pub position: BlockPos,
    #[serde(rename = "Size")]
    pub size: BlockPos,
    #[serde(rename = "BlockStatePalette")]
    pub palette: Vec<BlockState>,
    #[serde(rename = "BlockStates", default)]
    pub packed_states: Option<Vec<i64>>,
}

#[derive(Debug, Deserialize)]
pub struct LitematicFile {
    #[serde(rename = "Metadata", default)]
    pub metadata: Option<Metadata>,
    #[serde(rename = "Regions")]
    pub regions: BTreeMap<String, Region>,
}

#[derive(Debug, Deserialize)]
pub struct Metadata {
    #[serde(rename = "Name", default)]
    pub name: Option<String>,
    #[serde(rename = "Author", default)]
    pub author: Option<String>,
    #[serde(rename = "TotalBlocks", default)]
    pub total_blocks: Option<i64>,
}

impl Region {
    /// Return the absolute volume, rejecting zero-sized and unreasonable regions.
    pub fn volume(&self, max_blocks: usize) -> Result<usize, SchematicError> {
        let x = self.size.x.unsigned_abs() as usize;
        let y = self.size.y.unsigned_abs() as usize;
        let z = self.size.z.unsigned_abs() as usize;
        if x == 0 || y == 0 || z == 0 {
            return Err(SchematicError::InvalidDimensions);
        }
        let volume = x.checked_mul(y).and_then(|v| v.checked_mul(z))
            .ok_or(SchematicError::InvalidDimensions)?;
        if volume > max_blocks {
            return Err(SchematicError::InvalidDimensions);
        }
        Ok(volume)
    }

    /// Decode palette indices using continuous cross-long packing.
    /// The caller should validate this packing against the target Litematica
    /// version before treating the result as authoritative.
    pub fn decode_palette_indices(&self, max_blocks: usize) -> Result<Vec<usize>, SchematicError> {
        let count = self.volume(max_blocks)?;
        if self.palette.is_empty() {
            return Err(SchematicError::PaletteTooLarge);
        }
        if self.palette.len() == 1 {
            return Ok(vec![0; count]);
        }
        let bits = (usize::BITS - (self.palette.len() - 1).leading_zeros()).max(2);
        if bits >= usize::BITS {
            return Err(SchematicError::PaletteTooLarge);
        }
        let data = self.packed_states.as_ref().ok_or(SchematicError::MissingPackedData)?;
        let mask = (1u64 << bits) - 1;
        let mut decoded = Vec::with_capacity(count);
        for index in 0..count {
            let bit_index = index.checked_mul(bits as usize).ok_or(SchematicError::PackedDataTooShort)?;
            let word_index = bit_index / 64;
            let offset = bit_index % 64;
            let first = *data.get(word_index).ok_or(SchematicError::PackedDataTooShort)? as u64;
            let mut value = first >> offset;
            if offset + bits as usize > 64 {
                let second = *data.get(word_index + 1).ok_or(SchematicError::PackedDataTooShort)? as u64;
                value |= second << (64 - offset);
            }
            let palette_index = (value & mask) as usize;
            if palette_index >= self.palette.len() {
                return Err(SchematicError::PaletteIndexOutOfRange {
                    index: palette_index,
                    palette_len: self.palette.len(),
                });
            }
            decoded.push(palette_index);
        }
        Ok(decoded)
    }
}

/// Parse a .litematic file from bytes. Both gzip-compressed and raw NBT input
/// are accepted. File-size and decoded-volume limits should be enforced by
/// the caller before loading untrusted files.
pub fn parse(bytes: &[u8]) -> Result<LitematicFile, SchematicError> {
    let nbt = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)?;
        output
    } else {
        bytes.to_vec()
    };
    Ok(fastnbt::from_bytes(&nbt)?)
}



/// Horizontal schematic transforms. Coordinates are local to the region's minimum corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mirror { #[default] None, X, Z }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rotation { #[default] None, Clockwise90, Clockwise180, Clockwise270 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlockTransform { pub mirror: Mirror, pub rotation: Rotation }

impl BlockTransform {
    /// Returns the transformed local coordinate and transformed [X, Y, Z] dimensions.
    pub fn apply(self, mut pos: [i32; 3], size: [i32; 3]) -> ([i32; 3], [i32; 3]) {
        let [sx, sy, sz] = size.map(|v| v.max(1));
        if self.mirror == Mirror::X { pos[0] = sx - 1 - pos[0]; }
        if self.mirror == Mirror::Z { pos[2] = sz - 1 - pos[2]; }
        match self.rotation {
            Rotation::None => (pos, [sx, sy, sz]),
            Rotation::Clockwise90 => ([sz - 1 - pos[2], pos[1], pos[0]], [sz, sy, sx]),
            Rotation::Clockwise180 => ([sx - 1 - pos[0], pos[1], sz - 1 - pos[2]], [sx, sy, sz]),
            Rotation::Clockwise270 => ([pos[2], pos[1], sx - 1 - pos[0]], [sz, sy, sx]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packed(values: &[usize], bits: usize) -> Vec<i64> {
        let mut words = vec![0u64; (values.len() * bits + 63) / 64];
        for (i, &value) in values.iter().enumerate() {
            let start = i * bits;
            let word = start / 64;
            let shift = start % 64;
            words[word] |= (value as u64) << shift;
            if shift + bits > 64 {
                words[word + 1] |= (value as u64) >> (64 - shift);
            }
        }
        words.into_iter().map(|word| word as i64).collect()
    }

    #[test]
    fn decodes_palette_indices_across_long_boundary() {
        // Five-bit entries cross a 64-bit boundary at entry 12.
        let values: Vec<usize> = (0..30).map(|n| (n * 7) % 32).collect();
        let region = Region {
            position: BlockPos { x: 0, y: 0, z: 0 },
            size: BlockPos { x: 30, y: 1, z: 1 },
            palette: (0..32).map(|n| BlockState {
                name: format!("test:block_{n}"),
                properties: None,
            }).collect(),
            packed_states: Some(packed(&values, 5)),
        };
        assert_eq!(region.decode_palette_indices(100).unwrap(), values);
    }

    #[test]
    fn single_entry_palette_needs_no_packed_array() {
        let region = Region {
            position: BlockPos { x: 0, y: 0, z: 0 },
            size: BlockPos { x: 2, y: 2, z: 2 },
            palette: vec![BlockState { name: "minecraft:air".into(), properties: None }],
            packed_states: None,
        };
        assert_eq!(region.decode_palette_indices(100).unwrap(), vec![0; 8]);
    }

    #[test]
    fn rejects_zero_sized_region() {
        let region = Region {
            position: BlockPos { x: 0, y: 0, z: 0 },
            size: BlockPos { x: 0, y: 1, z: 1 },
            palette: vec![BlockState { name: "minecraft:air".into(), properties: None }],
            packed_states: None,
        };
        assert!(matches!(region.volume(100), Err(SchematicError::InvalidDimensions)));
    }

    #[test]
    fn transforms_rotate_and_mirror_schematic_coordinates() {
        let rotate = BlockTransform { mirror: Mirror::None, rotation: Rotation::Clockwise90 };
        assert_eq!(rotate.apply([0, 0, 0], [3, 2, 4]), ([3, 0, 0], [4, 2, 3]));
        let mirror = BlockTransform { mirror: Mirror::X, rotation: Rotation::None };
        assert_eq!(mirror.apply([0, 0, 0], [5, 1, 7]).0, [4, 0, 0]);
    }

    #[test]
    fn four_quarter_turns_restore_coordinate_and_dimensions() {
        let transform = BlockTransform { mirror: Mirror::None, rotation: Rotation::Clockwise90 };
        let (mut pos, mut size) = ([2, 1, 3], [5, 2, 7]);
        for _ in 0..4 { (pos, size) = transform.apply(pos, size); }
        assert_eq!(pos, [2, 1, 3]);
        assert_eq!(size, [5, 2, 7]);
    }
}
