//! Temporary visual bridge for Nightly a397cae: general entities reach server trackers
//! but are absent from the client entity list. A non-colliding display carries only
//! the original model; damage, lifetime, and persistence remain on the general entity.
use mod_api::*;
use std::{collections::HashMap,sync::{Arc,Mutex,OnceLock}};
const CHANNEL:&str="dungeons_mobs:hazard_visual";
const DISPLAY:&str="minecraft:item_display";
#[derive(Clone,Copy)]struct Phase{kind:Visual,age:i16,ttl:u8}
#[derive(Clone,Copy)]pub enum Visual{Fire=0,Mine=1,Orb=2,SummonSpot=3,IceCloud=4,GeomancerWall=5,GeomancerBomb=6,TornadoLift=7,TornadoBlast=8,WindBlast=9,MageSpot=10,MageMissile=11,IllusionerSpot=12,DrownedOrb=13,TridentStorm=14,PoisonQuill=15,WaterPoisonQuill=16,WebTrap=17,VineTrap=18,KelpTrap=19,KelpTrapPull=20,BlastBullet=21,SnareGlob=22,WildfireSpot=23,Cobweb=24,IceForm=25,IceHover=26,IceWarn=27,IceFall=28,IceLand=29}
impl Visual{fn parse(n:u8)->Option<Self>{match n{0=>Some(Self::Fire),1=>Some(Self::Mine),2=>Some(Self::Orb),3=>Some(Self::SummonSpot),4=>Some(Self::IceCloud),5=>Some(Self::GeomancerWall),6=>Some(Self::GeomancerBomb),7=>Some(Self::TornadoLift),8=>Some(Self::TornadoBlast),9=>Some(Self::WindBlast),10=>Some(Self::MageSpot),11=>Some(Self::MageMissile),12=>Some(Self::IllusionerSpot),13=>Some(Self::DrownedOrb),14=>Some(Self::TridentStorm),15=>Some(Self::PoisonQuill),16=>Some(Self::WaterPoisonQuill),17=>Some(Self::WebTrap),18=>Some(Self::VineTrap),19=>Some(Self::KelpTrap),20=>Some(Self::KelpTrapPull),21=>Some(Self::BlastBullet),22=>Some(Self::SnareGlob),23=>Some(Self::WildfireSpot),24=>Some(Self::Cobweb),25=>Some(Self::IceForm),26=>Some(Self::IceHover),27=>Some(Self::IceWarn),28=>Some(Self::IceFall),29=>Some(Self::IceLand),_=>None}}fn hazard(mine:bool)->Self{if mine{Self::Mine}else{Self::Fire}}
 fn ice_clip(self)->Option<&'static str>{match self{Self::IceForm=>Some("ice_chunk_form"),Self::IceHover|Self::IceFall=>Some("ice_chunk_idle"),Self::IceWarn=>Some("ice_chunk_fall"),Self::IceLand=>Some("ice_chunk_land"),_=>None}}
 fn ice_particles(self,age:i16)->Option<i16>{match self{Self::IceForm=>Some(age.clamp(0,39)),Self::IceHover|Self::IceWarn|Self::IceFall=>Some(40+age.max(0)),Self::IceCloud if age<200=>Some(age),_=>None}}
}
static CLIENT:OnceLock<Mutex<HashMap<u32,Phase>>>=OnceLock::new();
fn phases()->&'static Mutex<HashMap<u32,Phase>>{CLIENT.get_or_init(||Mutex::new(HashMap::new()))}
struct Handler;
impl IPayloadHandler for Handler{
 fn handle(&self,p:PayloadBytes,_:&mut dyn IPayloadContext)->Result<(),PayloadHandleError>{
  if p.0.len()!=7{return Err(PayloadHandleError::Failed("Invalid hazard visual packet".into()));}
  let id=u32::from_be_bytes(p.0[0..4].try_into().unwrap());let kind=Visual::parse(p.0[4]).ok_or_else(||PayloadHandleError::Failed("Invalid visual kind".into()))?;
  let age=i16::from_be_bytes(p.0[5..7].try_into().unwrap());
  if !(-600..=500).contains(&age){return Err(PayloadHandleError::Failed("Invalid hazard phase".into()));}
  let mut m=phases().lock().unwrap();if m.len()<1024||m.contains_key(&id){m.insert(id,Phase{kind,age,ttl:30});}Ok(())
 }
}
pub fn register(r:&mut dyn Registrar){r.payload_handlers().registrar("1").optional().play_to_client(PayloadId(CHANNEL.into()),Some(Arc::new(Handler)));}
pub fn spawn(h:&mut dyn ServerHost,level:LevelRef,pos:[f64;3],mine:bool,parent:u128)->Option<EntityRef>{spawn_kind(h,level,pos,Visual::hazard(mine),parent)}
pub fn spawn_kind(h:&mut dyn ServerHost,level:LevelRef,pos:[f64;3],kind:Visual,parent:u128)->Option<EntityRef>{
 let mut n=Compound::new();let mut item=Compound::new();item.insert("id".into(),Tag::String("minecraft:air".into()));item.insert("count".into(),Tag::Int(1));n.insert("item".into(),Tag::Compound(item));
 n.insert("width".into(),Tag::Float((match kind{Visual::Mine=>1.5f32,Visual::Fire=>4.,Visual::Orb=>2.,Visual::SummonSpot|Visual::WildfireSpot=>3.,Visual::IceCloud|Visual::IceForm|Visual::IceHover|Visual::IceWarn|Visual::IceFall|Visual::IceLand=>4.,Visual::GeomancerWall|Visual::GeomancerBomb=>3.,Visual::TornadoLift=>6.,Visual::TornadoBlast=>6.,Visual::WindBlast=>3.,Visual::MageSpot|Visual::IllusionerSpot=>3.,Visual::MageMissile|Visual::PoisonQuill|Visual::WaterPoisonQuill|Visual::BlastBullet|Visual::SnareGlob|Visual::Cobweb=>1.,Visual::DrownedOrb=>2.,Visual::TridentStorm=>2.,Visual::WebTrap|Visual::VineTrap|Visual::KelpTrap|Visual::KelpTrapPull=>3.}).to_bits()));n.insert("height".into(),Tag::Float((match kind{Visual::Mine=>1.0f32,Visual::Fire=>2.,Visual::Orb=>2.,Visual::SummonSpot|Visual::WildfireSpot=>1.,Visual::IceCloud|Visual::IceForm|Visual::IceHover|Visual::IceWarn|Visual::IceFall|Visual::IceLand=>4.,Visual::GeomancerWall|Visual::GeomancerBomb=>3.,Visual::TornadoLift=>6.,Visual::TornadoBlast=>6.,Visual::WindBlast=>3.,Visual::MageSpot|Visual::IllusionerSpot=>3.,Visual::MageMissile|Visual::PoisonQuill|Visual::WaterPoisonQuill|Visual::BlastBullet|Visual::SnareGlob|Visual::Cobweb=>1.,Visual::DrownedOrb=>2.,Visual::TridentStorm=>32.,Visual::WebTrap|Visual::VineTrap|Visual::KelpTrap|Visual::KelpTrapPull=>2.}).to_bits()));
 n.insert("Tags".into(),Tag::List(vec![Tag::String(format!("dm_hazard_visual_{parent:032x}").as_str().into())])); let dim=level.dimension().id(h)?;let id=h.summon(&dim,DISPLAY,pos,n)?;
 h.entity(id)
}
pub fn send(h:&mut dyn ServerHost,p:PlayerRef,display:u32,mine:bool,age:i32){send_kind(h,p,display,Visual::hazard(mine),age)}
pub fn send_kind(h:&mut dyn ServerHost,p:PlayerRef,display:u32,kind:Visual,age:i32){let mut b=Vec::with_capacity(7);b.extend(display.to_be_bytes());b.push(kind as u8);b.extend((age.clamp(-600,500)as i16).to_be_bytes());let _=p.send_payload(h,&PayloadId(CHANNEL.into()),PayloadBytes(b));}
pub fn broadcast(h:&mut dyn ServerHost,e:EntityRef,mine:bool,age:i32){broadcast_kind(h,e,Visual::hazard(mine),age)}
pub fn broadcast_kind(h:&mut dyn ServerHost,e:EntityRef,kind:Visual,age:i32){if let Some(ps)=e.trackers(h){for p in ps{send_kind(h,p,e.id(),kind,age);}}}
pub fn tick(h:&mut dyn ClientHost){let mut m=phases().lock().unwrap();if m.is_empty(){return;}if h.local_player().is_none(){m.clear();return;}if h.is_paused(){return;}m.retain(|_,v|{v.age=v.age.saturating_add(1);v.ttl=v.ttl.saturating_sub(1);v.ttl>0});let(mut active,mut ice,mut winds,mut missiles)=(Vec::new(),Vec::new(),Vec::new(),Vec::new());for(&id,v)in m.iter(){if (matches!(v.kind,Visual::Orb)&&v.age<200)||matches!(v.kind,Visual::DrownedOrb){active.push(id);}if let Some(a)=v.kind.ice_particles(v.age){ice.push((id,a));}if matches!(v.kind,Visual::WindBlast)||matches!(v.kind,Visual::TornadoLift)&&(15..30).contains(&v.age){winds.push((id,*v));}if matches!(v.kind,Visual::MageMissile){missiles.push(id);}}drop(m);for id in missiles{if let Some(p)=h.entity(id).and_then(|e|e.position(h)){crate::necro_particles::corrupted(h,[p[0],p[1]+0.2,p[2]]);}}for(id,v)in winds{if let Some(p)=h.entity(id).and_then(|e|e.position(h)){for i in 0..3{let mut seed=u64::from(id).wrapping_mul(1103515245).wrapping_add(v.age as u64*331+i);let mut rand=||{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);(seed>>32)as f64/u32::MAX as f64};let lift=matches!(v.kind,Visual::TornadoLift);let q=[p[0]+(rand()-0.5)*if lift{1.625}else{2.},p[1]+rand()*if lift{6.}else{2.}-if lift{2.}else{0.},p[2]+(rand()-0.5)*if lift{1.625}else{2.}];let vel=if lift{[(rand()-0.5)*0.1,0.5,(rand()-0.5)*0.1]}else{[0.;3]};crate::necro_particles::wind(h,q,vel);}}}for(id,age)in ice{if let Some(p)=h.entity(id).and_then(|e|e.position(h)){for i in 0..if age<40{2}else{1}{let mut seed=u64::from(id).wrapping_mul(1103515245).wrapping_add(age as u64*331+i);let mut rand=||{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);(seed>>32)as f64/u32::MAX as f64};let q=[p[0]+rand()-0.5,p[1]+rand()-0.25,p[2]+rand()-0.5];let v=[(rand()-0.5)*2.,if age<40{rand()}else{-rand()},(rand()-0.5)*2.];crate::necro_particles::snow(h,q,v);}}}for id in active{if let Some(p)=h.entity(id).and_then(|e|e.position(h)){crate::necro_particles::spawn(h,[p[0],p[1]+0.2,p[2]]);}}}
pub fn draw(e:&mut RenderNonLivingPreEvent<'_>)->Flow{
 if e.kind!=DISPLAY{return Flow::Continue;}
 let p=phases().lock().unwrap().get(&e.entity.id).copied();let Some(p)=p else{return Flow::Continue;};
 if let Some(clip)=p.kind.ice_clip(){let _=crate::hazard_render::draw_ice_phase(clip,p.age as f32+e.entity.partial,e.entity.yaw,e.entity.pitch,e.draw);return Flow::Cancel;}
 if matches!(p.kind,Visual::TornadoLift|Visual::TornadoBlast){let _=crate::tornado_render::draw(matches!(p.kind,Visual::TornadoBlast),p.age as f32+e.entity.partial,e.entity.yaw,e.draw);return Flow::Cancel;}if matches!(p.kind,Visual::DrownedOrb){let _=crate::drowned_orb_render::draw(p.age as f32+e.entity.partial,e.entity.yaw,e.entity.pitch,e.draw);return Flow::Cancel;}if matches!(p.kind,Visual::MageMissile){let _=crate::mage_missile_render::draw(e.entity.yaw,e.entity.pitch,e.draw);return Flow::Cancel;}if matches!(p.kind,Visual::PoisonQuill|Visual::WaterPoisonQuill){let _=crate::poison_quill_render::draw(matches!(p.kind,Visual::WaterPoisonQuill),e.entity.yaw,e.entity.pitch,e.draw);return Flow::Cancel;}if matches!(p.kind,Visual::WebTrap|Visual::VineTrap|Visual::KelpTrap|Visual::KelpTrapPull){let _=crate::trap_render::draw(p.kind,p.age as f32+e.entity.partial,e.entity.yaw,e.draw);return Flow::Cancel;}if matches!(p.kind,Visual::SnareGlob){let _=crate::ender_shot_render::draw(e.entity.yaw,e.entity.pitch,e.draw);return Flow::Cancel;}if matches!(p.kind,Visual::WindBlast){return Flow::Cancel;}let k=match p.kind{Visual::Mine=>crate::hazard_render::Kind::Mine,Visual::Fire=>crate::hazard_render::Kind::Fire,Visual::Orb=>crate::hazard_render::Kind::Orb,Visual::BlastBullet=>crate::hazard_render::Kind::BlastBullet,Visual::SummonSpot=>crate::hazard_render::Kind::SummonSpot,Visual::WildfireSpot=>crate::hazard_render::Kind::WildfireSpot,Visual::Cobweb=>crate::hazard_render::Kind::Cobweb,Visual::IceCloud=>crate::hazard_render::Kind::IceCloud,Visual::GeomancerWall=>crate::hazard_render::Kind::GeomancerWall,Visual::GeomancerBomb=>crate::hazard_render::Kind::GeomancerBomb,Visual::MageSpot=>crate::hazard_render::Kind::MageSpot,Visual::IllusionerSpot=>crate::hazard_render::Kind::IllusionerSpot,Visual::TridentStorm=>crate::hazard_render::Kind::TridentStorm,_=>return Flow::Cancel};
 if p.age>=0||matches!(p.kind,Visual::GeomancerBomb){let _=crate::hazard_render::draw_at(k,p.age as f32+e.entity.partial,e.entity.yaw,e.entity.pitch,e.draw);}
 Flow::Cancel
}






#[cfg(test)]mod ice_phase_tests{
 use super::*;
 #[test]fn ice_phases_are_explicit_and_original_clips_exist(){
  let clips=crate::animation::read(&std::fs::read(crate::reference_path("animations/ice_chunk.animation.json")).unwrap()).unwrap();
  let phases=[(Visual::IceForm,"ice_chunk_form"),(Visual::IceHover,"ice_chunk_idle"),(Visual::IceWarn,"ice_chunk_fall"),(Visual::IceFall,"ice_chunk_idle"),(Visual::IceLand,"ice_chunk_land")];
  for (kind,clip) in phases{let decoded=Visual::parse(kind as u8).unwrap();assert_eq!(decoded.ice_clip(),Some(clip));assert!(clips.contains_key(clip));}
  assert_eq!(Visual::IceHover.ice_particles(130),Some(170));assert_eq!(Visual::IceWarn.ice_particles(28),Some(68));assert_eq!(Visual::IceLand.ice_particles(0),None);
 }
}
