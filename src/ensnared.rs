//! Ensnared is an actual registered effect (HUD, milk/commands, save/LAN).
//! The read-only per-effect tick queues affected entities; one server-end
//! pass immobilizes only them. Transient movement modifier is removed when
//! the active effect stops. No world-wide search or tick on unaffected mobs.
use mod_api::*;use std::{collections::HashSet,sync::Mutex};
pub const KIND:&str="dungeons_mobs:ensnared";
#[derive(Default)]pub struct Ensnared{pending:Mutex<HashSet<u32>>,active:Mutex<HashSet<u32>>}
pub fn active(h:&dyn Host,e:EntityRef)->bool{h.living(e).and_then(|l|l.effects(h)).is_some_and(|v|v.iter().any(|x|x.id.id(h)==KIND))}
pub fn apply(h:&mut dyn ServerHost,e:EntityRef){if let(Some(l),Some(k))=(h.living(e),h.effect_key(KIND)){let _=l.add_effect(h,&ActiveEffect::new(k,100,0,false,true,true));}}
impl Ensnared{
 pub fn blocked(&self,id:u32)->bool{self.active.lock().unwrap().contains(&id)||self.pending.lock().unwrap().contains(&id)}
 pub fn should_tick(&self,h:&dyn Host,e:&mut ShouldApplyEffectTickThisTickEvent){if e.effect.id(h)==KIND{e.apply=true;}}
 pub fn queue(&self,h:&dyn Host,e:&ApplyEffectTickEvent){if e.effect.id(h)==KIND{self.pending.lock().unwrap().insert(e.holder.entity().id());}}
 pub fn clear(&self){self.pending.lock().unwrap().clear();self.active.lock().unwrap().clear();}
 pub fn tick(&self,h:&mut dyn ServerHost){
  let now=std::mem::take(&mut*self.pending.lock().unwrap());let mut old=self.active.lock().unwrap();let modifier=Identifier::parse("dungeons_mobs:ensnared_speed").unwrap();
  for id in old.difference(&now){if let Some(e)=h.entity(*id){if let Some(l)=h.living(e){let _=l.remove_attribute_modifier(h,"minecraft:movement_speed",&modifier);}}}
  for id in &now{let Some(e)=h.entity(*id)else{continue;};let Some(l)=h.living(e)else{continue;};if !old.contains(id){let _=l.replace_attribute_modifier(h,"minecraft:movement_speed",AttributeModifier::new(modifier.clone(),-5.,AttributeOperation::AddMultipliedTotal),ModifierLifetime::Transient);}if let Some(v)=e.velocity(h){if v[0]!=0.||v[2]!=0.{let _=e.set_velocity(h,[0.,v[1],0.]);}}}
  *old=now;
 }
}

pub fn side_block(h:&HostSide,uid:u128)->bool{match h{HostSide::Server(h)=>h.player(uid).is_some_and(|p|active(*h,p.entity())),HostSide::Client(h)=>h.local_player().is_some_and(|p|active(*h,p.entity()))}}
pub fn side_entity(h:&HostSide,id:Option<i32>)->bool{let Some(id)=id.filter(|i|*i>=0)else{return false;};match h{HostSide::Server(h)=>h.entity(id as u32).is_some_and(|e|active(*h,e)),HostSide::Client(h)=>h.entity(id as u32).is_some_and(|e|active(*h,e))}}
