//! Shared source-duration GeckoLib transition controller. Blend local bone
//! transforms before composing attachments; no additional host calls.
use crate::{animation::{Clip,Pose,Query},geo::Rig,geo_bake};
use mod_api::PartPose;
use std::{collections::HashMap,sync::{Mutex,OnceLock}};
const CAP:usize=512;
#[derive(Clone,Copy)]
struct Sample{name:&'static str,time:f32,query:Query,age:f32}
struct Blend{start:f32,ticks:f32,from:Box<[Pose]>,captured:[u64;4]}
struct Controller{last:Sample,active:Option<Blend>,touch:u64}
fn lerp(a:[f32;3],b:[f32;3],t:f32)->[f32;3]{if t<=0.{return a;}if t>=1.{return b;}std::array::from_fn(|i|a[i]+(b[i]-a[i])*t)}
fn mix(a:Pose,b:Pose,t:f32)->Pose{Pose{rotation:lerp(a.rotation,b.rotation,t),position:lerp(a.position,b.position,t),scale:lerp(a.scale,b.scale,t)}}
fn alpha(start:f32,age:f32,ticks:f32)->f32{if ticks<=0.{return 1.;}((age-start)/ticks).clamp(0.,1.)}
impl Controller{
 fn pose(&self,clip:&Clip,i:usize,name:&str)->Pose{
  let target=clip.bone(name,self.last.time,self.last.query);
  self.active.as_ref().filter(|b|i<256&&(b.captured[i/64]&(1u64<<(i%64)))!=0).and_then(|b|b.from.get(i).map(|p|mix(*p,target,alpha(b.start,self.last.age,b.ticks)))).unwrap_or(target)
 }
 fn advance(&mut self,next:Sample,rig:&Rig,clips:&HashMap<String,Clip>,ticks:f32,selection:Option<&[usize]>){
  if !next.age.is_finite()||!self.last.age.is_finite()||next.age<self.last.age||next.age-self.last.age>20.{self.last=next;self.active=None;return;}
  if next.name!=self.last.name{
   self.active=if ticks>0.{clips.get(self.last.name).map(|old|{
    let mut captured=[0u64;4];
    let from=if let Some(order)=selection{
      let mut poses=vec![Pose::default();rig.geometry.bones.len()];
      for &i in order{poses[i]=self.pose(old,i,&rig.geometry.bones[i].name);captured[i/64]|=1u64<<(i%64);}
      poses.into_boxed_slice()
    }else{captured=[u64::MAX;4];rig.geometry.bones.iter().enumerate().map(|(i,b)|self.pose(old,i,&b.name)).collect::<Vec<_>>().into_boxed_slice()};
    Blend{start:next.age,ticks,from,captured}
   })}else{None};
  }
  if self.active.as_ref().is_some_and(|b|alpha(b.start,next.age,b.ticks)>=1.){self.active=None;}
  self.last=next;
 }
}
#[derive(Default)]
struct Controllers{map:HashMap<(u32,&'static str),Controller>,serial:u64}
static CONTROLLERS:OnceLock<Mutex<Controllers>>=OnceLock::new();
fn with_controller<R>(id:u32,group:&'static str,age:f32,name:&'static str,time:f32,query:Query,rig:&Rig,clips:&HashMap<String,Clip>,ticks:f32,selection:Option<&[usize]>,f:impl FnOnce(&Controller,&Clip)->Option<R>)->Option<R>{
 let clip=clips.get(name)?;if !age.is_finite(){return None;}
 let sample=Sample{name,time,query,age};let key=(id,group);
 let mut cache=CONTROLLERS.get_or_init(||Mutex::new(Controllers::default())).lock().ok()?;
 if cache.map.len()>=CAP&&!cache.map.contains_key(&key){if let Some(old)=cache.map.iter().min_by_key(|(_,c)|c.touch).map(|(k,_)|*k){cache.map.remove(&old);}}
 cache.serial=cache.serial.wrapping_add(1);let touch=cache.serial;
 let c=cache.map.entry(key).or_insert_with(||Controller{last:sample,active:None,touch});c.advance(sample,rig,clips,ticks,selection);c.touch=touch;f(c,clip)
}
pub fn evaluate(id:u32,group:&'static str,age:f32,name:&'static str,time:f32,query:Query,rig:&Rig,clips:&HashMap<String,Clip>,head:Option<(&str,[f32;2])>,out:&mut[PartPose],hands:[usize;2])->Option<[[f32;3];2]>{
 if hands.iter().any(|&i|i>=rig.geometry.bones.len()){return None;}
 with_controller(id,group,age,name,time,query,rig,clips,2.,None,|c,clip|{
  let mut rotations=[[0.;3];2];let ok=geo_bake::rigid_sampled_poses(rig,head,out,|i,bone|{let p=c.pose(clip,i,bone);for j in 0..2{if i==hands[j]{rotations[j]=geo_bake::item_bone_sample_rotation(rig,i,p.rotation);}}p});ok.then_some(rotations)
 })
}
pub fn evaluate_local(id:u32,group:&'static str,age:f32,name:&'static str,time:f32,query:Query,rig:&Rig,clips:&HashMap<String,Clip>,ticks:f32,out:&mut[PartPose],joints:[usize;2])->Option<[Pose;2]>{
 if joints.iter().any(|&i|i>=rig.geometry.bones.len()){return None;}
 with_controller(id,group,age,name,time,query,rig,clips,ticks,None,|c,clip|{
  let mut selected=[Pose::default();2];let ok=geo_bake::local_sampled_poses(rig,out,|i,bone|{let p=c.pose(clip,i,bone);for j in 0..2{if i==joints[j]{selected[j]=p;}}p});ok.then_some(selected)
 })
}
pub fn evaluate_uniform(id:u32,group:&'static str,age:f32,name:&'static str,time:f32,query:Query,rig:&Rig,clips:&HashMap<String,Clip>,head:Option<(&str,[f32;2])>,out:&mut[PartPose],hidden:&mut[bool],hands:[usize;2])->Option<((usize,f32),[[f32;3];2])>{
 if hands.iter().any(|&i|i>=rig.geometry.bones.len()){return None;}
 with_controller(id,group,age,name,time,query,rig,clips,2.,None,|c,clip|{
  let mut rotations=[[0.;3];2];let root=geo_bake::uniform_root_visibility_sampled_poses(rig,head,out,hidden,|i,bone|{let p=c.pose(clip,i,bone);for j in 0..2{if i==hands[j]{rotations[j]=geo_bake::item_bone_sample_rotation(rig,i,p.rotation);}}p})?;Some((root,rotations))
 })
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn source_duration_endpoints_and_midpoint(){let a=Pose{rotation:[20.,-10.,0.],position:[0.,2.,4.],scale:[1.;3]};let b=Pose{rotation:[0.,30.,40.],position:[2.,4.,6.],scale:[0.;3]};for ticks in [2.,5.,10.]{assert_eq!(mix(a,b,alpha(80.,80.,ticks)).rotation,a.rotation);assert_eq!(mix(a,b,alpha(80.,80.+ticks/2.,ticks)).rotation,[10.,10.,20.]);assert_eq!(mix(a,b,alpha(80.,80.+ticks/2.,ticks)).scale,[0.5;3]);assert_eq!(mix(a,b,alpha(80.,80.+ticks,ticks)).rotation,b.rotation);}}
 #[test]fn transition_alpha_is_bounded(){assert_eq!(alpha(12.,9.,2.),0.);assert_eq!(alpha(12.,14.,2.),1.);assert_eq!(alpha(12.,50.,2.),1.);}
 #[test]fn source_guard_switch_captures_displayed_pose(){
  let rig=crate::geo::read(&std::fs::read(crate::reference_path("geo/geo_illager.geo.json")).unwrap()).unwrap();
  let clips=crate::animation::read(&std::fs::read(crate::reference_path("animations/royal_guard.animation.json")).unwrap()).unwrap();
  let q=Query{ground_speed:0.15,travel_phase:Some(10.),..Default::default()};
  let a=Sample{name:"royal_guard_new_walk",time:1.,query:q,age:45.};let b=Sample{name:"royal_guard_attack",time:0.1,query:q,age:46.};
  let mut c=Controller{last:a,active:None,touch:0};c.advance(b,&rig,&clips,2.,None);
  for(i,bone)in rig.geometry.bones.iter().enumerate(){assert_eq!(c.pose(&clips[b.name],i,&bone.name).rotation,clips[a.name].bone(&bone.name,a.time,q).rotation);}
  c.advance(Sample{age:48.,..b},&rig,&clips,2.,None);assert!(c.active.is_none());
 }
}
pub fn evaluate_subset(id:u32,group:&'static str,age:f32,name:&'static str,time:f32,query:Query,rig:&Rig,clips:&HashMap<String,Clip>,ticks:f32,head:Option<(&str,[f32;2])>,rotator:Option<(&str,[f32;2])>,out:&mut[PartPose],order:&[usize])->bool{
 with_controller(id,group,age,name,time,query,rig,clips,ticks,Some(order),|c,clip|{
  geo_bake::rigid_sampled_subset(rig,head,rotator,out,order,|i,bone|c.pose(clip,i,bone)).then_some(())
 }).is_some()
}#[cfg(test)]mod masked_tests{
 use super::*;
 #[test]fn vine_transition_only_samples_selected_anchors_and_preserves_old_pose(){
  let rig=crate::geo::read(&std::fs::read(crate::reference_path("geo/quick_growing_vine.geo.json")).unwrap()).unwrap();
  let clips=crate::animation::read(&std::fs::read(crate::reference_path("animations/quick_growing_vine.animation.json")).unwrap()).unwrap();
  let q=Query{vine_length:4.,..Default::default()};let a=Sample{name:"quick_growing_vine_idle_underground",time:0.5,query:q,age:45.};let b=Sample{name:"quick_growing_vine_burst",time:0.1,query:q,age:46.};let selected=[0usize,1,rig.geometry.bones.len()-1];
  let mut c=Controller{last:a,active:None,touch:0};c.advance(b,&rig,&clips,2.,Some(&selected));
  let active=c.active.as_ref().unwrap();assert_eq!(active.captured.iter().map(|m|m.count_ones()).sum::<u32>(),3);
  for i in selected{let n=&rig.geometry.bones[i].name;let old=clips[a.name].bone(n,a.time,q);let new=c.pose(&clips[b.name],i,n);assert_eq!(new.rotation,old.rotation);assert_eq!(new.position,old.position);}
  c.advance(Sample{age:48.,..b},&rig,&clips,2.,Some(&selected));assert!(c.active.is_none());
 }
}
