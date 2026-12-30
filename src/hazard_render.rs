//! General entity hazards use original local hierarchy, including nonuniform scales.
use mod_api::*;
use crate::{geo,geo_bake,animation};
use std::{sync::OnceLock,collections::HashMap};
struct Chunk{handle:KeptModel,indices:Vec<(usize,u32)>,ancestors:Vec<usize>}
struct Model{handle:Option<KeptModel>,chunks:Vec<Chunk>,rig:geo::Rig,clips:HashMap<String,animation::Clip>,indices:Vec<u32>,sprites:Vec<String>}
static MINE:OnceLock<Option<Model>>=OnceLock::new();
static FIRE:OnceLock<Option<Model>>=OnceLock::new();
static ORB:OnceLock<Option<Model>>=OnceLock::new();static SPOT:OnceLock<Option<Model>>=OnceLock::new();static ICE:OnceLock<Option<Model>>=OnceLock::new();static PILLAR:OnceLock<Option<Model>>=OnceLock::new();static COBWEB:OnceLock<Option<Model>>=OnceLock::new();static WILDFIRE:OnceLock<Option<Model>>=OnceLock::new();static STORM:OnceLock<Option<Model>>=OnceLock::new();
#[derive(Copy,Clone)]pub enum Kind{Mine,Fire,Orb,BlastBullet,SummonSpot,IceCloud,GeomancerWall,GeomancerBomb,MageSpot,IllusionerSpot,WildfireSpot,Cobweb,TridentStorm}
impl Kind{
 fn name(self)->&'static str{match self{Self::Mine=>"redstone_mine",Self::Fire=>"wraith_fire",Self::Orb|Self::BlastBullet=>"necromancer_orb",Self::SummonSpot|Self::MageSpot|Self::IllusionerSpot=>"illusioner_summon_spot",Self::IceCloud=>"ice_chunk",Self::GeomancerWall|Self::GeomancerBomb=>"geomancer_pillar",Self::Cobweb=>"web_projectile",Self::WildfireSpot=>"wildfire_summon_spot",Self::TridentStorm=>"trident_storm"}}
 fn cache(self)->&'static OnceLock<Option<Model>>{match self{Self::Mine=>&MINE,Self::Fire=>&FIRE,Self::Orb|Self::BlastBullet=>&ORB,Self::SummonSpot|Self::MageSpot|Self::IllusionerSpot=>&SPOT,Self::IceCloud=>&ICE,Self::GeomancerWall|Self::GeomancerBomb=>&PILLAR,Self::Cobweb=>&COBWEB,Self::WildfireSpot=>&WILDFIRE,Self::TridentStorm=>&STORM}}
}
fn load(h:&mut dyn ClientHost,k:Kind)->Option<Model>{
 let resource=|name:&str|Identifier::parse(name).ok();
 let model=resource(&format!("dungeons_mobs:geo/{}.geo.json",k.name()))?;
 let anim=resource(&format!("dungeons_mobs:animations/{}.animation.json",k.name()))?;
 log::debug!("DM hazard prepare {} geometry",k.name());let rig=geo::read(&h.resource(PackType::ClientResources,&model)?).ok()?;
 log::debug!("DM hazard prepare {} animation",k.name());let clips=animation::read(&h.resource(PackType::ClientResources,&anim)?).ok()?;
 let mut chunks=Vec::new();
 let (handle,indices)=if matches!(k,Kind::Orb){
  for (i,c) in geo_bake::split_hierarchy(&rig,4)?.into_iter().enumerate(){let handle=crate::geo_bake::keep_indexed(h,&resource(&format!("dungeons_mobs:retained_{}_chunk_{i}",k.name()))?,&c.tree).ok()?;chunks.push(Chunk{handle,indices:c.indices,ancestors:c.ancestors});}
  (None,(0..rig.geometry.bones.len() as u32).collect())
 }else{
  let (tree,indices)=geo_bake::bake_hierarchy(&rig)?;let handle=crate::geo_bake::keep_indexed(h,&resource(&format!("dungeons_mobs:retained_{}",k.name()))?,&tree).ok()?;(Some(handle),indices)
 };
 log::debug!("DM hazard prepared {}",k.name());if indices.len()>32{return None;} let sprites=match k{Kind::Mine=>vec!["dungeons_mobs:entity/redstone/redstone_mine".to_owned()],Kind::Fire=>(0..31).map(|i|format!("dungeons_mobs:entity/wraith_fire/wraith_fire_{i}")).collect(),Kind::Orb|Kind::BlastBullet=>(0..3).map(|i|format!("dungeons_mobs:entity/projectile/orb_projectile_{i}")).collect(),Kind::SummonSpot|Kind::MageSpot|Kind::IllusionerSpot=>vec!["dungeons_mobs:entity/necromancer_summon_spot".to_owned(),"dungeons_mobs:entity/mage_summon_spot".to_owned(),"dungeons_mobs:entity/illusioner_summon_spot".to_owned()],Kind::Cobweb=>vec!["dungeons_mobs:entity/projectile/web_projectile".to_owned()],Kind::WildfireSpot=>vec!["dungeons_mobs:entity/wildfire_summon_spot".to_owned()],Kind::TridentStorm=>vec!["dungeons_mobs:entity/trident_storm".to_owned()],Kind::IceCloud=>vec!["dungeons_mobs:entity/ice_chunk".to_owned()],Kind::GeomancerWall|Kind::GeomancerBomb=>["geomancer_wall","geomancer_bomb","geomancer_bomb_eyes_1","geomancer_bomb_eyes_2"].iter().map(|s|format!("dungeons_mobs:entity/constructs/{s}")).collect()}; Some(Model{handle,chunks,rig,clips,indices,sprites})
}
pub fn prepare(h:&mut dyn ClientHost){let kinds=[Kind::Mine,Kind::Fire,Kind::Orb,Kind::SummonSpot,Kind::IceCloud,Kind::GeomancerWall,Kind::TridentStorm,Kind::WildfireSpot,Kind::Cobweb];if kinds.iter().all(|k|k.cache().get().is_some())||h.local_player().is_none(){return;}for k in kinds{if k.cache().get().is_none(){let v=load(h,k);let _=k.cache().set(v);break;}}}
pub struct Renderer(pub Kind);
impl EntityRenderer for Renderer{
 fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
  draw_at(self.0,e.age,e.yaw,e.pitch,d)
 }
}
pub fn draw_at(kind:Kind,age:f32,yaw:f32,pitch:f32,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{draw_impl(kind,age,yaw,pitch,None,d)}
/// The server phase selects the original clip; elapsed client ticks cannot invent a transition.
pub fn draw_ice_phase(clip:&'static str,age:f32,yaw:f32,pitch:f32,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{draw_impl(Kind::IceCloud,age,yaw,pitch,Some((clip,age.max(0.)/20.)),d)}
fn draw_impl(kind:Kind,age:f32,yaw:f32,pitch:f32,ice_phase:Option<(&'static str,f32)>,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let Some(Some(c))=kind.cache().get()else{return Err("hazard hierarchy missing".into());};
  let (clip,time,sprite)=match kind{
   Kind::Mine=>{let (name,t)=if age<7.5{("animation.redstone_mine.activate",age/20.)}else if age>=244.{("animation.redstone_mine.deactivate",(age-244.)/20.)}else{("animation.redstone_mine.idle",age/20.)};
    (name,t,c.sprites[0].as_str())},
   Kind::Fire=>("wraith_fire_burn",age/20.,c.sprites[age.max(0.)as usize%31].as_str()),
   Kind::Orb|Kind::BlastBullet=>{if age<4.{return Ok(());}let (a,t)=if age>=f32::from(crate::necromancer_mechanics::ORB_VANISH_AT){("necromancer_orb_vanish",(age-200.)/20.)}else if matches!(kind,Kind::Orb)&&age<f32::from(crate::necromancer_mechanics::ORB_FORM){("necromancer_orb_form",age/20.)}else{("necromancer_orb_idle",age/20.)};(a,t,c.sprites[(age as usize/5)%3].as_str())},
   Kind::SummonSpot|Kind::MageSpot|Kind::IllusionerSpot=>("illusioner_summon_spot_summon",age/20.,c.sprites[if matches!(kind,Kind::MageSpot){1}else if matches!(kind,Kind::IllusionerSpot){2}else{0}].as_str()),
   Kind::Cobweb=>("web_projectile_idle",age/20.,c.sprites[0].as_str()),Kind::WildfireSpot=>("wildfire_summon_spot_summon",age/20.,c.sprites[0].as_str()),Kind::TridentStorm=>{if age<=1.{return Ok(());}("trident_storm_strike",age/20.,c.sprites[0].as_str())},
   Kind::IceCloud=>{let (name,t)=if let Some(phase)=ice_phase{phase}else if age>=200.{("ice_chunk_land",(age-200.)/20.)}else if age>=170.{("ice_chunk_idle",age/20.)}else if age>=145.{("ice_chunk_fall",(age-145.)/20.)}else if age>=40.{("ice_chunk_idle",(age-40.)/20.)}else{("ice_chunk_form",age/20.)};(name,t,c.sprites[0].as_str())},
   Kind::GeomancerWall|Kind::GeomancerBomb=>{let bomb=matches!(kind,Kind::GeomancerBomb);let (name,t)=if !bomb&&age>60.{("geomancer_pillar_disappear",(age-60.)/20.)}else if age<25.{("geomancer_pillar_appear",age.max(0.)/20.)}else{("geomancer_pillar_idle",(age-25.)/20.)};(name,t,c.sprites[if bomb{1}else{0}].as_str())}
  };
  let clip=c.clips.get(clip).ok_or("hazard animation missing")?;
  let q=animation::Query{life_time:age/20.,..Default::default()};let n=c.indices.len();let mut p=[PartPose::ZERO;32];let mut ps=[PartOverride::new(0,PartPose::ZERO,true);32];
  if !geo_bake::local_poses(&c.rig,clip,time,q,&mut p[..n]){return Err("invalid hazard pose".into());}
  if matches!(kind,Kind::Orb|Kind::BlastBullet){if let Some(i)=c.rig.geometry.bones.iter().position(|b|b.name=="everything"){p[i].y_rot=0.;}}
  for i in 0..n{ps[i]=PartOverride::new(c.indices[i],p[i],true);}
  d.rotate_about([0.,1.,0.],180.-yaw,[0.;3]);if matches!(kind,Kind::TridentStorm){d.set_light(0xf0f0);}if matches!(kind,Kind::Orb|Kind::BlastBullet){d.rotate_about([1.,0.,0.],-pitch,[0.;3]);d.unlit(true);}if matches!(kind,Kind::SummonSpot|Kind::MageSpot|Kind::IllusionerSpot|Kind::WildfireSpot){if age<2.{return Ok(());}d.set_light(0xf0f0);if matches!(kind,Kind::MageSpot){d.set_shade(false);}}if matches!(kind,Kind::IceCloud){let l=d.light();let block=(l>>8)&0xff;d.set_light((l&0xff)|((if block>160{block}else{80})<<8));}d.translate([0.,0.01,0.]);
  let blast=matches!(kind,Kind::BlastBullet);let tint=if blast{0xff93f7}else{0xffffff};let trail=|mut i:usize|{loop{if c.rig.geometry.bones[i].name=="trail1"{return true;}if let Some(p)=c.rig.parents[i]{i=p;}else{return false;}}};if let Some(handle)=c.handle{if !d.kept_model(handle,&ps[..n],sprite,tint){return Err("hazard retained model draw failed".into());}}else{for chunk in &c.chunks{if blast&&chunk.ancestors.iter().any(|&i|trail(i)){continue;}d.push();for &i in &chunk.ancestors{geo_bake::apply_local_transform(d,p[i]);}for(j,&(i,idx))in chunk.indices.iter().enumerate(){ps[j]=PartOverride::new(idx,p[i],!blast||!trail(i));}let ok=d.kept_model(chunk.handle,&ps[..chunk.indices.len()],sprite,tint);d.pop();if !ok{return Err("hazard chunk draw failed".into());}}}
  if matches!(kind,Kind::GeomancerBomb)&&age>40.&&age<=100.{if let Some(handle)=c.handle{let speed=if age>70.{0.8}else{0.5};let f=((age*speed).cos()*0.6).max(0.2);let a=(f*255.)as u32;d.unlit(true);let _=d.kept_model(handle,&ps[..n],&c.sprites[if age>70.{3}else{2}],a*0x010101);d.unlit(false);}}if matches!(kind,Kind::Orb|Kind::BlastBullet){d.unlit(false);}Ok(())
 }






