use mod_api::*;use crate::{animation,geo,geo_bake,visual_bridge::Visual};use std::{collections::HashMap,sync::OnceLock};
struct Model{rig:geo::Rig,clips:HashMap<String,animation::Clip>,handle:KeptModel,indices:Vec<u32>}
static MODEL:OnceLock<Option<Model>>=OnceLock::new();
fn load(h:&mut dyn ClientHost)->Option<Model>{let rig=geo::read(&h.resource(PackType::ClientResources,&Identifier::parse("dungeons_mobs:geo/trap.geo.json").ok()?)?).ok()?;let clips=animation::read(&h.resource(PackType::ClientResources,&Identifier::parse("dungeons_mobs:animations/trap.animation.json").ok()?)?).ok()?;let(tree,indices)=geo_bake::bake_hierarchy(&rig)?;let handle=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:retained_trap").ok()?,&tree).ok()?;Some(Model{rig,clips,handle,indices})}
pub fn prepare(h:&mut dyn ClientHost){if MODEL.get().is_none()&&h.local_player().is_some(){let _=MODEL.set(load(h));}}
pub fn draw(kind:Visual,age:f32,yaw:f32,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let Some(Some(c))=MODEL.get()else{return Err("Trap model absent".into());};
 let kelp=matches!(kind,Visual::KelpTrap|Visual::KelpTrapPull);
 let sprite=match kind{Visual::WebTrap=>"dungeons_mobs:entity/web_trap",Visual::VineTrap=>"dungeons_mobs:entity/vine_trap",_=>"dungeons_mobs:entity/kelp_trap"};
 let (clip,time)=if age>=300.&&kelp{("kelp_trap_ensnare",(age-300.).min(5.)/20.)}else if age>=200.{("vine_trap_decay",(age-200.).min(25.)/20.)}else if age<(if kelp{10.}else if matches!(kind,Visual::VineTrap){8.}else{7.}){(if kelp{"kelp_trap_spawn"}else if matches!(kind,Visual::VineTrap){"vine_trap_spawn"}else{"web_trap_spawn"},age/20.)}else{(if matches!(kind,Visual::KelpTrapPull){"kelp_trap_idle_pulling"}else{"vine_trap_idle"},age/20.)};
 let clip=c.clips.get(clip).ok_or("Trap animation unavailable")?;let mut p=[PartPose::ZERO;5];let mut over=[PartOverride::new(0,PartPose::ZERO,true);5];if !geo_bake::local_poses(&c.rig,clip,time,animation::Query{life_time:age/20.,..Default::default()},&mut p){return Err("Trap pose invalid".into());}for i in 0..5{over[i]=PartOverride::new(c.indices[i],p[i],true);}d.rotate_about([0.,1.,0.],180.-yaw,[0.;3]);d.translate([0.,0.01,0.]);if d.kept_model(c.handle,&over,sprite,0xffffff){Ok(())}else{Err("Trap draw failed".into())}
}

