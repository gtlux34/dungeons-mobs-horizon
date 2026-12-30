//! Retain four rigid geometry groups of the 122-bone original tornado.
//! Animation still applies each ancestor's nonuniform local transform.
use mod_api::*;use crate::{geo,geo_bake,animation};use std::{collections::HashMap,sync::OnceLock};
struct Group{handle:KeptModel,chain:Vec<usize>}
struct Cache{rig:geo::Rig,clips:HashMap<String,animation::Clip>,groups:Vec<Group>,joints:Vec<usize>}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn resource(h:&dyn ClientHost,n:&str)->Option<Vec<u8>>{h.resource(PackType::ClientResources,&Identifier::parse(n).ok()?)}
fn load(h:&mut dyn ClientHost)->Option<Cache>{
 let rig=geo::read(&resource(h,"dungeons_mobs:geo/windcaller_tornado.geo.json")?).ok()?;
 let clips=animation::read(&resource(h,"dungeons_mobs:animations/windcaller_tornado.animation.json")?).ok()?;
 let refs:Vec<_>=clips.values().collect();let mut groups=Vec::new();let mut joints=Vec::new();
 for(i,g)in geo_bake::static_groups(&rig,&refs)?.into_iter().enumerate(){let handle=crate::geo_bake::keep_indexed(h,&Identifier::parse(&format!("dungeons_mobs:tornado_group_{i}")).ok()?,&g.mesh).ok()?;for &idx in &g.chain{if !joints.contains(&idx){joints.push(idx);}}groups.push(Group{handle,chain:g.chain});}
 log::debug!("Windcaller tornado {} static groups",groups.len());Some(Cache{rig,clips,groups,joints})
}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let _=CACHE.set(load(h));}}
pub fn draw(blast:bool,age:f32,yaw:f32,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 if age<=1.{return Ok(());}let Some(Some(c))=CACHE.get()else{return Err("Tornado retained geometry missing".into());};
 let clip=c.clips.get(if blast{"windcaller_tornado_blast"}else{"windcaller_tornado_lift"}).ok_or("Tornado animation missing")?;
 let mut poses=[PartPose::ZERO;255];let q=animation::Query{life_time:age/20.,..Default::default()};
 for &i in &c.joints{poses[i]=geo_bake::local_pose_at(&c.rig,clip,age/20.,q,i).ok_or("Tornado joint invalid")?;}
 d.rotate_about([0.,1.,0.],180.-yaw,[0.;3]);if !blast{d.scale([1.25;3]);}
 for g in &c.groups{d.push();for &i in &g.chain{geo_bake::apply_local_transform(d,poses[i]);}let ok=d.kept_model(g.handle,&[],"dungeons_mobs:entity/windcaller_tornado",0xffffff);d.pop();if !ok{return Err("Tornado draw failed".into());}}
 Ok(())
}

