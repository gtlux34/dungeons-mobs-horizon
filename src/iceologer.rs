//! Iceologer: native navigation and source-exact one-cloud cast timing.
use mod_api::*;use std::{collections::HashMap,sync::Mutex};
use crate::{caster_control::Control,ice_cloud::Clouds,iceologer_mechanics as rules};
pub const KIND:&str="dungeons_mobs:iceologer";
const GEAR:[(EquipmentSlot,&str,u8);4]=[(EquipmentSlot::Head,"dungeons_mobs:iceologer_helmet",1),(EquipmentSlot::Chest,"dungeons_mobs:iceologer_chestplate",2),(EquipmentSlot::Legs,"dungeons_mobs:iceologer_leggings",4),(EquipmentSlot::Feet,"dungeons_mobs:iceologer_boots",8)];
#[derive(Clone,Copy,PartialEq)]struct Saved{age:u16,seed:u64}
fn blank()->Saved{Saved{age:0,seed:0}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Age".into(),Tag::Int(i32::from(s.age)));n.insert("Seed".into(),Tag::Long(s.seed as i64));Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{Ok(Saved{age:match n.get(&"Age".into()){Some(Tag::Int(t))=>t.clamp(&0,&60).to_owned()as u16,_=>0},seed:match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>0}})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"iceologer_cast",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct State{s:Saved,control:Control,equip:bool,restore:bool,flags:u8,sync:u8,doors:bool}
#[derive(Default)]pub struct Iceologers{states:Mutex<HashMap<u32,State>>,retaliation:Mutex<HashMap<u32,u32>>}
fn roll(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*s>>32)as u32}
fn packet(s:State)->(u8,i32){(48|s.flags,if s.s.age>0{64+i32::from(s.s.age)}else{0})}
impl Iceologers{
 pub fn join(&self,id:u32,k:&str,loaded:bool){if k==KIND{self.states.lock().unwrap().insert(id,State{s:Saved{age:0,seed:id as u64+0x9941},control:Default::default(),equip:!loaded,restore:loaded,flags:15,sync:0,doors:false});}}
 pub fn leave(&self,id:u32,k:&str){if k==KIND{self.states.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();}
 pub fn cancel_native(&self,id:u32)->bool{self.states.lock().unwrap().contains_key(&id)}
 pub fn hurt(&self,id:u32,by:u32){if id!=by&&self.states.lock().unwrap().contains_key(&id){self.retaliation.lock().unwrap().insert(id,by);}}
 pub fn track(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!=KIND{return;}if let(Some(s),Some(p))=(self.states.lock().unwrap().get(&e.entity).copied(),h.player(e.player)){let (mode,age)=packet(s);crate::caster_visual::send(h,p,e.entity,mode,age);}}
 pub fn tick(&self,h:&mut dyn ServerHost,clouds:&Clouds){let list:Vec<_>=self.states.lock().unwrap().iter().map(|(&i,&s)|(i,s)).collect();for(id,mut st)in list{
  let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(pos))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}
  if st.equip{for(slot,item,_)in GEAR{if l.equipment(h,slot).is_none(){if let Some(s)=Identifier::parse(item).ok().and_then(|i|h.item_key(&i)).and_then(|k|ItemStack::new(k,1)){let _=l.set_equipment(h,slot,Some(s));}}}st.equip=false;}
  if !st.doors{let _=m.set_can_open_doors(h,true);st.doors=true;}
  let holder=Holder::Entity(id);if st.restore{if let Ok(s)=SAVE.get(h.attachments(),holder){if s.seed!=0{st.s=s;}}st.restore=false;}
  let previous=st.s;let before=packet(st);st.sync=st.sync.saturating_sub(1);if st.sync==0{st.flags=0;for(slot,item,bit)in GEAR{if l.equipment(h,slot).is_some_and(|i|i.item().id(h)==item){st.flags|=bit;}}}
  if st.control.initialize(h,e,m){
   let by=self.retaliation.lock().unwrap().remove(&id);let target=st.control.update(h,e,m,l,level,pos,false,by);
   if st.s.age==0&&m.ai_paused(h)!=Some(true){if let Some(t)=target.map(|t|t.entity()){if let Some(p)=t.position(h){
    let d=(p[0]-pos[0]).hypot(p[1]-pos[1]).hypot(p[2]-pos[2]);if d<=12.&&roll(&mut st.s.seed)%rules::CAST_CHANCE==0&&e.known_uuid(h).is_some_and(|u|!clouds.nearby(h,u,pos))&&l.has_line_of_sight(h,t)==Some(true){if m.set_ai_paused(h,true).is_ok(){st.s.age=1;let _=m.stop(h);let _=e.play_sound(h,"dungeons_mobs:entity.iceologer.attack",1.,1.);}}
   }}}
   else if st.s.age>0{
    st.s.age+=1;
    if let Some(t)=target.map(|t|t.entity()){if let Some(q)=t.position(h){let yaw=(-(q[0]-pos[0])).atan2(q[2]-pos[2]).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);}if st.s.age==rules::CAST_ACTION{let _=clouds.spawn(h,level,e,t);}}
    if st.s.age>=rules::CAST{st.s.age=0;let _=m.set_ai_paused(h,false);}
   }
   st.control.ranged_evade(h,e,m,level,pos,target,st.s.age>0,3.,1.2);
  }
  let(mode,age)=packet(st);if mode!=before.0||((age>=64)!=(before.1>=64))||st.sync==0{crate::caster_visual::broadcast(h,e,mode,age);st.sync=10;}
  if previous!=st.s{let _=SAVE.set(h.attachments(),holder,st.s);}if let Some(s)=self.states.lock().unwrap().get_mut(&id){*s=st;}
 }}
}
#[cfg(test)]mod tests{use super::*;#[test]fn saved_cast(){let s=Saved{age:20,seed:55};let a=decode(&encode(&s).unwrap()).unwrap();assert_eq!((a.age,a.seed),(20,55));}}
