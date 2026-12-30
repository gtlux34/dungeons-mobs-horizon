//! Retain exactly two meshes per species geometry (land/water share rigs).
//! Each animated anchor groups its original static thorns/petals. No per-frame
//! mesh serialization or per-thorn entities; only visible group poses change.
use mod_api::*;
use crate::{geo,geo_bake,animation,quick_vine::Flavor};
use std::{collections::HashMap,sync::OnceLock};
struct Group{index:u32,anchor:usize,segment:u8}
struct Cache{rig:geo::Rig,clips:HashMap<String,animation::Clip>,handle:KeptModel,groups:Vec<Group>}
static QUICK:OnceLock<Option<Cache>>=OnceLock::new();
static POISON:OnceLock<Option<Cache>>=OnceLock::new();
fn resource(h:&dyn ClientHost,n:&str)->Option<Vec<u8>>{h.resource(PackType::ClientResources,&Identifier::parse(n).ok()?)}
fn load(h:&mut dyn ClientHost,poison:bool)->Option<Cache>{
 let name=if poison{"poison_quill_vine"}else{"quick_growing_vine"};
 let rig=geo::read(&resource(h,&format!("dungeons_mobs:geo/{name}.geo.json"))?).ok()?;
 let clips=animation::read(&resource(h,&format!("dungeons_mobs:animations/{name}.animation.json"))?).ok()?;
 let refs:Vec<_>=clips.values().collect();let raw=geo_bake::static_groups(&rig,&refs)?;
 let mut meshes=Vec::new();let mut groups=Vec::new();
 for(i,g)in raw.into_iter().enumerate(){let anchor=*g.chain.last()?;let segment=g.chain.iter().rev().find_map(|&k|rig.geometry.bones[k].name.strip_prefix("segment").and_then(|v|v.parse::<u8>().ok())).unwrap_or(0);let name=format!("group{i}");meshes.push((name,g.mesh));groups.push(Group{index:0,anchor,segment});}
 let tree=ModelPart::new(vec![],meshes,PartPose::ZERO);for(i,g)in groups.iter_mut().enumerate(){g.index=tree.part_index(&format!("group{i}"))?;}
 let handle=h.keep_model(&Identifier::parse(&format!("dungeons_mobs:{name}_retained_groups")).ok()?,&tree).ok()?;Some(Cache{rig,clips,handle,groups})
}
pub fn prepare(h:&mut dyn ClientHost){if QUICK.get().is_some()&&POISON.get().is_some(){return;}if h.local_player().is_some(){if QUICK.get().is_none(){let _=QUICK.set(load(h,false));}if POISON.get().is_none(){let _=POISON.set(load(h,true));}}}
pub struct Renderer{pub fallback:u8,pub flavor:Flavor}
impl EntityRenderer for Renderer{
 fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
  let Some(l)=e.living.as_ref()else{return Ok(());};let f=self.flavor;let poison=f.poison();
  let Some(Some(c))=(if poison{POISON.get()}else{QUICK.get()})else{return Ok(());};
  let(mode,age,attack)=crate::caster_visual::vine_phase(e.id,e.partial).unwrap_or((128|(self.fallback.max(1)<<2)|if self.fallback>0{2}else{0},0.,0));
  let length=((mode&127)>>2).clamp(1,26);let stage=mode&3;
  if e.age<=(if poison{5.}else{2.})&&stage==0{return Ok(());}
  let prefix=if poison{"poison_quill_vine_"}else{"quick_growing_vine_"};
  let (suffix,t)=if l.death_time>0.{("retract",l.death_time/20.)}else{match stage{1=>("burst",age/20.),2=>match attack{2 if poison=>("shoot",age/20.),1 if poison=>("idle_open",e.age/20.),_=>("idle",e.age/20.)},3=>("retract",age/20.),_=>("idle_underground",e.age/20.)}};
  let name=format!("{prefix}{suffix}");let clip=c.clips.get(&name).ok_or("Vine clip missing")?;
  let q=animation::Query{life_time:e.age/20.,vine_length:f32::from(length),..Default::default()};
  let mut over=[PartOverride::new(0,PartPose::ZERO,false);255];
  for(i,g)in c.groups.iter().enumerate(){let visible=g.segment==0||g.segment>=26-length;let pose=if visible{if poison{geo_bake::one_rigid_pose_extra(&c.rig,clip,t,q,g.anchor,Some(("head",[e.pitch.to_radians(),0.])),Some(("headRotator",[0.,(l.y_rot+l.body_rot-e.yaw).to_radians()]))) }else{geo_bake::one_rigid_pose(&c.rig,clip,t,q,g.anchor)}.ok_or("Vine pose invalid")?}else{PartPose::ZERO};over[i]=PartOverride::new(g.index,pose,visible);}
  let shake=if l.is_in_water!=f.kelp(){(f64::from(e.age)*3.25).cos()as f32*std::f32::consts::PI*0.4}else{0.};
  d.rotate_about([0.,1.,0.],180.-e.yaw-shake,[0.;3]);d.scale([l.scale;3]);
  let (base,glow)=match f{
   Flavor::Quick=>("dungeons_mobs:entity/jungle/quick_growing_vine","dungeons_mobs:entity/jungle/quick_growing_vine_glow"),
   Flavor::Poison=>("dungeons_mobs:entity/jungle/poison_quill_vine","dungeons_mobs:entity/jungle/poison_quill_vine_glow"),
   Flavor::Kelp=>("dungeons_mobs:entity/ocean/quick_growing_kelp","dungeons_mobs:entity/ocean/quick_growing_kelp_glow"),
   Flavor::Anemone=>("dungeons_mobs:entity/ocean/poison_anemone","dungeons_mobs:entity/ocean/quick_growing_kelp_glow"),
  };
  if !d.kept_model(c.handle,&over[..c.groups.len()],base,0xffffff){return Err("Vine draw failed".into());}d.unlit(true);let ok=d.kept_model(c.handle,&over[..c.groups.len()],glow,0xffffff);d.unlit(false);if !ok{return Err("Vine glow draw failed".into());}Ok(())
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn groups(){for name in ["quick_growing_vine","poison_quill_vine"]{let g=crate::reference_path(&format!("geo/{name}.geo.json"));let a=crate::reference_path(&format!("animations/{name}.animation.json"));if !g.is_file(){continue;}let rig=geo::read(&std::fs::read(g).unwrap()).unwrap();let clips=animation::read(&std::fs::read(a).unwrap()).unwrap();let refs:Vec<_>=clips.values().collect();let groups=geo_bake::static_groups(&rig,&refs).unwrap();assert_eq!(groups.iter().map(|x|x.mesh.polygons.len()).sum::<usize>(),geo_bake::bake(&rig).face_count);assert!(groups.len()<=40);for c in clips.values(){for i in 0..20{let q=animation::Query{vine_length:4.,..Default::default()};for g in &groups{assert!(geo_bake::one_rigid_pose_extra(&rig,c,i as f32/20.,q,*g.chain.last().unwrap(),Some(("head",[0.4,0.])),Some(("headRotator",[0.,0.7]))).is_some());}}}}}}

