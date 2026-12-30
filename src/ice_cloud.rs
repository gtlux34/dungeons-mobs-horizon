//! Authoritative Iceologer cloud: a real native general entity, not a block
//! placement or a decorative damage timer. Original motion/impact in mechanics.
use mod_api::*;use std::{collections::HashMap,sync::Mutex};
use crate::{iceologer_mechanics as rules,visual_bridge::{self,Visual}};
pub const KIND:&str="dungeons_mobs:ice_cloud";
#[derive(Clone,Copy)]struct Saved{clock:rules::Clock,owner:Option<u128>,target:Option<u128>,visual:Option<u128>,vy:f64,seed:u64}
fn blank()->Saved{Saved{clock:rules::Clock::new(),owner:None,target:None,visual:None,vy:0.,seed:1}}
fn phase(n:i32)->rules::Phase{use rules::Phase::*;match n{1=>Hover,2=>Warn,3=>Fall,4=>Land,5=>Done,_=>Form}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Phase".into(),Tag::Int(s.clock.phase as i32));n.insert("Age".into(),Tag::Int(i32::from(s.clock.age)));n.insert("FormedAge".into(),Tag::Int(i32::from(s.clock.formed_age)));n.insert("VY".into(),Tag::Double(s.vy.to_bits()));n.insert("Seed".into(),Tag::Long(s.seed as i64));for(k,u)in[("Owner",s.owner),("Target",s.target),("Visual",s.visual)]{if let Some(u)=u{n.insert(k.into(),Tag::String(format!("{u:032x}").as_str().into()));}}Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let get=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};let uuid=|k:&str|match n.get(&k.into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};let vy=match n.get(&"VY".into()){Some(Tag::Double(x))=>f64::from_bits(*x),_=>0.};Ok(Saved{clock:rules::Clock{phase:phase(get("Phase")),age:get("Age").clamp(0,151)as u16,formed_age:get("FormedAge").clamp(0,151)as u16},owner:uuid("Owner"),target:uuid("Target"),visual:uuid("Visual"),vy:if vy.is_finite(){vy.clamp(-64.,0.)}else{0.},seed:match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>1}})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"ice_cloud_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct Carrier{e:EntityRef,pos:[f64;3]}
#[derive(Default)]pub struct Clouds{active:Mutex<HashMap<u32,Option<u128>>>,carriers:Mutex<HashMap<u32,Carrier>>,retire:Mutex<Vec<EntityRef>>}
pub fn register(r:&mut dyn Registrar){r.declare_general_entity("ice_cloud",GeneralEntityCategory::Misc,2.,1.,GeneralSavePolicy::Save,true,6,1,1,&[]).expect("ice_cloud registration");}
fn rand(s:&mut u64)->f64{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((*s>>11)as f64+1.)/(1u64<<53)as f64}
fn gauss(s:&mut u64)->f64{(-2.*rand(s).min(1.).ln()).sqrt()*(std::f64::consts::TAU*rand(s)).cos()}
fn visual_phase(c:rules::Clock)->(Visual,i32){use rules::Phase::*;let kind=match c.phase{Form=>Visual::IceForm,Hover=>Visual::IceHover,Warn=>Visual::IceWarn,Fall=>Visual::IceFall,Land|Done=>Visual::IceLand};(kind,i32::from(c.age))}
fn dist(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn sound(h:&mut dyn ServerHost,e:EntityRef,what:&str,volume:f32,seed:&mut u64){let pitch=((rand(seed)-rand(seed))*0.2+1.)as f32;let _=e.play_sound(h,what,volume,pitch);}
fn land(h:&mut dyn ServerHost,e:EntityRef,level:LevelRef,p:[f64;3],s:&mut Saved,owner:Option<EntityRef>){
 if !s.clock.impact(){return;}
 let margin=rules::IMPACT_EXPAND;let lo=[p[0]-1.-margin,p[1]-margin,p[2]-1.-margin];let hi=[p[0]+1.+margin,p[1]+1.+margin,p[2]+1.+margin];
 for t in level.entities_in(h,lo,hi).unwrap_or_default(){if t.is_alive(h)!=Some(true){continue;}if let Some(l)=h.living(t){
  if let Some(key)=h.effect_key("minecraft:slowness"){let _=l.add_effect(h,&ActiveEffect::new(key,rules::SLOW_TICKS,rules::SLOW_AMPLIFIER,false,true,true));}
  let _=t.hurt(h,"minecraft:explosion",rules::DAMAGE,Some(e),owner);
  let _=t.push(h,[gauss(&mut s.seed),0.1,gauss(&mut s.seed)]);
 }}
 sound(h,e,"dungeons_mobs:entity.ice_chunk.land",1.5,&mut s.seed);
}
impl Clouds{
 pub fn join(&self,id:u32,k:&str){if k==KIND{self.active.lock().unwrap().insert(id,None);}}
 pub fn leave(&self,id:u32,k:&str,r:LeaveReason){if k==KIND{self.active.lock().unwrap().remove(&id);if let Some(v)=self.carriers.lock().unwrap().remove(&id){if r.should_destroy(){self.retire.lock().unwrap().push(v.e);}}}}
 pub fn clear(&self){self.active.lock().unwrap().clear();self.carriers.lock().unwrap().clear();self.retire.lock().unwrap().clear();}
 pub fn tracking(&self,h:&mut dyn ServerHost,event:&PlayerStartTrackingEvent){if event.kind!="minecraft:item_display"{return;}let id=self.carriers.lock().unwrap().iter().find_map(|(&id,c)|(c.e.id()==event.entity).then_some(id));if let(Some(id),Some(p))=(id,h.player(event.player)){if let Ok(s)=SAVE.get(h.attachments(),Holder::Entity(id)){let(k,a)=visual_phase(s.clock);visual_bridge::send_kind(h,p,event.entity,k,a);}}}
 pub fn nearby(&self,h:&dyn ServerHost,owner:u128,p:[f64;3])->bool{self.active.lock().unwrap().iter().filter(|(_,u)|**u==Some(owner)).any(|(&id,_)|h.entity(id).and_then(|e|e.position(h)).is_some_and(|q|(0..3).all(|i|(p[i]-q[i]).abs()<=20.)))}
 pub fn spawn(&self,h:&mut dyn ServerHost,level:LevelRef,owner:EntityRef,target:EntityRef)->Option<EntityRef>{
  let mut s=blank();let u=owner.known_uuid(h)?;s.owner=Some(u);s.target=target.known_uuid(h);let mut p=target.position(h)?;p[1]+=target.dimensions(h).map_or(1.8,|d|f64::from(d[1]))+3.;
  let e=level.spawn_entity(h,KIND,p,&EntitySpawn::new(SpawnBody::General))?;s.seed=e.id()as u64+0x11908;let _=e.set_invulnerable(h,true);let _=e.set_no_gravity(h,true);
  if SAVE.set(h.attachments(),Holder::Entity(e.id()),s).is_err(){let _=e.discard(h);return None;}
  self.active.lock().unwrap().insert(e.id(),Some(u));sound(h,e,"dungeons_mobs:entity.ice_chunk.summoned",1.,&mut s.seed);Some(e)
 }
 fn finish(&self,h:&mut dyn ServerHost,e:EntityRef){if let Some(v)=self.carriers.lock().unwrap().remove(&e.id()){let _=v.e.discard(h);}let _=e.discard(h);}
 pub fn tick(&self,h:&mut dyn ServerHost){
  use rules::Phase::*;
  for v in std::mem::take(&mut*self.retire.lock().unwrap()){let _=v.discard(h);}
  let ids:Vec<_>=self.active.lock().unwrap().keys().copied().collect();
  for id in ids{let Some(e)=h.entity(id)else{continue;};let(Some(level),Some(pos))=(e.level(h),e.position(h))else{continue;};if level.entity_ticking(h,pos.map(|x|x.floor()as i32))==Some(false){continue;}let holder=Holder::Entity(id);let Ok(mut s)=SAVE.get(h.attachments(),holder)else{continue;};if s.owner.is_none(){self.finish(h,e);continue;}
   self.active.lock().unwrap().insert(id,s.owner);let prior=s.clock.phase;
   let owner=s.owner.and_then(|u|level.entity_by_uuid(h,EntityUuid(u)));
   let target=s.target.and_then(|u|level.entity_by_uuid(h,EntityUuid(u))).filter(|t|t.is_alive(h)==Some(true)&&h.living(*t).is_some()&&!t.known_uuid(h).and_then(|u|h.player(u)).and_then(|p|p.game_mode(h)).is_some_and(|g|g==GameMode::Spectator));
   s.clock.tick(target.is_some());
   if s.clock.phase==Done{self.finish(h,e);continue;}
   if prior!=s.clock.phase{match s.clock.phase{Hover=>sound(h,e,"dungeons_mobs:entity.ice_chunk.idle_loop",0.5,&mut s.seed),Warn=>sound(h,e,"dungeons_mobs:entity.ice_chunk.fall",1.,&mut s.seed),_=>{}}}
   else if s.clock.phase==Hover&&s.clock.formed_age%80==0{sound(h,e,"dungeons_mobs:entity.ice_chunk.idle_loop",0.5,&mut s.seed);}
   let mut p=pos;
   match s.clock.phase{
    Hover=>{if let Some(t)=target{if let(Some(q),Some(dim))=(t.position(h),t.dimensions(h)){let to=rules::next_hover(pos,q,f64::from(dim[1]));if to!=pos&&level.no_collision(h,Some(e),[to[0]-1.,to[1],to[2]-1.,to[0]+1.,to[1]+1.,to[2]+1.])==Some(true){p=to;}}}},
    Fall=>{s.vy=rules::fall_velocity(s.vy);let to=[pos[0],pos[1]+s.vy,pos[2]];let b=match level.clip_typed(h,pos,to,ClipBlock::Collider,ClipFluid::None,CollisionContext::Entity(e)){Ok(ClipOutcome::Hit(hit))=>Some((dist(pos,hit.location),hit.location)),Ok(ClipOutcome::Miss)=>None,_=>{self.finish(h,e);continue;}};
     let target_hit=level.ray_trace_entities(h,pos,to,0.3,Some(e)).unwrap_or_default().into_iter().filter(|x|x.entity.is_alive(h)==Some(true)&&h.living(x.entity).is_some()&&b.is_none_or(|b|x.distance<=b.0)).min_by(|a,b|a.distance.total_cmp(&b.distance));
     if let Some(hit)=target_hit{p=hit.location;land(h,e,level,p,&mut s,owner);p[1]-=1.;s.vy=0.;}
     else if let Some((_,hit))=b{p=hit;land(h,e,level,p,&mut s,owner);p[1]-=1.;s.vy=0.;}
     else{p=to;}
    },_=>{}
   }
   if p!=pos{let _=e.teleport_to(h,p,None);}
   let cached=self.carriers.lock().unwrap().get(&id).copied().filter(|v|matches!(h.entity_residency(v.e),EntityResidency::InPlace));
   let existing=cached.map(|v|v.e).or_else(||s.visual.and_then(|u|level.entity_by_uuid(h,EntityUuid(u))));
   if let Some(v)=existing.or_else(||e.known_uuid(h).and_then(|u|visual_bridge::spawn_kind(h,level,p,visual_phase(s.clock).0,u))){if cached.is_none_or(|c|c.pos!=p){let _=v.teleport_to(h,p,None);}s.visual=v.known_uuid(h);self.carriers.lock().unwrap().insert(id,Carrier{e:v,pos:p});if cached.is_none()||prior!=s.clock.phase||s.clock.age%10==0{let(k,a)=visual_phase(s.clock);visual_bridge::broadcast_kind(h,v,k,a);}}
   let _=SAVE.set(h.attachments(),holder,s);
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn saved(){let mut s=blank();s.clock.phase=rules::Phase::Fall;s.clock.age=4;s.clock.formed_age=122;s.owner=Some(1);s.target=Some(2);s.visual=Some(3);s.vy=-5.;let b=decode(&encode(&s).unwrap()).unwrap();assert_eq!(s.clock,b.clock);assert_eq!((s.owner,s.target,s.visual,s.vy),(b.owner,b.target,b.visual,b.vy));}}
