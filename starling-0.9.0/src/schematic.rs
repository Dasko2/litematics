//! Bounded Litematica NBT reader. Gzip and raw NBT are accepted.
use serde::Deserialize;
use std::{collections::BTreeMap,io::{Cursor,Read}};
#[derive(Debug)] pub enum Error { Io(std::io::Error), Nbt(fastnbt::error::Error), InvalidDimensions, Palette, PackedData, Index }
impl From<std::io::Error> for Error { fn from(v:std::io::Error)->Self{Self::Io(v)} }
impl From<fastnbt::error::Error> for Error { fn from(v:fastnbt::error::Error)->Self{Self::Nbt(v)} }
#[derive(Debug,Clone,Copy,Deserialize)] pub struct Pos { pub x:i32,pub y:i32,pub z:i32 }
#[derive(Debug,Clone,Deserialize)] pub struct State { #[serde(rename="Name")] pub name:String, #[serde(rename="Properties",default)] pub properties:Option<BTreeMap<String,String>> }
#[derive(Debug,Clone,Deserialize)] pub struct Region { #[serde(rename="Position")] pub position:Pos, #[serde(rename="Size")] pub size:Pos, #[serde(rename="BlockStatePalette")] pub palette:Vec<State>, #[serde(rename="BlockStates",default)] pub packed:Option<Vec<i64>> }
#[derive(Debug,Deserialize)] struct Root { #[serde(rename="Metadata",default)] metadata:Option<Meta>, #[serde(rename="Regions")] regions:BTreeMap<String,Region> }
#[derive(Debug,Deserialize)] struct Meta { #[serde(rename="Name",default)] name:Option<String> }
pub fn parse(bytes:&[u8],limit:usize)->Result<super::Schematic,Error>{
 let raw=if bytes.starts_with(&[0x1f,0x8b]) { let mut d=flate2::read::GzDecoder::new(Cursor::new(bytes)); let mut o=Vec::new(); d.read_to_end(&mut o)?; o } else {bytes.to_vec()};
 if raw.len()>64*1024*1024 {return Err(Error::InvalidDimensions)}
 let root:Root=fastnbt::from_bytes(&raw)?; let mut out=super::Schematic::default(); out.name=root.metadata.and_then(|m|m.name).unwrap_or_else(||"Imported schematic".into());
 for region in root.regions.values(){ let sx=region.size.x.unsigned_abs() as usize;let sy=region.size.y.unsigned_abs() as usize;let sz=region.size.z.unsigned_abs() as usize; let count=sx.checked_mul(sy).and_then(|v|v.checked_mul(sz)).ok_or(Error::InvalidDimensions)?; if count==0||count>limit||out.blocks.len().saturating_add(count)>limit{return Err(Error::InvalidDimensions)} if region.palette.is_empty(){return Err(Error::Palette)}
 let indices=decode(&region,count)?; let base=out.blocks.len();
 for (i,pi) in indices.into_iter().enumerate(){let st=region.palette.get(pi).ok_or(Error::Index)?;let name=state_label(st); let x=(i%sx) as i32;let z=((i/sx)%sz) as i32;let y=(i/(sx*sz)) as i32; if name!="minecraft:air" { *out.materials.entry(name.clone()).or_insert(0)+=1; out.blocks.push(super::Block{pos:[region.position.x+x,region.position.y+y,region.position.z+z],state:name}); }}
 let _=base; out.size[0]=out.size[0].max(region.position.x+sx as i32);out.size[1]=out.size[1].max(region.position.y+sy as i32);out.size[2]=out.size[2].max(region.position.z+sz as i32);
 }
 Ok(out)
}

#[derive(Debug,Deserialize)] struct SpongeV2 {
 #[serde(rename="Width")] width:i16, #[serde(rename="Height")] height:i16, #[serde(rename="Length")] length:i16,
 #[serde(rename="Palette")] palette:BTreeMap<String,i32>,
 #[serde(rename="BlockData")] data:Vec<i8>,
}
/// Decode Sponge Schematic v2 (.schem) palette + VarInt block data.
pub fn parse_sponge_v2(bytes:&[u8],limit:usize)->Result<super::Schematic,Error>{
 let raw=if bytes.starts_with(&[0x1f,0x8b]){let mut d=flate2::read::GzDecoder::new(Cursor::new(bytes));let mut o=Vec::new();d.read_to_end(&mut o)?;o}else{bytes.to_vec()};
 if raw.len()>64*1024*1024{return Err(Error::InvalidDimensions)}
 let root:SpongeV2=fastnbt::from_bytes(&raw)?;
 let sx=root.width as usize;let sy=root.height as usize;let sz=root.length as usize;
 let count=sx.checked_mul(sy).and_then(|v|v.checked_mul(sz)).ok_or(Error::InvalidDimensions)?;
 if sx==0||sy==0||sz==0||count>limit{return Err(Error::InvalidDimensions)}
 let mut by_id=vec![String::new();root.palette.len()];
 for (name,id) in root.palette {if id<0||id as usize>=by_id.len(){return Err(Error::Palette)}by_id[id as usize]=name;}
 if by_id.iter().any(String::is_empty){return Err(Error::Palette)}
 let encoded:Vec<u8>=root.data.into_iter().map(|v|v as u8).collect();
 let mut cursor=0usize;let mut out=super::Schematic::default();out.name="Sponge schematic".into();out.size=[sx as i32,sy as i32,sz as i32];
 for i in 0..count {
  let mut value=0u32;let mut shift=0;loop{let byte=*encoded.get(cursor).ok_or(Error::PackedData)?;cursor+=1;value|=((byte&0x7f) as u32).checked_shl(shift).ok_or(Error::PackedData)?;if byte&0x80==0{break;}shift+=7;if shift>=35{return Err(Error::PackedData)}}
  let state=by_id.get(value as usize).ok_or(Error::Index)?.clone();if state=="minecraft:air"{continue}
  let x=(i%sx) as i32;let z=((i/sx)%sz) as i32;let y=(i/(sx*sz)) as i32;
  *out.materials.entry(state.clone()).or_insert(0)+=1;out.blocks.push(super::Block{pos:[x,y,z],state});
 }
 Ok(out)
}

fn decode(r:&Region,count:usize)->Result<Vec<usize>,Error>{
 if r.palette.len()==1{return Ok(vec![0;count])}
 let bits=(usize::BITS-(r.palette.len()-1).leading_zeros()).max(2) as usize;
 let per=64/bits; if per==0{return Err(Error::PackedData)}
 let data=r.packed.as_ref().ok_or(Error::PackedData)?;
 let mask=(1u64<<bits)-1; let mut out=Vec::with_capacity(count);
 for i in 0..count { let word=*data.get(i/per).ok_or(Error::PackedData)? as u64; let shift=(i%per)*bits; out.push(((word>>shift)&mask) as usize); }
 Ok(out)
}

#[derive(Debug,Deserialize)]
struct VanillaStructure {
 #[serde(rename="size")] size:Vec<i32>,
 #[serde(rename="palette")] palette:Vec<State>,
 #[serde(rename="blocks")] blocks:Vec<VanillaBlock>,
}
#[derive(Debug,Deserialize)]
struct VanillaBlock { #[serde(rename="pos")] pos:Vec<i32>, #[serde(rename="state")] state:i32 }

/// Import vanilla structure NBT files (.nbt), including gzip-compressed files.
pub fn parse_vanilla_nbt(bytes:&[u8],limit:usize)->Result<super::Schematic,Error>{
 let raw=inflate(bytes)?;
 if raw.len()>64*1024*1024{return Err(Error::InvalidDimensions)}
 let root:VanillaStructure=fastnbt::from_bytes(&raw)?;
 if root.size.len()!=3 || root.size.iter().any(|v|*v<=0) || root.palette.is_empty(){return Err(Error::InvalidDimensions)}
 let volume=(root.size[0] as usize).checked_mul(root.size[1] as usize).and_then(|v|v.checked_mul(root.size[2] as usize)).ok_or(Error::InvalidDimensions)?;
 if volume>limit || root.blocks.len()>limit{return Err(Error::InvalidDimensions)}
 let mut out=super::Schematic::default();out.name="Vanilla structure".into();out.size=[root.size[0],root.size[1],root.size[2]];
 for b in root.blocks {
  if b.pos.len()!=3 || b.state<0{return Err(Error::Index)}
  let state=root.palette.get(b.state as usize).ok_or(Error::Index)?;
  if state.name=="minecraft:air"{continue}
  let p=[b.pos[0],b.pos[1],b.pos[2]];
  if p.iter().zip(out.size).any(|(v,n)|*v<0||*v>=n){return Err(Error::InvalidDimensions)}
  let label=state_label(state);
  *out.materials.entry(label.clone()).or_insert(0)+=1;
  out.blocks.push(super::Block{pos:p,state:label});
 }
 Ok(out)
}

#[derive(Debug,Deserialize)]
struct LegacySchematic {
 #[serde(rename="Width")] width:i16, #[serde(rename="Height")] height:i16, #[serde(rename="Length")] length:i16,
 #[serde(rename="Blocks")] blocks:Vec<i8>, #[serde(rename="Data")] data:Vec<i8>,
 #[serde(rename="AddBlocks",default)] add_blocks:Option<Vec<i8>>,
}
/// Import classic MCEdit .schematic files. Unknown legacy numeric IDs are preserved.
pub fn parse_legacy_schematic(bytes:&[u8],limit:usize)->Result<super::Schematic,Error>{
 let raw=inflate(bytes)?;
 if raw.len()>64*1024*1024{return Err(Error::InvalidDimensions)}
 let root:LegacySchematic=fastnbt::from_bytes(&raw)?;
 let sx=root.width as usize;let sy=root.height as usize;let sz=root.length as usize;
 let count=sx.checked_mul(sy).and_then(|v|v.checked_mul(sz)).ok_or(Error::InvalidDimensions)?;
 if sx==0||sy==0||sz==0||count>limit||root.blocks.len()!=count||root.data.len()!=count{return Err(Error::InvalidDimensions)}
 let mut out=super::Schematic::default();out.name="Legacy schematic".into();out.size=[sx as i32,sy as i32,sz as i32];
 for i in 0..count {
  let mut id=root.blocks[i] as u8 as u16;
  if let Some(add)=&root.add_blocks {let packed=*add.get(i/2).ok_or(Error::PackedData)? as u8;let high=if i%2==0{packed&0x0f}else{packed>>4};id|=(high as u16)<<8;}
  let meta=root.data[i] as u8;
  if id==0{continue}
  let label=format!("legacy:{}:{}",id,meta);
  let x=(i%sx) as i32;let z=((i/sx)%sz) as i32;let y=(i/(sx*sz)) as i32;
  *out.materials.entry(label.clone()).or_insert(0)+=1;
  out.blocks.push(super::Block{pos:[x,y,z],state:label});
 }
 Ok(out)
}

fn inflate(bytes:&[u8])->Result<Vec<u8>,Error>{
 if bytes.starts_with(&[0x1f,0x8b]){let mut d=flate2::read::GzDecoder::new(Cursor::new(bytes));let mut out=Vec::new();d.read_to_end(&mut out)?;Ok(out)}else{Ok(bytes.to_vec())}
}
fn state_label(state:&State)->String{
 let mut label=state.name.clone();
 if let Some(properties)=&state.properties {if !properties.is_empty(){label.push('[');for (i,(k,v)) in properties.iter().enumerate(){if i>0{label.push(',')}label.push_str(k);label.push('=');label.push_str(v);}label.push(']');}}
 label
}


#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn packed_states_use_non_crossing_longs(){
  let palette=(0..14).map(|i|State{name:format!("minecraft:test_{i}"),properties:None}).collect();
  let bits=4usize; let per=64/bits; let mut words=vec![0i64;2];
  for i in 0..14 { words[i/per] |= (i as i64) << ((i%per)*bits); }
  let region=Region{position:Pos{x:0,y:0,z:0},size:Pos{x:14,y:1,z:1},palette,packed:Some(words)};
  assert_eq!(decode(&region,14).unwrap(),(0..14).collect::<Vec<_>>());
 }
 #[test]
 fn block_state_properties_are_kept(){
  let state=State{name:"minecraft:oak_log".into(),properties:Some(BTreeMap::from([("axis".into(),"x".into())]))};
  assert_eq!(state_label(&state),"minecraft:oak_log[axis=x]");
 }
}
