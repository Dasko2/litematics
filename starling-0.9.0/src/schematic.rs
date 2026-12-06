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
 for (i,pi) in indices.into_iter().enumerate(){let st=region.palette.get(pi).ok_or(Error::Index)?;let name=st.name.clone(); let x=(i%sx) as i32;let z=((i/sx)%sz) as i32;let y=(i/(sx*sz)) as i32; if name!="minecraft:air" { *out.materials.entry(name.clone()).or_insert(0)+=1; out.blocks.push(super::Block{pos:[region.position.x+x,region.position.y+y,region.position.z+z],state:name}); }}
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

fn decode(r:&Region,count:usize)->Result<Vec<usize>,Error>{ if r.palette.len()==1{return Ok(vec![0;count])} let bits=(usize::BITS-(r.palette.len()-1).leading_zeros()).max(2) as usize;let data=r.packed.as_ref().ok_or(Error::PackedData)?;let mask=(1u64<<bits)-1;let mut out=Vec::with_capacity(count);for i in 0..count{let b=i.checked_mul(bits).ok_or(Error::PackedData)?;let wi=b/64;let off=b%64;let a=*data.get(wi).ok_or(Error::PackedData)? as u64;let mut v=a>>off;if off+bits>64{let c=*data.get(wi+1).ok_or(Error::PackedData)? as u64;v|=c<<(64-off);}out.push((v&mask) as usize);}Ok(out)}
