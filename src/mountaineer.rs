//! Mountaineer: source7-tick windup with impact on elapsed1, twenty-tick
//! cadence, equipment-aware native melee and collision-based wall climbing.
use mod_api::*;use std::{collections::HashMap,sync::{Mutex,atomic::{AtomicU32,Ordering}}};
pub const KIND:&str="dungeons_mobs:mountaineer";const GEAR:[(EquipmentSlot,&str,u8);5]=[(EquipmentSlot::Head,"dungeons_mobs:mountaineer_helmet",1),(EquipmentSlot::Chest,"dungeons_mobs:mountaineer_chestplate",2),(EquipmentSlot::Legs,"dungeons_mobs:mountaineer_leggings",4),(EquipmentSlot::Feet,"dungeons_mobs:mountaineer_boots",8),(EquipmentSlot::MainHand,"dungeons_mobs:mountaineer_axe",16)];
const LENGTH:u8=7;const ACTION:u8=1;const COOLDOWN:u8=20;
#[derive(Clone,Copy,PartialEq,Eq)]struct Saved{age:u8,wait:u8,seed:u64}
fn blank()->Saved{Saved{age:0,wait:0,seed:0}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Age".into(),Tag::Int(s.age.into()));n.insert("Wait".into(),Tag::Int(s.wait.into()));n.insert("Seed".into(),Tag::Long(s.seed as i64));Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let i=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};Ok(Saved{age:i("Age").clamp(0,8)as u8,wait:i("Wait").clamp(0,20)as u8,seed:match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>0}})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"mountaineer_combat",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct State{s:Saved,control:crate::caster_control::Control,flags:u8,aggressive:bool,climbing:bool,equip:bool,restore:bool,sync:u8}
#[derive(Default)]pub struct Mountaineers{states:Mutex<HashMap<u32,State>>,retaliation:Mutex<HashMap<u32,u32>>,authorized:AtomicU32}
fn packet(s:State)->(u8,i32){(128|((s.flags&31)<<2)|if s.s.age>0{1}else if s.aggressive{2}else{0},i32::from(s.s.age.saturating_sub(1)))}
fn reach(target_width:f64)->f64{4.*0.6*0.6+target_width}
fn roll(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*s>>32)as u32}
fn climb(h:&mut dyn ServerHost,e:EntityRef,l:LevelRef,p:[f64;3],q:[f64;3])->bool{let dx=q[0]-p[0];let dz=q[2]-p[2];let n=dx.hypot(dz);if !n.is_finite()||n<0.001{return false;}let dir=[dx/n,dz/n];let half=f64::from(e.dimensions(h).map_or(0.6,|d|d[0]))*0.5;let ht=f64::from(e.dimensions(h).map_or(1.95,|d|d[1]));let a=[p[0]+dir[0]*0.18,p[1],p[2]+dir[1]*0.18];let collision=e.horizontal_collision(h)==Some(true)||q[1]>p[1]+0.6&&l.has_collisions(h,[a[0]-half,a[1]+0.05,a[2]-half,a[0]+half,a[1]+ht-0.05,a[2]+half])==Some(true);if !collision{if q[1]>p[1]+0.6&&n<=8.{let y=e.velocity(h).map_or(0.,|v|v[1]);let _=e.set_velocity(h,[dir[0]*0.14,y,dir[1]*0.14]);return true;}return false;}let _=e.set_fall_distance(h,0.);let _=e.set_velocity(h,[dir[0]*0.12,0.2,dir[1]*0.12]);true}
impl Mountaineers{
 pub fn join(&self,id:u32,k:&str,loaded:bool){if k==KIND{self.states.lock().unwrap().insert(id,State{s:Saved{seed:id as u64+0x4d4d,..blank()},control:Default::default(),flags:31,aggressive:false,climbing:false,equip:!loaded,restore:loaded,sync:0});}}
 pub fn leave(&self,id:u32,k:&str){if k==KIND{self.states.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();}
 pub fn cancel_native(&self,id:u32)->bool{self.authorized.load(Ordering::Relaxed)!=id&&self.states.lock().unwrap().contains_key(&id)}
 pub fn hurt(&self,id:u32,by:u32){if id!=by&&self.states.lock().unwrap().contains_key(&id){self.retaliation.lock().unwrap().insert(id,by);}}
 pub fn track(&self,h:&mut dyn ServerHost,ev:&PlayerStartTrackingEvent){if ev.kind!=KIND{return;}if let(Some(s),Some(p))=(self.states.lock().unwrap().get(&ev.entity).copied(),h.player(ev.player)){let(m,a)=packet(s);crate::caster_visual::send(h,p,ev.entity,m,a);}}
 pub fn tick(&self,h:&mut dyn ServerHost){let states:Vec<_>=self.states.lock().unwrap().iter().map(|(&id,&s)|(id,s)).collect();for(id,mut st)in states{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(p))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}let holder=Holder::Entity(id);if st.restore{if let Ok(s)=SAVE.get(h.attachments(),holder){if s.seed!=0{st.s=s;}}st.restore=false;}if st.equip{for(slot,item,_)in GEAR{if l.equipment(h,slot).is_none(){if let Some(i)=Identifier::parse(item).ok().and_then(|k|h.item_key(&k)).and_then(|i|ItemStack::new(i,1)){let _=l.set_equipment(h,slot,Some(i));}}}let _=m.set_can_open_doors(h,true);st.equip=false;}
 let previous=st.s;let before=packet(st).0;st.sync=st.sync.saturating_sub(1);if st.sync==0{st.flags=0;for(slot,item,flag)in GEAR{if l.equipment(h,slot).is_some_and(|i|i.item().id(h)==item){st.flags|=flag;}}}
 if st.control.initialize(h,e,m){let by=self.retaliation.lock().unwrap().remove(&id);let t=st.control.update(h,e,m,l,level,p,false,by);st.aggressive=t.is_some();st.s.wait=st.s.wait.saturating_sub(1);st.climbing=false;
 if let Some(target)=t.map(|t|t.entity()){if let Some(q)=target.position(h){let dist=(q[0]-p[0]).hypot(q[1]-p[1]).hypot(q[2]-p[2]);let los=l.has_line_of_sight(h,target)==Some(true);let yaw=(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);
  if st.s.age>0{st.s.age=st.s.age.saturating_add(1);if st.s.age-1==ACTION&&dist<4.{let blocking=h.living(target).filter(|a|a.is_blocking(h)==Some(true)).and_then(|a|a.used_item_hand(h).and_then(|hand|a.equipment(h,if hand==Hand::Main{EquipmentSlot::MainHand}else{EquipmentSlot::OffHand})).map(|i|(a,i.item().id(h))));self.authorized.store(id,Ordering::Relaxed);let _=m.do_hurt_target(h,target);self.authorized.store(0,Ordering::Relaxed);if st.flags&16!=0&&roll(&mut st.s.seed)%4==0{if let Some((a,item))=blocking{if let Some(pl)=target.known_uuid(h).and_then(|u|h.player(u)){let _=pl.set_item_cooldown(h,&item,100);let _=a.release_using_item(h);}}}}if st.s.age>LENGTH{st.s.age=0;}}
  else if st.s.wait==0&&los&&dist<=reach(target.dimensions(h).map_or(0.6,|d|f64::from(d[0]))){st.s.age=1;st.s.wait=COOLDOWN;let _=m.stop(h);}
  if st.s.age==0{st.climbing=climb(h,e,level,p,q);if st.climbing{let _=m.stop(h);}}
 }}else{st.s.age=0;}
 if !st.climbing{st.control.navigate(h,m,level,p,t,false,st.s.age>0,Some(0.7));}
 }
 let(mode,age)=packet(st);if mode!=before||st.sync==0{crate::caster_visual::broadcast(h,e,mode,age);st.sync=10;}if previous!=st.s{let _=SAVE.set(h.attachments(),holder,st.s);}if let Some(v)=self.states.lock().unwrap().get_mut(&id){*v=st;}
 }}
}
#[cfg(test)]mod tests{use super::*;#[test]fn rules(){assert_eq!((LENGTH,ACTION,COOLDOWN),(7,1,20));assert!((reach(0.6)-2.04).abs()<1e-9);let s=Saved{age:3,wait:13,seed:7};assert!(s==decode(&encode(&s).unwrap()).unwrap());}}
