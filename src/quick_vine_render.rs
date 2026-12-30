//! Retain exactly two meshes per species geometry (land/water share rigs).
//! Each animated anchor groups its original static thorns/petals. No per-frame
//! mesh serialization or per-thorn entities; only visible group poses change.
use mod_api::*;
use crate::{geo,geo_bake,animation,quick_vine::Flavor};
use std::{collections::HashMap,sync::OnceLock};
struct Group{index:u32,anchor:usize,segment:u8}
struct Cache{rig:geo::Rig,clips:HashMap<String,animation::Clip>,handle:KeptModel,groups:Vec<Group>,orders:[Vec<usize>;26]}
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
 let handle=crate::geo_bake::keep_indexed(h,&Identifier::parse(&format!("dungeons_mobs:{name}_retained_groups")).ok()?,&tree).ok()?;let orders=std::array::from_fn(|i|required_order(&rig,&groups,(i+1)as u8));Some(Cache{rig,clips,handle,groups,orders})
}
pub fn prepare(h:&mut dyn ClientHost){if QUICK.get().is_some()&&POISON.get().is_some(){return;}if h.local_player().is_some(){if QUICK.get().is_none(){let _=QUICK.set(load(h,false));}if POISON.get().is_none(){let _=POISON.set(load(h,true));}}}
fn required_order(rig:&geo::Rig,groups:&[Group],length:u8)->Vec<usize>{
 let mut needed=[false;255];
 for g in groups.iter().filter(|g|g.segment==0||g.segment>=26-length){let mut cursor=Some(g.anchor);while let Some(i)=cursor{if needed[i]{break;}needed[i]=true;cursor=rig.parents[i];}}
 rig.order.iter().copied().filter(|&i|needed[i]).collect()
}
pub struct Renderer{pub fallback:u8,pub flavor:Flavor}
impl EntityRenderer for Renderer{
 fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
  let Some(l)=e.living.as_ref()else{return Ok(());};let f=self.flavor;let poison=f.poison();
  let Some(Some(c))=(if poison{POISON.get()}else{QUICK.get()})else{return Ok(());};
  let(mode,age,attack)=crate::caster_visual::vine_phase(e.id,e.partial).unwrap_or((128|(self.fallback.max(1)<<2)|if self.fallback>0{2}else{0},0.,0));
  let length=((mode&127)>>2).clamp(1,26);let stage=mode&3;
  if e.age<=(if poison{5.}else{2.})&&stage==0{return Ok(());}

  let (suffix,t)=if l.death_time>0.{("retract",l.death_time/20.)}else{match stage{1=>("burst",age/20.),2=>match attack{2 if poison=>("shoot",age/20.),1 if poison=>("idle_open",e.age/20.),_=>("idle",e.age/20.)},3=>("retract",age/20.),_=>("idle_underground",e.age/20.)}};
  let name=match(poison,suffix){
   (true,"burst")=>"poison_quill_vine_burst",(true,"retract")=>"poison_quill_vine_retract",(true,"shoot")=>"poison_quill_vine_shoot",(true,"idle_open")=>"poison_quill_vine_idle_open",(true,"idle")=>"poison_quill_vine_idle",(true,_)=>"poison_quill_vine_idle_underground",
   (false,"burst")=>"quick_growing_vine_burst",(false,"retract")=>"quick_growing_vine_retract",(false,"idle")=>"quick_growing_vine_idle",(false,_)=>"quick_growing_vine_idle_underground"
  };
  let q=animation::Query{life_time:e.age/20.,vine_length:f32::from(length),..Default::default()};
  let(mut poses,mut over)=([PartPose::ZERO;255],[PartOverride::new(0,PartPose::ZERO,false);255]);let n=c.rig.geometry.bones.len();
  let head=poison.then_some(("head",[e.pitch.to_radians(),0.]));let rotator=poison.then_some(("headRotator",[0.,(l.y_rot+l.body_rot-e.yaw).to_radians()]));
  let group=match f{Flavor::Quick=>"quick_vine",Flavor::Poison=>"poison_vine",Flavor::Kelp=>"quick_kelp",Flavor::Anemone=>"poison_anemone"};
  if !crate::guard_transition::evaluate_subset(e.id,group,e.age,name,t,q,&c.rig,&c.clips,if poison{5.}else{2.},head,rotator,&mut poses[..n],&c.orders[usize::from(length-1)]){return Err("Vine pose invalid".into());}
  for(i,g)in c.groups.iter().enumerate(){let visible=g.segment==0||g.segment>=26-length;over[i]=PartOverride::new(g.index,if visible{poses[g.anchor]}else{PartPose::ZERO},visible);}
  let shake=if l.is_in_water!=f.kelp(){(f64::from(e.age)*3.25).cos()as f32*std::f32::consts::PI*0.4}else{0.};
  d.rotate_about([0.,1.,0.],180.-e.yaw-shake,[0.;3]);d.scale([l.scale;3]);
  let (base,glow)=match f{
   Flavor::Quick=>("dungeons_mobs:entity/jungle/quick_growing_vine","dungeons_mobs:entity/jungle/quick_growing_vine_glow"),
   Flavor::Poison=>("dungeons_mobs:entity/jungle/poison_quill_vine","dungeons_mobs:entity/jungle/poison_quill_vine_glow"),
   Flavor::Kelp=>("dungeons_mobs:entity/ocean/quick_growing_kelp","dungeons_mobs:entity/ocean/quick_growing_kelp_glow"),
   Flavor::Anemone=>("dungeons_mobs:entity/ocean/poison_anemone","dungeons_mobs:entity/ocean/quick_growing_kelp_glow"),
  };
  if !d.kept_model_with_hurt_overlay(c.handle,&over[..c.groups.len()],base,0xffffff,l.has_red_overlay){return Err("Vine draw failed".into());}d.unlit(true);let ok=d.kept_model(c.handle,&over[..c.groups.len()],glow,0xffffff);d.unlit(false);if !ok{return Err("Vine glow draw failed".into());}Ok(())
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn groups(){for name in ["quick_growing_vine","poison_quill_vine"]{let g=crate::reference_path(&format!("geo/{name}.geo.json"));let a=crate::reference_path(&format!("animations/{name}.animation.json"));if !g.is_file(){continue;}let rig=geo::read(&std::fs::read(g).unwrap()).unwrap();let clips=animation::read(&std::fs::read(a).unwrap()).unwrap();let refs:Vec<_>=clips.values().collect();let groups=geo_bake::static_groups(&rig,&refs).unwrap();assert_eq!(groups.iter().map(|x|x.mesh.polygons.len()).sum::<usize>(),geo_bake::bake(&rig).face_count);assert!(groups.len()<=40);for c in clips.values(){for i in 0..20{let q=animation::Query{vine_length:4.,..Default::default()};for g in &groups{assert!(geo_bake::one_rigid_pose_extra(&rig,c,i as f32/20.,q,*g.chain.last().unwrap(),Some(("head",[0.4,0.])),Some(("headRotator",[0.,0.7]))).is_some());}}}}}}

#[cfg(test)]mod subset_tests{
 use super::*;
 #[test]fn source_anchor_subset_matches_exact_chain_bake(){
  for name in ["quick_growing_vine","poison_quill_vine"]{
   let rig=geo::read(&std::fs::read(crate::reference_path(&format!("geo/{name}.geo.json"))).unwrap()).unwrap();
   let clips=animation::read(&std::fs::read(crate::reference_path(&format!("animations/{name}.animation.json"))).unwrap()).unwrap();
   let refs:Vec<_>=clips.values().collect();let raw=geo_bake::static_groups(&rig,&refs).unwrap();
   let groups:Vec<_>=raw.iter().map(|g|Group{index:0,anchor:*g.chain.last().unwrap(),segment:g.chain.iter().rev().find_map(|&i|rig.geometry.bones[i].name.strip_prefix("segment").and_then(|n|n.parse::<u8>().ok())).unwrap_or(0)}).collect();
   for length in [1,4,12,26]{
    let q=animation::Query{vine_length:f32::from(length),..Default::default()};let order=required_order(&rig,&groups,length);assert!(order.len()<rig.geometry.bones.len());
    let head=Some(("head",[0.4,0.]));let rotator=Some(("headRotator",[0.,0.7]));
    for clip in clips.values(){for time in [0.,0.25,0.5,1.]{
     let mut poses=[PartPose::ZERO;255];assert!(geo_bake::rigid_sampled_subset(&rig,head,rotator,&mut poses[..rig.geometry.bones.len()],&order,|_,n|clip.bone(n,time,q)));
     for g in groups.iter().filter(|g|g.segment==0||g.segment>=26-length){
      let a=geo_bake::one_rigid_pose_extra(&rig,clip,time,q,g.anchor,head,rotator).unwrap();let b=poses[g.anchor];
      for (x,y) in [(a.x,b.x),(a.y,b.y),(a.z,b.z),(a.x_rot,b.x_rot),(a.y_rot,b.y_rot),(a.z_rot,b.z_rot)]{assert!((x-y).abs()<1e-4,"{name}/{length}/{time} anchor {}: {x} vs {y}",g.anchor);}
     }
    }}
   }
  }
 }
}
