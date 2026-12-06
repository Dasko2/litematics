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

use mod_api::{self, ClientHost, ClientTickPreEvent, Flow, Hooks, InputKeyEvent, KeyAction, ScreenRenderPostEvent};
use std::sync::atomic::{AtomicBool, Ordering};
const MOD_ID:&str="litematica";
static OPEN:AtomicBool=AtomicBool::new(false);
static AUTO_OPENED:AtomicBool=AtomicBool::new(false);
#[derive(Default)] struct Litematica;
#[mod_api::horizon_mod]
impl Hooks for Litematica {
 fn input_key(&self,host:&mut dyn ClientHost,event:&mut InputKeyEvent<'_>){
  if event.action==KeyAction::Press && event.key=="key.keyboard.f8" && host.playing(){
   if host.mod_screen()==Some(MOD_ID){host.mod_screen_close(MOD_ID);OPEN.store(false,Ordering::Relaxed);}
   else if host.mod_screen_open(MOD_ID){OPEN.store(true,Ordering::Relaxed);}
  }
 }
 fn client_tick_pre(&self,host:&mut dyn ClientHost,_:&mut ClientTickPreEvent){
  if host.playing() && !AUTO_OPENED.swap(true,Ordering::Relaxed){if host.mod_screen_open(MOD_ID){OPEN.store(true,Ordering::Relaxed);}else{AUTO_OPENED.store(false,Ordering::Relaxed);}}
  if !host.playing(){OPEN.store(false,Ordering::Relaxed);AUTO_OPENED.store(false,Ordering::Relaxed);}
 }
 fn screen_render_post(&self,host:&dyn ClientHost,event:&mut ScreenRenderPostEvent<'_>){
  if host.mod_screen()!=Some(MOD_ID){return;}
  let [w,h]=event.draw.size();let pw=280.0_f32.min(w-20.0);let x=(w-pw)/2.0;let y=(h-180.0)/2.0;
  event.draw.fill([x,y,pw,180.0],0xE0181028);event.draw.fill([x,y,pw,2.0],0xFF9B68FF);
  event.draw.text("Litematica",[x+12.0,y+12.0],0xFFFFFFFF,true);
  event.draw.text("Starling 0.9.0 | Minecraft 26.3",[x+12.0,y+34.0],0xFFD6C8F2,true);
  event.draw.text("Schematic core: enabled",[x+12.0,y+60.0],0xFF9BE7B0,true);
  event.draw.text("Import: .litematic (NBT/gzip)",[x+12.0,y+82.0],0xFFFFFFFF,true);
  event.draw.text("Rotate / mirror / selection / verify",[x+12.0,y+104.0],0xFFFFFFFF,true);
  event.draw.text("Material counting: core ready",[x+12.0,y+126.0],0xFFFFFFFF,true);
  event.draw.text("F8 close | Escape close",[x+12.0,y+154.0],0xFFB8A8D0,true);
 }
 fn screen_key_pressed_pre(&self,host:&dyn ClientHost,event:&mut mod_api::ScreenKeyPressedPreEvent<'_>)->Flow{
  if host.mod_screen()==Some(MOD_ID)&&event.key=="key.keyboard.escape"{OPEN.store(false,Ordering::Relaxed);Flow::Cancel}else{Flow::Continue}
 }
}
