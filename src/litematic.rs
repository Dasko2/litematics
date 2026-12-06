//! Bounded parser for Litematica's gzip-compressed or raw NBT files.
use flate2::read::GzDecoder;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
const MAX_NBT_BYTES: usize = 128 * 1024 * 1024;
const MAX_NBT_ITEMS: usize = 16 * 1024 * 1024;
const MAX_NBT_DEPTH: usize = 64;

#[derive(Debug)]
pub enum SchematicError {
    Io(std::io::Error),
    Nbt(String),
    InvalidDimensions,
    PaletteTooLarge,
    MissingPackedData,
    PackedDataTooShort,
    PaletteIndexOutOfRange { index: usize, palette_len: usize },
}

impl From<std::io::Error> for SchematicError {
    fn from(value: std::io::Error) -> Self { Self::Io(value) }
}

#[derive(Debug, Clone, Copy)]
pub struct BlockPos { pub x: i32, pub y: i32, pub z: i32 }

#[derive(Debug, Clone)]
pub struct BlockState {
    pub name: String,
    pub properties: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone)]
pub struct Region {
    pub position: BlockPos,
    pub size: BlockPos,
    pub palette: Vec<BlockState>,
    pub packed_states: Option<Vec<i64>>,
}

#[derive(Debug)]
pub struct LitematicFile {
    pub metadata: Option<Metadata>,
    pub regions: BTreeMap<String, Region>,
}

#[derive(Debug)]
pub struct Metadata {
    pub name: Option<String>,
    pub author: Option<String>,
    pub total_blocks: Option<i64>,
}

#[derive(Debug)]
enum Tag {
    Byte(i8), Short(i16), Int(i32), Long(i64), Float(f32), Double(f64),
    ByteArray(Vec<i8>), String(String), List(u8, Vec<Tag>),
    Compound(BTreeMap<String, Tag>), IntArray(Vec<i32>), LongArray(Vec<i64>),
}

struct Reader<'a> { bytes: &'a [u8], at: usize }

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self { Self { bytes, at: 0 } }
    fn take(&mut self, count: usize) -> Result<&'a [u8], SchematicError> {
        let end = self.at.checked_add(count).ok_or_else(|| SchematicError::Nbt("offset overflow".into()))?;
        if end > self.bytes.len() { return Err(SchematicError::Nbt("truncated NBT".into())); }
        let part = &self.bytes[self.at..end];
        self.at = end;
        Ok(part)
    }
    fn u8(&mut self) -> Result<u8, SchematicError> { Ok(self.take(1)?[0]) }
    fn u16(&mut self) -> Result<u16, SchematicError> { Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap())) }
    fn i16(&mut self) -> Result<i16, SchematicError> { Ok(i16::from_be_bytes(self.take(2)?.try_into().unwrap())) }
    fn i32(&mut self) -> Result<i32, SchematicError> { Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap())) }
    fn i64(&mut self) -> Result<i64, SchematicError> { Ok(i64::from_be_bytes(self.take(8)?.try_into().unwrap())) }
    fn string(&mut self) -> Result<String, SchematicError> {
        let len = self.u16()? as usize;
        String::from_utf8(self.take(len)?.to_vec()).map_err(|_| SchematicError::Nbt("invalid UTF-8 string".into()))
    }
    fn length(&mut self, element_bytes: usize) -> Result<usize, SchematicError> {
        let n = self.i32()?;
        if n < 0 { return Err(SchematicError::Nbt("negative NBT array/list length".into())); }
        let n = n as usize;
        if n > MAX_NBT_ITEMS { return Err(SchematicError::Nbt("NBT array/list exceeds item limit".into())); }
        let required = n.checked_mul(element_bytes).ok_or_else(|| SchematicError::Nbt("NBT length overflow".into()))?;
        if required > self.bytes.len().saturating_sub(self.at) {
            return Err(SchematicError::Nbt("truncated NBT array/list".into()));
        }
        Ok(n)
    }
    fn payload(&mut self, kind: u8, depth: usize) -> Result<Tag, SchematicError> {
        if depth > MAX_NBT_DEPTH { return Err(SchematicError::Nbt("NBT nesting limit exceeded".into())); }
        Ok(match kind {
            1 => Tag::Byte(self.u8()? as i8),
            2 => Tag::Short(self.i16()?),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(self.i64()?),
            5 => Tag::Float(f32::from_bits(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))),
            6 => Tag::Double(f64::from_bits(u64::from_be_bytes(self.take(8)?.try_into().unwrap()))),
            7 => {
                let n = self.length(1)?;
                let mut values = Vec::with_capacity(n);
                for _ in 0..n { values.push(self.u8()? as i8); }
                Tag::ByteArray(values)
            }
            8 => Tag::String(self.string()?),
            9 => {
                let element = self.u8()?;
                let n = self.length(match element { 1 => 1, 2 => 2, 3 | 5 => 4, 4 | 6 => 8, _ => 1 })?;
                if element == 0 && n != 0 { return Err(SchematicError::Nbt("non-empty TAG_End list".into())); }
                let mut values = Vec::with_capacity(n);
                for _ in 0..n { values.push(self.payload(element, depth + 1)?); }
                Tag::List(element, values)
            }
            10 => {
                let mut values = BTreeMap::new();
                loop {
                    let child = self.u8()?;
                    if child == 0 { break; }
                    let name = self.string()?;
                    let value = self.payload(child, depth + 1)?;
                    values.insert(name, value);
                }
                Tag::Compound(values)
            }
            11 => {
                let n = self.length(4)?;
                let mut values = Vec::with_capacity(n);
                for _ in 0..n { values.push(self.i32()?); }
                Tag::IntArray(values)
            }
            12 => {
                let n = self.length(8)?;
                let mut values = Vec::with_capacity(n);
                for _ in 0..n { values.push(self.i64()?); }
                Tag::LongArray(values)
            }
            _ => return Err(SchematicError::Nbt(format!("unknown NBT tag type {kind}"))),
        })
    }
}

fn compound(tag: &Tag) -> Result<&BTreeMap<String, Tag>, SchematicError> {
    if let Tag::Compound(value) = tag { Ok(value) }
    else { Err(SchematicError::Nbt("expected compound".into())) }
}
fn field<'a>(map: &'a BTreeMap<String, Tag>, name: &str) -> Result<&'a Tag, SchematicError> {
    map.get(name).ok_or_else(|| SchematicError::Nbt(format!("missing field {name}")))
}
fn optional_string(map: &BTreeMap<String, Tag>, name: &str) -> Option<String> {
    match map.get(name) { Some(Tag::String(s)) => Some(s.clone()), _ => None }
}
fn number(tag: &Tag) -> Result<i32, SchematicError> {
    match tag {
        Tag::Byte(v) => Ok(*v as i32),
        Tag::Short(v) => Ok(*v as i32),
        Tag::Int(v) => Ok(*v),
        _ => Err(SchematicError::Nbt("expected numeric coordinate".into())),
    }
}
fn position(map: &BTreeMap<String, Tag>, name: &str) -> Result<BlockPos, SchematicError> {
    let values = compound(field(map, name)?)?;
    Ok(BlockPos {
        x: number(field(values, "x")?)?,
        y: number(field(values, "y")?)?,
        z: number(field(values, "z")?)?,
    })
}
fn parse_region(tag: &Tag) -> Result<Region, SchematicError> {
    let map = compound(tag)?;
    let palette_tag = field(map, "BlockStatePalette")?;
    let palette_items = match palette_tag {
        Tag::List(10, values) => values,
        _ => return Err(SchematicError::Nbt("BlockStatePalette is not a compound list".into())),
    };
    if palette_items.len() > 65_536 { return Err(SchematicError::PaletteTooLarge); }
    let mut palette = Vec::with_capacity(palette_items.len());
    for item in palette_items {
        let state = compound(item)?;
        let name = match field(state, "Name")? {
            Tag::String(value) => value.clone(),
            _ => return Err(SchematicError::Nbt("block state Name is not a string".into())),
        };
        let properties = match state.get("Properties") {
            Some(Tag::Compound(values)) => {
                let mut props = BTreeMap::new();
                for (key, value) in values {
                    if let Tag::String(text) = value { props.insert(key.clone(), text.clone()); }
                }
                Some(props)
            }
            _ => None,
        };
        palette.push(BlockState { name, properties });
    }
    let packed_states = match map.get("BlockStates") {
        Some(Tag::LongArray(values)) => Some(values.clone()),
        _ => None,
    };
    Ok(Region {
        position: position(map, "Position")?,
        size: position(map, "Size")?,
        palette,
        packed_states,
    })
}

impl Region {
    pub fn volume(&self, max_blocks: usize) -> Result<usize, SchematicError> {
        let x = self.size.x.unsigned_abs() as usize;
        let y = self.size.y.unsigned_abs() as usize;
        let z = self.size.z.unsigned_abs() as usize;
        if x == 0 || y == 0 || z == 0 { return Err(SchematicError::InvalidDimensions); }
        let volume = x.checked_mul(y).and_then(|v| v.checked_mul(z))
            .ok_or(SchematicError::InvalidDimensions)?;
        if volume > max_blocks { return Err(SchematicError::InvalidDimensions); }
        Ok(volume)
    }

    /// Decode at most max_blocks palette entries; large schematics can be previewed without
    /// allocating their entire volume.
    pub fn decode_palette_indices(&self, max_blocks: usize) -> Result<Vec<usize>, SchematicError> {
        let total = self.volume(usize::MAX)?;
        let count = total.min(max_blocks);
        if count == 0 { return Ok(Vec::new()); }
        if self.palette.is_empty() { return Err(SchematicError::PaletteTooLarge); }
        if self.palette.len() == 1 { return Ok(vec![0; count]); }
        let bits = (usize::BITS - (self.palette.len() - 1).leading_zeros()).max(2) as usize;
        if bits >= 64 { return Err(SchematicError::PaletteTooLarge); }
        let data = self.packed_states.as_ref().ok_or(SchematicError::MissingPackedData)?;
        let mask = (1u64 << bits) - 1;
        let mut decoded = Vec::with_capacity(count);
        for index in 0..count {
            let bit_index = index.checked_mul(bits).ok_or(SchematicError::PackedDataTooShort)?;
            let word_index = bit_index / 64;
            let offset = bit_index % 64;
            let first = *data.get(word_index).ok_or(SchematicError::PackedDataTooShort)? as u64;
            let mut value = first >> offset;
            if offset + bits > 64 {
                let second = *data.get(word_index + 1).ok_or(SchematicError::PackedDataTooShort)? as u64;
                value |= second << (64 - offset);
            }
            let palette_index = (value & mask) as usize;
            if palette_index >= self.palette.len() {
                return Err(SchematicError::PaletteIndexOutOfRange { index: palette_index, palette_len: self.palette.len() });
            }
            decoded.push(palette_index);
        }
        Ok(decoded)
    }
}

pub fn parse(bytes: &[u8]) -> Result<LitematicFile, SchematicError> {
    if bytes.len() > MAX_FILE_BYTES { return Err(SchematicError::Nbt("file exceeds 64 MiB".into())); }
    let nbt = if bytes.starts_with(&[0x1f, 0x8b]) {
        let decoder = GzDecoder::new(Cursor::new(bytes));
        let mut limited = decoder.take((MAX_NBT_BYTES + 1) as u64);
        let mut output = Vec::new();
        limited.read_to_end(&mut output)?;
        if output.len() > MAX_NBT_BYTES { return Err(SchematicError::Nbt("decompressed NBT exceeds 128 MiB".into())); }
        output
    } else {
        bytes.to_vec()
    };
    let mut reader = Reader::new(&nbt);
    if reader.u8()? != 10 { return Err(SchematicError::Nbt("root tag is not a compound".into())); }
    let _root_name = reader.string()?;
    let root = reader.payload(10, 0)?;
    let root = compound(&root)?;
    let metadata = match root.get("Metadata") {
        Some(tag) => {
            let map = compound(tag)?;
            let total_blocks = match map.get("TotalBlocks") {
                Some(Tag::Long(value)) => Some(*value),
                Some(Tag::Int(value)) => Some(*value as i64),
                _ => None,
            };
            Some(Metadata {
                name: optional_string(map, "Name"),
                author: optional_string(map, "Author"),
                total_blocks,
            })
        }
        None => None,
    };
    let regions_map = compound(field(root, "Regions")?)?;
    let mut regions = BTreeMap::new();
    for (name, tag) in regions_map {
        regions.insert(name.clone(), parse_region(tag)?);
    }
    if regions.is_empty() { return Err(SchematicError::Nbt("no schematic regions".into())); }
    Ok(LitematicFile { metadata, regions })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mirror { #[default] None, X, Z }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rotation { #[default] None, Clockwise90, Clockwise180, Clockwise270 }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlockTransform { pub mirror: Mirror, pub rotation: Rotation }

impl BlockTransform {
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
            if shift + bits > 64 { words[word + 1] |= (value as u64) >> (64 - shift); }
        }
        words.into_iter().map(|word| word as i64).collect()
    }

    #[test]
    fn decodes_palette_indices_across_long_boundary() {
        let values: Vec<usize> = (0..30).map(|n| (n * 7) % 32).collect();
        let region = Region {
            position: BlockPos { x: 0, y: 0, z: 0 },
            size: BlockPos { x: 30, y: 1, z: 1 },
            palette: (0..32).map(|n| BlockState { name: format!("test:block_{n}"), properties: None }).collect(),
            packed_states: Some(packed(&values, 5)),
        };
        assert_eq!(region.decode_palette_indices(100).unwrap(), values);
    }

    #[test]
    fn large_region_only_decodes_the_requested_prefix() {
        let region = Region {
            position: BlockPos { x: 0, y: 0, z: 0 },
            size: BlockPos { x: 1000, y: 100, z: 1000 },
            palette: vec![BlockState { name: "minecraft:stone".into(), properties: None }],
            packed_states: None,
        };
        assert_eq!(region.decode_palette_indices(12).unwrap(), vec![0; 12]);
    }

    #[test]
    fn transforms_rotate_and_mirror_schematic_coordinates() {
        let rotate = BlockTransform { mirror: Mirror::None, rotation: Rotation::Clockwise90 };
        assert_eq!(rotate.apply([0, 0, 0], [3, 2, 4]), ([3, 0, 0], [4, 2, 3]));
        let mirror = BlockTransform { mirror: Mirror::X, rotation: Rotation::None };
        assert_eq!(mirror.apply([0, 0, 0], [5, 1, 7]).0, [4, 0, 0]);
    }
}
