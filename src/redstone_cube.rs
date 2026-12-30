//! Source Redstone Cube: 16 health, 4 contact damage only to players/golems,
//! 20-tick rolling state, fire immunity, no source natural spawn or spawn egg.
use mod_api::*;use std::{collections::HashMap,sync::{Mutex,OnceLock,atomic::{AtomicU32,Ordering}}};
pub const KIND:&str="dungeons_mobs:redstone_cube";pub const ROLL:u8=20;pub const CONTACT:f64=1.2;pub const DAMAGE:f32=4.;
static DUST:OnceLock<ParticleKey>=OnceLock::new();pub fn register(r:&mut dyn Registrar){let _=DUST.set(r.particle_key("minecraft:dust"));}
#[derive(Clone,Copy,Default)]struct State{control:crate::caster_control::Control,roll:u8,sync:u8,check:u8,yaw:f32}
#[derive(Default)]pub struct Cubes{states:Mutex<HashMap<u32,State>>,authorized:AtomicU32}
fn packet(s:State)->(u8,i32){(32|u8::from(s.roll>0),if s.roll>0{i32::from(ROLL-s.roll)}else{0})}
pub fn fire(k:&str)->bool{matches!(k,"minecraft:in_fire"|"minecraft:on_fire"|"minecraft:lava"|"minecraft:hot_floor"|"minecraft:campfire"|"minecraft:fireball"|"minecraft:unattributed_fireball")}
fn valid_contact(a:[f64;3],b:[f64;3])->bool{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])<CONTACT}
impl Cubes{
 pub fn join(&self,id:u32,k:&str){if k==KIND{self.states.lock().unwrap().insert(id,State::default());}}
 pub fn leave(&self,id:u32,k:&str){if k==KIND{self.states.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();}
 pub fn cancel_native(&self,id:u32)->bool{self.authorized.load(Ordering::Relaxed)!=id&&self.states.lock().unwrap().contains_key(&id)}
 pub fn track(&self,h:&mut dyn ServerHost,ev:&PlayerStartTrackingEvent){if ev.kind!=KIND{return;}if let (Some(s),Some(p))=(self.states.lock().unwrap().get(&ev.entity).copied(),h.player(ev.player)){let(m,a)=packet(s);crate::caster_visual::send(h,p,ev.entity,m,a);}}
 pub fn tick(&self,h:&mut dyn ServerHost){let states:Vec<_>=self.states.lock().unwrap().iter().map(|(&id,&s)|(id,s)).collect();for(id,mut s)in states{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(p))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}if e.fire_ticks(h).is_some_and(|n|n>0){let _=e.clear_fire(h);}let before=packet(s).0;s.sync=s.sync.saturating_sub(1);if s.control.initialize(h,e,m){let t=s.control.update(h,e,m,l,level,p,false,None).filter(|t|t.entity().kind(h).map(|k|k.id(h)).as_deref()!=Some("minecraft:player")||t.entity().position(h).is_some_and(|q|(q[1]-p[1]).abs()<=4.));if let Some(q)=t.and_then(|t|t.entity().position(h)){s.yaw=(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32;let _=e.set_rotation(h,s.yaw,0.);}s.control.navigate(h,m,level,p,t,false,false,Some(0.8));let grounded=e.on_ground(h)==Some(true)||e.is_in_water(h)==Some(true);s.roll=if !grounded{0}else{s.roll.saturating_sub(1)};if grounded&&s.roll==0&&e.velocity(h).is_some_and(|v|v[0].hypot(v[2])>0.025){s.roll=ROLL;}
 s.check=s.check.wrapping_add(1);if s.check%2==0{let (lo,hi)=([p[0]-CONTACT,p[1]-CONTACT,p[2]-CONTACT],[p[0]+CONTACT,p[1]+CONTACT,p[2]+CONTACT]);for t in level.entities_in(h,lo,hi).unwrap_or_default(){if !t.kind(h).map(|k|k.id(h)).is_some_and(|k|matches!(k.as_str(),"minecraft:player"|"minecraft:iron_golem"))||!t.position(h).is_some_and(|q|valid_contact(p,q))||l.has_line_of_sight(h,t)!=Some(true){continue;}self.authorized.store(id,Ordering::Relaxed);let damage=l.attribute_value(h,"minecraft:attack_damage").unwrap_or(f64::from(DAMAGE))as f32;let hit=t.hurt(h,"minecraft:mob_attack",damage,Some(e),Some(e))==Some(true);self.authorized.store(0,Ordering::Relaxed);if hit{let _=e.play_sound(h,"minecraft:block.stone.hit",1.,1.);}}}}
 let (mode,age)=packet(s);if mode!=before||s.roll==ROLL||s.sync==0{crate::caster_visual::broadcast(h,e,mode,age);s.sync=10;}if let Some(v)=self.states.lock().unwrap().get_mut(&id){*v=s;}}}
}
pub fn dust(h:&mut dyn ClientHost,p:[f64;3],v:[f64;3]){if let Some(&key)=DUST.get(){let _=h.add_particle(&ParticleOptions::dust(key,[1.,0.,0.],1.),p,v);}}
#[cfg(test)]mod tests{use super::*;#[test]fn source(){assert_eq!((ROLL,DAMAGE),(20,4.));assert!(valid_contact([0.;3],[1.19,0.,0.]));assert!(!valid_contact([0.;3],[1.2,0.,0.]));assert!(fire("minecraft:lava"));assert!(!fire("minecraft:mob_attack"));assert_eq!(packet(State{roll:20,..Default::default()}),(33,0));}}


