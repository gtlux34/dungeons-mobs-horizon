//! Authoritative spell, melee and teleport timers, based on the original goals.
//! Native zombie navigation/targeting is still experimental; block its innate melee.
use mod_api::*;
use crate::hazards::{Hazards,MINE,FIRE};
use std::{collections::HashMap,sync::{Mutex,atomic::{AtomicU32,Ordering}}};
pub const GOLEM:&str="dungeons_mobs:redstone_golem";
pub const WRAITH:&str="dungeons_mobs:wraith";
pub const SPELL:u8=1;pub const MELEE:u8=2;pub const TELEPORT:u8=3;
#[derive(Clone,Copy)]struct State{golem:bool,mode:u8,phase:i32,cooldown:i32,melee_wait:i32,seed:u64,sun_seed:u64,restore:bool,control:crate::caster_control::Control}
#[derive(Clone,Copy)]struct SavedCast{mode:u8,phase:i32,cooldown:i32,melee_wait:i32,seed:u64}
fn default_cast()->SavedCast{SavedCast{mode:0,phase:0,cooldown:0,melee_wait:0,seed:0}}
fn encode_cast(s:&SavedCast)->Result<Compound,AttachmentError>{
 let mut n=Compound::new();for(k,v)in[("Mode",s.mode as i32),("Phase",s.phase),("Cooldown",s.cooldown),("MeleeWait",s.melee_wait)]{n.insert(k.into(),Tag::Int(v));}n.insert("Seed".into(),Tag::Long(s.seed as i64));Ok(n)
}
fn decode_cast(n:&Compound)->Result<SavedCast,AttachmentError>{
 let get=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};
 let seed=match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>0};
 let phase=get("Phase").clamp(0,100);let mode=if phase>0{get("Mode").clamp(1,3)as u8}else{0};
 Ok(SavedCast{mode,phase,cooldown:get("Cooldown").clamp(0,200),melee_wait:get("MeleeWait").clamp(0,20),seed})
}
static CAST:AttachmentType<SavedCast>=AttachmentType{namespace:"dungeons_mobs",name:"caster_phase",default:default_cast,codec:Some(AttachmentCodec{encode:encode_cast,decode:decode_cast}),copy_on_death:false,sync:false};
#[derive(Default)]pub struct Casters{states:Mutex<HashMap<u32,State>>,authorized_hit:AtomicU32,retaliation:Mutex<HashMap<u32,u32>>}
fn rand(s:&mut u64)->f64{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((*s>>11)as f64+1.)/(1u64<<53)as f64}
fn daylight_probability(clock:i64)->f64{let f=(clock as f64/24000.-0.25).rem_euclid(1.);let a=1.-((f*std::f64::consts::PI).cos()+1.)*0.5;let angle=(f+(a-f)/3.)*std::f64::consts::TAU;let light=(angle.cos()*2.+0.5).clamp(0.,1.);if light>0.5{(light-0.4)*2./30.}else{0.}}
pub(crate) fn sunlight(h:&mut dyn ServerHost,level:LevelRef,e:EntityRef,l:LivingRef,seed:&mut u64){
 // The original undead Wraith needs sun sensitivity even when native zombie AI is off.
 // The early probability bound avoids expensive world queries on most ticks.
 let roll=rand(seed);if roll>=0.04{return;}let Some(clock)=level.clock_time(h)else{return;};
 if roll>=daylight_probability(clock)||e.is_in_water(h)==Some(true){return;}
 let Some(eye)=e.eye_position(h)else{return;};let p=eye.map(|v|v.floor()as i32);
 if level.can_see_sky(h,p)!=Some(true)||level.is_raining_at(h,p)==Some(true){return;}
 if let Some(mut helmet)=l.equipment(h,EquipmentSlot::Head){
  if let Some(max)=h.max_damage(helmet.item()).filter(|&x|x>0){let d=helmet.damage().saturating_add((rand(seed)*2.)as u32);if d>=max{let _=l.set_equipment(h,EquipmentSlot::Head,None);}else if d!=helmet.damage(){helmet.set_damage(d);let _=l.set_equipment(h,EquipmentSlot::Head,Some(helmet));}}
  return;
 }
 if e.fire_ticks(h).unwrap_or(0)<160{let _=e.set_remaining_fire_ticks(h,160);}
}
fn gaussian(s:&mut u64)->f64{(-2.*rand(s).min(1.).ln()).sqrt()*(std::f64::consts::TAU*rand(s)).cos()}
fn duration(golem:bool,mode:u8)->i32{if mode==MELEE{15}else if golem{100}else{40}}
fn distance(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn ground(h:&dyn Host,level:LevelRef,p:[f64;3],y0:i32,y1:i32)->Option<[f64;3]>{
 let x=p[0].floor()as i32;let z=p[2].floor()as i32;
 for y in (y0..=y1).rev(){if level.block_face_sturdy(h,[x,y-1,z],BlockFace::Up,SupportType::Full)!=Some(true){continue;}
  let boxes=level.collision_boxes(h,[x as f64,y as f64,z as f64,x as f64+1.,y as f64+1.,z as f64+1.])?;
  let dy=boxes.iter().map(|b|(b[4]-y as f64).clamp(0.,1.)).fold(0.,f64::max);
  return Some([x as f64,y as f64+dy,z as f64]);
 }None
}
fn teleport(h:&mut dyn ServerHost,level:LevelRef,e:EntityRef,q:[f64;3],range:i32,seed:&mut u64)->bool{
 let Some(shape)=level.dimension_shape(h)else{return false;};
 let Some([w,height])=e.dimensions(h)else{return false;};let w=w as f64/2.;let height=height as f64;
 for _ in 0..10{
  let mut p=[q[0]-range as f64+(rand(seed)*2.*range as f64).floor(),q[1],q[2]-range as f64+(rand(seed)*2.*range as f64).floor()];
  let x=p[0].floor()as i32;let z=p[2].floor()as i32;
  let top=(p[1].floor()as i32).min(shape.min_y+shape.height-1);
  if !level.is_loaded(h,[x,top,z]){continue;}
  let mut found=false;
  for y in (shape.min_y..top).rev(){if level.block_face_sturdy(h,[x,y,z],BlockFace::Up,SupportType::Full)==Some(true){
   if level.fluid_state(h,[x,y,z]).is_some_and(|f|!f.is_empty()){break;}
   p[1]=y as f64+1.;found=true;break;
  }}
  if !found||p[1]+height>f64::from(shape.min_y+shape.height){continue;}
  let b=[p[0]-w,p[1],p[2]-w,p[0]+w,p[1]+height,p[2]+w];
  if level.no_collision(h,Some(e),b)!=Some(true){continue;}
  let mut wet=false;for xx in b[0].floor()as i32..=b[3].floor()as i32{for yy in b[1].floor()as i32..=b[4].floor()as i32{for zz in b[2].floor()as i32..=b[5].floor()as i32{if level.fluid_state(h,[xx,yy,zz]).is_some_and(|f|!f.is_empty()){wet=true;}}}}
  if wet{continue;}
  let old=e.position(h);if e.teleport_to(h,p,None){if let Some(old)=old{let _=level.play_sound(h,"dungeons_mobs:entity.wraith.teleport",old,SoundSource::Hostile,1.,1.);}let _=e.game_event(h,"minecraft:teleport");let _=e.play_sound(h,"dungeons_mobs:entity.wraith.teleport",1.,1.);return true;}
 }false
}
fn knockback(h:&mut dyn ServerHost,e:EntityRef,t:EntityRef,strength:f64){
 let Some(v)=t.velocity(h)else{return;};let Some([yaw,_])=e.rotation(h)else{return;};
 let r=h.living(t).and_then(|l|l.attribute_value(h,"minecraft:knockback_resistance")).unwrap_or(0.);
 let s=strength*(1.-r*0.5).max(0.);if s<=0.{return;}
 let a=(yaw as f64).to_radians();let next=[v[0]*0.5-a.sin()*s,if t.on_ground(h)==Some(true){(v[1]*0.5+s).min(0.4)}else{v[1]},v[2]*0.5+a.cos()*s];
 if !t.set_velocity(h,next){let _=t.push(h,[next[0]-v[0],next[1]-v[1],next[2]-v[2]]);}
 if let Some(v)=e.velocity(h){let _=e.set_velocity(h,[v[0]*0.6,v[1],v[2]*0.6]);}
}
impl Casters{
 pub fn join(&self,id:u32,kind:&str,loaded:bool){if kind==GOLEM||kind==WRAITH{self.states.lock().unwrap().insert(id,State{golem:kind==GOLEM,mode:0,phase:0,cooldown:if kind==GOLEM{200}else{0},melee_wait:0,seed:id as u64+12345,sun_seed:id as u64+0xa20319,restore:loaded,control:Default::default()});}}
 pub fn leave(&self,id:u32,kind:&str){if kind==GOLEM||kind==WRAITH{self.states.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.authorized_hit.store(0,Ordering::Relaxed);self.retaliation.lock().unwrap().clear();}
 pub fn on_hurt(&self,victim:u32,attacker:u32){if victim!=attacker&&self.states.lock().unwrap().contains_key(&victim){self.retaliation.lock().unwrap().insert(victim,attacker);}}
 pub fn cancel_native_attack(&self,id:u32)->bool{self.authorized_hit.load(Ordering::Relaxed)!=id&&self.states.lock().unwrap().contains_key(&id)}
 pub fn tracking(&self,h:&mut dyn ServerHost,event:&PlayerStartTrackingEvent){if !matches!(event.kind,GOLEM|WRAITH){return;}let s=self.states.lock().unwrap().get(&event.entity).copied();if let(Some(s),Some(p))=(s,h.player(event.player)){if s.mode!=0{crate::caster_visual::send(h,p,event.entity,s.mode,s.phase);}}}
 pub fn tick(&self,h:&mut dyn ServerHost,hazards:&Hazards){
  let list:Vec<_>=self.states.lock().unwrap().iter().map(|(&id,&s)|(id,s)).collect();
  for(id,mut s)in list{
   let Some(e)=h.entity(id)else{continue;};let(Some(m),Some(l),Some(level),Some(pos))=(h.mob(e),h.living(e),e.level(h),e.position(h))else{continue;};
   if e.is_alive(h)!=Some(true)||!s.control.initialize(h,e,m){continue;}if !s.golem{sunlight(h,level,e,l,&mut s.sun_seed);}if !s.golem&&e.on_ground(h)==Some(false){if let Some(v)=e.velocity(h){if v[1]<0.{let _=e.set_velocity(h,[v[0],v[1]*0.75,v[2]]);}}}
   let holder=Holder::Entity(id);
   if s.restore{if let Ok(saved)=CAST.get(h.attachments(),holder){if saved.seed!=0{s.mode=saved.mode;s.phase=saved.phase.min(duration(s.golem,saved.mode));s.cooldown=saved.cooldown;s.melee_wait=saved.melee_wait;s.seed=saved.seed;if s.phase>0{let _=m.set_ai_paused(h,true);crate::caster_visual::broadcast(h,e,s.mode,s.phase);}}}s.restore=false;}
   let old=(s.mode,s.phase,s.cooldown,s.melee_wait,s.seed);
   let attacker=self.retaliation.lock().unwrap().remove(&id);let target=s.control.update(h,e,m,l,level,pos,s.golem,attacker);
   s.cooldown=(s.cooldown-1).max(0);s.melee_wait=(s.melee_wait-1).max(0);
   if s.mode==0{
    if m.ai_paused(h)!=Some(true){
     if let Some(t)=target{let t=t.entity();let dist=t.position(h).map(|q|distance(q,pos)).unwrap_or(f64::INFINITY);
      let los=l.has_line_of_sight(h,t)==Some(true);
      let next=if s.golem{if s.cooldown==0&&e.on_ground(h)==Some(true){SPELL}else if s.melee_wait==0&&dist*dist<=(2.*e.dimensions(h).map_or(2.66,|d|d[0] as f64)).powi(2)+t.dimensions(h).map_or(0.6,|d|d[0] as f64){MELEE}else{0}}
      else if los&&(dist<=4.||dist>=16.){TELEPORT}else if los&&dist<=14.&&s.cooldown==0{SPELL}else{0};
      if next!=0&&m.set_ai_paused(h,true).is_ok(){s.mode=next;s.phase=1;let _=m.stop(h);let sound=match(s.golem,next){(true,SPELL)=>Some(("dungeons_mobs:entity.redstone_golem.summon_mines",1.5)),(false,SPELL)=>Some(("dungeons_mobs:entity.wraith.attack",1.)),(false,TELEPORT)=>Some(("dungeons_mobs:entity.wraith.idle",1.)),_=>None};if let Some((sound,v))=sound{let _=e.play_sound(h,sound,v,1.);}}
     }
    }
   }else{
    s.phase+=1;
    if let Some(t)=target{let t=t.entity();if let Some(p)=t.eye_position(h){let dx=p[0]-pos[0];let dz=p[2]-pos[2];let yaw=(-dx).atan2(dz).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);}
     if s.golem&&s.mode==SPELL&&s.phase==12{
      for i in 0..14{let p=[pos[0].floor()+gaussian(&mut s.seed)*10.,pos[1],pos[2].floor()+gaussian(&mut s.seed)*10.];let y=pos[1].floor()as i32;if let Some(p)=ground(h,level,p,y-1,y+1){let _=hazards.spawn(h,level,e,MINE,p,4*i);}}
     }else if s.golem&&s.mode==MELEE{
      if s.phase==8{let _=e.play_sound(h,"dungeons_mobs:entity.redstone_golem.attack",1.,1.);}
      if s.phase==9{let damage=l.attribute_value(h,"minecraft:attack_damage").unwrap_or(16.)as f32;self.authorized_hit.store(id,Ordering::Relaxed);let _=t.hurt(h,"minecraft:mob_attack",damage,Some(e),Some(e));self.authorized_hit.store(0,Ordering::Relaxed);let k=l.attribute_value(h,"minecraft:attack_knockback").unwrap_or(3.)*0.5;knockback(h,e,t,k);}
     }else if !s.golem&&s.mode==SPELL&&s.phase==20{
      if crate::settings::enabled(crate::settings::WRAITH_FIRE){if let Some(p)=t.position(h){let y=p[1].floor()as i32;let at=ground(h,level,p,y-3,y+1).unwrap_or(p);let _=hazards.spawn(h,level,e,FIRE,at,0);}}
     }else if !s.golem&&s.mode==TELEPORT&&s.phase==22{
      if let Some(q)=t.position(h){let range=if distance(pos,q)>=16.{10}else{20};let _=teleport(h,level,e,q,range,&mut s.seed);}
     }
    }
    if s.phase>=duration(s.golem,s.mode){if s.mode==SPELL{s.cooldown=if s.golem{200}else{60+(rand(&mut s.seed)*60.)as i32};}else if s.mode==MELEE{s.melee_wait=20;}s.mode=0;s.phase=0;let _=m.set_ai_paused(h,false);}
   }
   s.control.navigate(h,m,level,pos,target,s.golem,s.mode!=0,None);
   if old.0!=s.mode||(s.mode!=0&&s.phase%10==0){crate::caster_visual::broadcast(h,e,s.mode,s.phase);}
   if old!=(s.mode,s.phase,s.cooldown,s.melee_wait,s.seed){let _=CAST.set(h.attachments(),holder,SavedCast{mode:s.mode,phase:s.phase,cooldown:s.cooldown,melee_wait:s.melee_wait,seed:s.seed});}
   if let Some(state)=self.states.lock().unwrap().get_mut(&id){*state=s;}
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn cast_state_roundtrips(){let a=SavedCast{mode:TELEPORT,phase:31,cooldown:119,melee_wait:7,seed:u64::MAX-1};let b=decode_cast(&encode_cast(&a).unwrap()).unwrap();assert_eq!((a.mode,a.phase,a.cooldown,a.melee_wait,a.seed),(b.mode,b.phase,b.cooldown,b.melee_wait,b.seed));}#[test]fn daylight_curve(){assert!(daylight_probability(6000)>0.039);assert_eq!(daylight_probability(18000),0.);assert_eq!(daylight_probability(-6000),0.);}#[test]fn durations_original(){assert_eq!(duration(true,MELEE),15);assert_eq!(duration(true,SPELL),100);assert_eq!(duration(false,TELEPORT),40);}}







