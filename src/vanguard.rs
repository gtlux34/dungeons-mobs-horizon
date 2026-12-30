//! Skeleton Vanguard: timed melee, sustained shield use, and independent navigation.
use mod_api::*;
use std::{collections::HashMap,sync::{Mutex,atomic::{AtomicU32,Ordering}}};
pub const KIND:&str="dungeons_mobs:skeleton_vanguard";pub const ROYAL:&str="dungeons_mobs:royal_guard";
const ATTACK:i32=22;
const ACTION:i32=12; // original remaining tick 10 of 22
const HEAD:u8=1;const CHEST:u8=2;const LEGS:u8=4;const SWORD:u8=8;const SHIELD:u8=16;const BOOTS:u8=32;
#[derive(Clone,Copy)]struct State{control:crate::caster_control::Control,attack:i32,block:i32,disable:i32,seed:u64,equip:bool,flags:u8,sync:u8,royal:bool,doors:bool,slowed:bool}
#[derive(Default)]pub struct Vanguard{states:Mutex<HashMap<u32,State>>,retaliation:Mutex<HashMap<u32,u32>>,authorized:AtomicU32,blocked:Mutex<Vec<(u32,i32,u32,bool)>>}
fn roll(s:&mut u64,n:u64)->bool{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*s>>32)%n==0}
fn packet(s:State)->(u8,i32){(128|((s.flags&31)<<2)|if s.attack>0{1}else if s.block>0{2}else{0},(if s.attack>0{s.attack}else{0})+(if s.royal&&s.flags&BOOTS!=0{64}else{0}))}
fn gear(royal:bool)->&'static [(EquipmentSlot,&'static str,u8)]{if royal{&[(EquipmentSlot::Head,"dungeons_mobs:royal_guard_helmet",HEAD),(EquipmentSlot::Chest,"dungeons_mobs:royal_guard_chestplate",CHEST),(EquipmentSlot::Legs,"dungeons_mobs:royal_guard_leggings",LEGS),(EquipmentSlot::Feet,"dungeons_mobs:royal_guard_boots",BOOTS),(EquipmentSlot::MainHand,"minecraft:iron_axe",SWORD),(EquipmentSlot::OffHand,"dungeons_mobs:royal_guard_shield",SHIELD)]}else{&[(EquipmentSlot::Head,"dungeons_mobs:vanguard_helmet",HEAD),(EquipmentSlot::Chest,"dungeons_mobs:vanguard_chestplate",CHEST),(EquipmentSlot::Legs,"dungeons_mobs:vanguard_leggings",LEGS),(EquipmentSlot::MainHand,"minecraft:iron_sword",SWORD),(EquipmentSlot::OffHand,"dungeons_mobs:vanguard_shield",SHIELD)]}}
fn equip(h:&mut dyn ServerHost,l:LivingRef,slot:EquipmentSlot,id:&str){if l.equipment(h,slot).is_none(){if let Some(st)=Identifier::parse(id).ok().and_then(|k|h.item_key(&k)).and_then(|i|ItemStack::new(i,1)){let _=l.set_equipment(h,slot,Some(st));}}}
fn matching(h:&dyn Host,l:LivingRef,s:EquipmentSlot,id:&str)->bool{l.equipment(h,s).is_some_and(|x|x.item().id(h)==id)}
impl Vanguard{
 pub fn join(&self,id:u32,kind:&str,loaded:bool){if matches!(kind,KIND|ROYAL){self.states.lock().unwrap().insert(id,State{control:Default::default(),attack:0,block:0,disable:0,seed:id as u64+785333,equip:!loaded,flags:0,sync:0,royal:kind==ROYAL,doors:false,slowed:false});}}
 pub fn leave(&self,id:u32,kind:&str){if matches!(kind,KIND|ROYAL){self.states.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();self.blocked.lock().unwrap().clear();}
 pub fn cancel_native(&self,id:u32)->bool{self.authorized.load(Ordering::Relaxed)!=id&&self.states.lock().unwrap().contains_key(&id)}
 pub fn hurt(&self,id:u32,by:u32){if id!=by&&self.states.lock().unwrap().contains_key(&id){self.retaliation.lock().unwrap().insert(id,by);}}
 pub fn track(&self,h:&mut dyn ServerHost,ev:&PlayerStartTrackingEvent){if !matches!(ev.kind,KIND|ROYAL){return;}if let(Some(s),Some(p))=(self.states.lock().unwrap().get(&ev.entity).copied(),h.player(ev.player)){let(mode,age)=packet(s);crate::caster_visual::send(h,p,ev.entity,mode,age);}}
 pub fn block_damage(&self,h:&dyn LevelRandomHost,ev:&LivingIncomingDamageEvent)->bool{
  if !matches!(ev.kind,KIND|ROYAL)||ev.container.original()<=0.{return false;}
  let id=ev.entity as u32;let active=self.states.lock().unwrap().get(&id).is_some_and(|s|s.block>=5&&s.disable==0&&s.flags&SHIELD!=0);if !active{return false;}
  let Some(pos)=ev.source.position else{return false;};let tags=h.tags();let bypass=Identifier::parse("minecraft:bypasses_shield").ok().and_then(|k|tags.key(&k)).and_then(|k|tags.damage_type_in_tag(ev.source.damage_type,k));if bypass!=Some(false)&&!matches!(ev.source.damage_type,"minecraft:mob_attack"|"minecraft:player_attack"|"minecraft:arrow"|"minecraft:trident"){return false;}if bypass==Some(true){return false;}
  let dx=pos[0]-ev.victim.position[0];let dz=pos[2]-ev.victim.position[2];if dx*ev.victim.view[0]+dz*ev.victim.view[2]<=0.{return false;}
  let axe=ev.weapon.is_some_and(|w|Identifier::parse("minecraft:axes").ok().and_then(|k|tags.key(&k)).and_then(|k|tags.is_in_tag(w.item(),k))==Some(true));let wear=if ev.container.original()>=3.{(1.+ev.container.original().floor()).min(336.)as i32}else{0};
  self.blocked.lock().unwrap().push((id,wear,ev.source.causing.max(0)as u32,axe));true
 }
 pub fn tick(&self,h:&mut dyn ServerHost){
  for(id,wear,by,axe)in std::mem::take(&mut *self.blocked.lock().unwrap()){
   if let Some(e)=h.entity(id){if let Some(l)=h.living(e){if wear>0{let _=l.hurt_and_break(h,EquipmentSlot::OffHand,wear);}let disabled=axe||h.entity(by).and_then(|e|h.living(e)).and_then(|a|a.equipment(h,EquipmentSlot::MainHand)).is_some_and(|w|w.item().id(h).ends_with("_axe"));
    let royal=self.states.lock().unwrap().get(&id).is_some_and(|s|s.royal);let broken=!matching(h,l,EquipmentSlot::OffHand,if royal{"dungeons_mobs:royal_guard_shield"}else{"dungeons_mobs:vanguard_shield"});if disabled||broken{if let Some(s)=self.states.lock().unwrap().get_mut(&id){s.disable=100;s.block=0;s.sync=0;}let _=l.release_using_item(h);let _=e.play_sound(h,"minecraft:item.shield.break",1.,1.);}else{let _=e.play_sound(h,"minecraft:item.shield.block",1.,1.);}
   }}
  }
  let states:Vec<_>=self.states.lock().unwrap().iter().map(|(&i,&s)|(i,s)).collect();
  for(id,mut s)in states{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(p))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}
   if s.equip{for &(slot,item,_)in gear(s.royal){equip(h,l,slot,item);}s.equip=false;}if s.royal&&!s.doors{let _=m.set_can_open_doors(h,true);s.doors=true;}
   let before=packet(s).0;s.sync=s.sync.saturating_sub(1);
   // Read equipment only when needed for the phase/periodic synchronization.
   if s.sync==0{let mut f=0;for &(slot,item,bit)in gear(s.royal){if matching(h,l,slot,item){f|=bit;}}s.flags=f;}
   if s.control.initialize(h,e,m){
    let by=self.retaliation.lock().unwrap().remove(&id);let t=s.control.update(h,e,m,l,level,p,false,by);
    s.disable=(s.disable-1).max(0);
    let mut began=false;
    if s.block>0{s.block+=1;if l.used_item_hand(h)!=Some(Hand::Off)||s.flags&SHIELD==0||s.disable>0||t.is_none()||s.block>=if s.royal{160}else{120}||s.royal&&e.damage_cooldown_time(h).is_some_and(|v|v>0){let _=l.release_using_item(h);s.block=0;}}
    if let Some(t)=t{let target=t.entity();if let Some(q)=target.position(h){let dist=(q[0]-p[0]).hypot(q[1]-p[1]).hypot(q[2]-p[2]);let los=l.has_line_of_sight(h,target)==Some(true);let yaw=(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);
      if s.attack>0{s.attack+=1;if s.attack==ACTION{let _=e.play_sound(h,if s.royal{"dungeons_mobs:entity.royal_guard.attack"}else{"dungeons_mobs:entity.skeleton_vanguard.attack"},if s.royal{1.25}else{1.},1.);if dist<if s.royal{3.5}else{4.}{let blocking=if s.royal{h.living(target).filter(|l|l.is_blocking(h)==Some(true)).and_then(|l|l.used_item_hand(h).and_then(|hand|l.equipment(h,if hand==Hand::Main{EquipmentSlot::MainHand}else{EquipmentSlot::OffHand})).map(|item|(l,item.item().id(h))))}else{None};self.authorized.store(id,Ordering::Relaxed);let _=m.do_hurt_target(h,target);self.authorized.store(0,Ordering::Relaxed);if let Some((victim,group))=blocking{if let Some(player)=target.known_uuid(h).and_then(|u|h.player(u)){let _=player.set_item_cooldown(h,&group,60);let _=victim.release_using_item(h);}}}}
       if s.attack>=if s.royal{27}else{ATTACK}{s.attack=0;if s.disable==0&&s.flags&SHIELD!=0&&roll(&mut s.seed,if s.royal{6}else{4})&&l.start_using_item(h,Hand::Off){s.block=1;}}
      }else if s.block==0{
       let reach=if s.royal{2.5}else{4.*0.66*0.66+target.dimensions(h).map(|a|a[0]as f64).unwrap_or(0.6)};
       if los&&dist<=reach{let _=m.stop(h);s.attack=1;began=true;}
       else if s.disable==0&&s.flags&SHIELD!=0&&(if s.royal{los&&dist<=7.5&&roll(&mut s.seed,100)}else{!los||dist<=10.&&roll(&mut s.seed,60)})&&l.start_using_item(h,Hand::Off){s.block=1;}
      }
    }}else{s.attack=0;}
    if s.royal&&(s.block>0)!=s.slowed{if let Ok(modifier)=Identifier::parse("dungeons_mobs:royal_guard_blocking"){if s.block>0{let _=l.replace_attribute_modifier(h,"minecraft:movement_speed",AttributeModifier::new(modifier,-0.1,AttributeOperation::AddValue),ModifierLifetime::Transient);}else{let _=l.remove_attribute_modifier(h,"minecraft:movement_speed",&modifier);}}s.slowed=s.block>0;}
    s.control.navigate(h,m,level,p,t,false,s.attack>0||began,Some(if s.royal{2.2}else{1.6}));
   }
   let(mode,age)=packet(s);if mode!=before||s.sync==0{crate::caster_visual::broadcast(h,e,mode,age);s.sync=10;}
   if let Some(x)=self.states.lock().unwrap().get_mut(&id){*x=s;}
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn action_timing(){assert_eq!(ATTACK-ACTION,10);assert_eq!(128|(31<<2)|2,254);}}