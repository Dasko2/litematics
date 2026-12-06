//! Litematica core for Starling 0.9.0.
//! File parsing and schematic analysis are deliberately separated from the game renderer.

pub mod schematic;

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mirror { #[default] None, X, Z }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rotation { #[default] None, Clockwise90, Clockwise180, Clockwise270 }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Transform { pub mirror: Mirror, pub rotation: Rotation }
impl Transform {
    pub fn apply(self, mut p: [i32;3], s: [i32;3]) -> ([i32;3],[i32;3]) {
        let [x,y,z]=s.map(|v|v.max(1));
        if self.mirror==Mirror::X { p[0]=x-1-p[0]; }
        if self.mirror==Mirror::Z { p[2]=z-1-p[2]; }
        match self.rotation {
            Rotation::None => (p,[x,y,z]),
            Rotation::Clockwise90 => ([z-1-p[2],p[1],p[0]],[z,y,x]),
            Rotation::Clockwise180 => ([x-1-p[0],p[1],z-1-p[2]],[x,y,z]),
            Rotation::Clockwise270 => ([p[2],p[1],x-1-p[0]],[z,y,x]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block { pub pos:[i32;3], pub state:String }
#[derive(Debug, Clone, Default)]
pub struct Schematic { pub name:String, pub size:[i32;3], pub blocks:Vec<Block>, pub materials:BTreeMap<String,usize> }
#[derive(Debug, Clone, Default)]
pub struct Selection { pub first:Option<[i32;3]>, pub second:Option<[i32;3]> }
impl Selection {
    pub fn set_first(&mut self,p:[i32;3]) { self.first=Some(p); }
    pub fn set_second(&mut self,p:[i32;3]) { self.second=Some(p); }
    pub fn bounds(&self)->Option<([i32;3],[i32;3])> {
        let a=self.first?; let b=self.second?;
        Some(([a[0].min(b[0]),a[1].min(b[1]),a[2].min(b[2])],[a[0].max(b[0]),a[1].max(b[1]),a[2].max(b[2])]))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check { Missing, Correct, Extra }
pub fn verify(expected:&Schematic, actual:&BTreeMap<[i32;3],String>)->BTreeMap<[i32;3],Check> {
    let mut result=BTreeMap::new();
    for b in &expected.blocks { result.insert(b.pos,match actual.get(&b.pos) { Some(s) if s==&b.state=>Check::Correct, Some(_)=>Check::Missing, None=>Check::Missing }); }
    for p in actual.keys() { if !result.contains_key(p) { result.insert(*p,Check::Extra); } }
    result
}
