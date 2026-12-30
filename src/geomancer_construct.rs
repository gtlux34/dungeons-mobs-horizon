//! Native fixed-size collision pillars. Their display carries visuals only;
//! gameplay stays on the saved native general entity, never temporary blocks.
use mod_api::*;
use crate::{geomancer_mechanics as rules,visual_bridge::{self,Visual}};
use std::{collections::HashMap,sync::{Mutex,OnceLock}};
pub const WALL:&str="dungeons_mobs:geomancer_wall";
pub const BOMB:&str="dungeons_mobs:geomancer_bomb";static DUST:OnceLock<[ParticleKey;3]>=OnceLock::new();static BLOCK_DUST:OnceLock<ParticleKey>=OnceLock::new();
#[derive(Clone,Debug,PartialEq)]struct Saved{life:u16,initial:u16,owner:Option<u128>,visual:Option<u128>,damaged:Vec<u128>}
fn blank()->Saved{Saved{life:0,initial:0,owner:None,visual:None,damaged:Vec::new()}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Life".into(),Tag::Int(s.life.into()));n.insert("Initial".into(),Tag::Int(s.initial.into()));for(k,u)in[("Owner",s.owner),("Visual",s.visual)]{if let Some(u)=u{n.insert(k.into(),Tag::String(format!("{u:032x}").as_str().into()));}}n.insert("Damaged".into(),Tag::List(s.damaged.iter().map(|u|Tag::String(format!("{u:032x}").as_str().into())).collect()));Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let get=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};let uuid=|k:&str|match n.get(&k.into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};let damaged=match n.get(&"Damaged".into()){Some(Tag::List(v))=>v.iter().take(256).filter_map(|t|match t{Tag::String(s)=>s.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None}).collect(),_=>Vec::new()};Ok(Saved{life:get("Life").clamp(0,109)as u16,initial:get("Initial").clamp(0,109)as u16,owner:uuid("Owner"),visual:uuid("Visual"),damaged})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"geomancer_construct",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Default)]pub struct Constructs{active:Mutex<HashMap<u32,bool>>,visuals:Mutex<HashMap<u32,(EntityRef,[f64;3])>>,retire:Mutex<Vec<EntityRef>>}
pub fn register(r:&mut dyn Registrar){let _=DUST.set([r.particle_key("dungeons_mobs:dust_short"),r.particle_key("dungeons_mobs:dust_medium"),r.particle_key("dungeons_mobs:dust_long")]);let _=BLOCK_DUST.set(r.particle_key("minecraft:block"));for name in ["geomancer_wall","geomancer_bomb"]{r.declare_general_entity(name,GeneralEntityCategory::Misc,1.,2.5,GeneralSavePolicy::Save,true,6,2,1,&[]).expect("declare construct");r.set_general_entity_collidable(name,true).expect("native construct collision");}}
fn visual(bomb:bool)->Visual{if bomb{Visual::GeomancerBomb}else{Visual::GeomancerWall}}
fn age(s:&Saved)->i32{100-i32::from(s.life)}
/// Source spawns 25 block fragments and 60 dust sprites once on formation.
/// Three native lifetime groups approximate its 20..59 random lifetime at
/// the same particle count; no guest call per particle or per frame.
fn burst(h:&mut dyn ServerHost,l:LevelRef,p:[f64;3]){
 if let Some(&k)=BLOCK_DUST.get(){if let Some(state)=l.block_state(h,[p[0].floor()as i32,(p[1]-0.2).floor()as i32,p[2].floor()as i32]){let _=l.send_particles(h,&ParticleOptions::simple(k),Some(state),[p[0],p[1]+0.1,p[2]],[0.05,0.05,0.05],0.1,25);}}
 if let Some(keys)=DUST.get(){for &k in keys{let _=l.send_particles(h,&ParticleOptions::simple(k),None,p,[0.05,0.03,0.05],0.24,20);}}
}
fn ground(h:&dyn ServerHost,l:LevelRef,target:[f64;3],o:rules::Offset)->Option<[f64;3]>{
 let x=target[0].floor()as i32+o.x;let z=target[2].floor()as i32+o.z;let top=target[1].floor()as i32;
 // The upstream loop accidentally has no useful lower bound. Stop after a
 // generous 32-block descent rather than touching unloaded or void terrain.
 for y in (top-32..=top).rev(){let p=[x,y,z];if !l.is_loaded(h,p){break;}if l.block_face_sturdy(h,[x,y-1,z],BlockFace::Up,SupportType::Full)!=Some(true){continue;}
  let q=[x as f64,y as f64,z as f64];let state=l.block_state(h,p)?;if h.block_states().replaceable(state)==Some(true){return Some(q);}return None;
 }None
}
impl Constructs{
 pub fn protect(&self,h:&dyn ServerHost,ev:&mut ExplosionDetonateEvent){let origin=ev.center.map(f64::floor);let pillars:Vec<_>=ev.entities.iter().filter_map(|e|{let k=e.kind(h)?.id(h);if !matches!(k.as_str(),WALL|BOMB){return None;}Some((e.position(h)?.map(f64::floor),f64::from(e.dimensions(h).map_or(1.,|d|d[0]))))}).collect();if pillars.is_empty(){return;}let dist=|a:[f64;3],b:[f64;3]|(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2]);ev.entities.retain(|e|{if e.kind(h).map(|k|k.id(h)).is_some_and(|k|matches!(k.as_str(),WALL|BOMB)){return true;}let Some(p)=e.position(h).map(|p|p.map(f64::floor))else{return true;};!pillars.iter().any(|&(q,w)|dist(q,p)+dist(q,origin)<=dist(origin,p)+w)});}
 pub fn join(&self,id:u32,k:&str){if k==WALL||k==BOMB{self.active.lock().unwrap().insert(id,k==BOMB);}}
 pub fn leave(&self,id:u32,k:&str,r:LeaveReason){if k==WALL||k==BOMB{self.active.lock().unwrap().remove(&id);if let Some((v,_))=self.visuals.lock().unwrap().remove(&id){if r.should_destroy(){self.retire.lock().unwrap().push(v);}}}}
 pub fn clear(&self){self.active.lock().unwrap().clear();self.visuals.lock().unwrap().clear();self.retire.lock().unwrap().clear();}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!="minecraft:item_display"{return;}let id=self.visuals.lock().unwrap().iter().find_map(|(&i,(v,_))|(v.id()==e.entity).then_some(i));if let(Some(id),Some(p))=(id,h.player(e.player)){if let(Some(b),Ok(s))=(self.active.lock().unwrap().get(&id).copied(),SAVE.get(h.attachments(),Holder::Entity(id))){visual_bridge::send_kind(h,p,e.entity,visual(b),age(&s));}}}
 pub fn spawn(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,target:[f64;3],o:rules::Offset,bomb:bool,life:u16)->Option<EntityRef>{
  let p=ground(h,l,target,o)?;
  // Reject an already occupied pillar cell before allocating a new entity.
  if l.entities_in(h,[p[0]-0.49,p[1],p[2]-0.49],[p[0]+0.49,p[1]+2.5,p[2]+0.49]).unwrap_or_default().iter().any(|&e|e.kind(h).map(|k|k.id(h)).is_some_and(|k|k==WALL||k==BOMB)){return None;}
  let e=l.spawn_entity(h,if bomb{BOMB}else{WALL},p,&EntitySpawn::new(SpawnBody::General))?;
  let _=e.set_invulnerable(h,true);let _=e.set_no_gravity(h,true);
  let owner_uuid=owner.known_uuid(h);if SAVE.set(h.attachments(),Holder::Entity(e.id()),Saved{life,initial:life,owner:owner_uuid,visual:None,damaged:Vec::new()}).is_err(){let _=e.discard(h);return None;}
  if bomb{let _=e.play_sound(h,"dungeons_mobs:entity.geomancer.bomb_spawn",2.,1.);}burst(h,l,p);
  Some(e)
 }
 fn finish(&self,h:&mut dyn ServerHost,e:EntityRef){if let Some((v,_))=self.visuals.lock().unwrap().remove(&e.id()){let _=v.discard(h);}let _=e.discard(h);}
 pub fn tick(&self,h:&mut dyn ServerHost){
  for v in std::mem::take(&mut*self.retire.lock().unwrap()){let _=v.discard(h);}
  let active:Vec<_>=self.active.lock().unwrap().iter().map(|(&i,&b)|(i,b)).collect();
  for(id,bomb)in active{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(p))=(e.level(h),e.position(h))else{continue;};if l.entity_ticking(h,p.map(|x|x.floor()as i32))==Some(false){continue;}
   let holder=Holder::Entity(id);let Ok(mut s)=SAVE.get(h.attachments(),holder)else{continue;};if s.life==0{self.finish(h,e);continue;}
   let elapsed=s.initial.saturating_sub(s.life);
   // Original AreaDamage grows in diameter by .25 for five ticks then
   // remains 1.25 wide for another five. Each actor is hurt once.
   if elapsed<10{let width=f64::from(elapsed.min(5))*0.25;let r=width*0.5;if r>0.{for t in l.entities_in(h,[p[0]-r,p[1],p[2]-r],[p[0]+r,p[1]+0.25,p[2]+r]).unwrap_or_default(){if t==e||h.living(t).is_none()||t.is_alive(h)!=Some(true){continue;}let Some(u)=t.known_uuid(h)else{continue;};if s.damaged.contains(&u)||s.damaged.len()>=256{continue;}s.damaged.push(u);let _=t.hurt(h,"minecraft:mob_attack",2.5,Some(e),None);if let Some(q)=t.position(h){let dx=q[0]-p[0];let dz=q[2]-p[2];if dx.hypot(q[1]-p[1]).hypot(dz)>=0.5{let d=(dx*dx+dz*dz).max(0.001);let _=t.push(h,[dx/d*0.75,0.25,dz/d*0.75]);}}}}}
   s.life-=1;if s.life==0{if bomb{let _=l.explode(h,Some(e),[p[0],p[1]+2.5*0.0625,p[2]],rules::BOMB_POWER,false,ExplosionInteraction::None,ExplosionSettings::default());}self.finish(h,e);continue;}
   if !bomb{if s.life==100{let _=e.play_sound(h,"dungeons_mobs:entity.geomancer.wall_spawn",1.,1.);}else if s.life==rules::WALL_RETRACT{let _=e.play_sound(h,"dungeons_mobs:entity.geomancer.wall_despawn",1.,1.);}}
   let cached=self.visuals.lock().unwrap().get(&id).copied().filter(|(v,_)|matches!(h.entity_residency(*v),EntityResidency::InPlace));
   let old=cached.map(|(v,_)|v).or_else(||s.visual.and_then(|u|l.entity_by_uuid(h,EntityUuid(u))));
   if let Some(v)=old.or_else(||e.known_uuid(h).and_then(|u|visual_bridge::spawn_kind(h,l,p,visual(bomb),u))){if cached.is_none_or(|(_,q)|q!=p){let _=v.teleport_to(h,p,None);}s.visual=v.known_uuid(h);self.visuals.lock().unwrap().insert(id,(v,p));if cached.is_none()||s.life%10==0{visual_bridge::broadcast_kind(h,v,visual(bomb),age(&s));}}
   let _=SAVE.set(h.attachments(),holder,s);
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn saved(){let s=Saved{life:37,initial:109,owner:Some(8),visual:Some(9),damaged:vec![17,18]};assert_eq!(s,decode(&encode(&s).unwrap()).unwrap());assert_eq!(age(&s),63);}}

