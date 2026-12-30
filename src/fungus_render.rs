//! Vanilla piglin body layer plus the source Fungus Sack geometry.
use mod_api::*;use std::{sync::OnceLock,f32::consts::PI};
const BONES:[&str;8]=["head","body","right_arm","left_arm","right_leg","left_leg","left_ear","right_ear"];
struct Baked{body:KeptModel,bones:[Option<(u32,PartPose)>;8],sack:KeptModel,stack:ItemStack}
static CACHE:OnceLock<Option<Baked>>=OnceLock::new();
fn fallback()->ModelPart{let mut m=MeshDefinition::new();let root=m.root();let head=m.add_or_replace_child(root,"head",CubeListBuilder::create().tex_offs(0,0).add_box([-5.,-8.,-4.],[10.,8.,8.]).tex_offs(31,1).add_box([-2.,-4.,-5.],[4.,4.,1.]).tex_offs(2,4).add_box([2.,-2.,-5.],[1.,2.,1.]).tex_offs(2,0).add_box([-3.,-2.,-5.],[1.,2.,1.]),PartPose::ZERO);
 m.add_or_replace_child(head,"left_ear",CubeListBuilder::create().tex_offs(51,6).add_box([-1.,0.,-2.],[1.,5.,4.]),PartPose::offset_and_rotation(4.5,-6.,0.,0.,0.,-PI/6.));m.add_or_replace_child(head,"right_ear",CubeListBuilder::create().tex_offs(39,6).add_box([0.,0.,-2.],[1.,5.,4.]),PartPose::offset_and_rotation(-4.5,-6.,0.,0.,0.,PI/6.));
 for(name,tex,p,o,size)in[("body",[16,16],[0.,0.,0.],[-4.,0.,-2.],[8.,12.,4.]),("right_arm",[40,16],[-5.,2.,0.],[-3.,-2.,-2.],[4.,12.,4.]),("left_arm",[32,48],[5.,2.,0.],[-1.,-2.,-2.],[4.,12.,4.]),("right_leg",[0,16],[-1.9,12.,0.],[-2.,0.,-2.],[4.,12.,4.]),("left_leg",[16,48],[1.9,12.,0.],[-2.,0.,-2.],[4.,12.,4.])]{m.add_or_replace_child(root,name,CubeListBuilder::create().tex_offs(tex[0],tex[1]).add_box(o,size),PartPose::offset(p[0],p[1],p[2]));}LayerDefinition::create(m,64,64).bake_root()}
fn load(h:&mut dyn ClientHost)->Option<Baked>{let base=h.bake_layer("minecraft:piglin#main").unwrap_or_else(fallback);let bones=std::array::from_fn(|i|{let name=BONES[i];let part=if i>=6{base.get_part(if i==6{"head/left_ear"}else{"head/right_ear"})?}else{base.get_child(name)?};let index=if i>=6{base.part_index(if i==6{"head/left_ear"}else{"head/right_ear"}).or_else(||base.part_index(name))?}else{base.part_index(name)?};Some((index,part.store_pose()))});let body=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:fungus_piglin").ok()?,&base).ok()?;let mut m=MeshDefinition::new();let root=m.root();m.add_or_replace_child(root,"backpack",CubeListBuilder::create().tex_offs(0,0).add_box([-4.,-4.1111,-0.0556],[8.,9.,7.]),PartPose::offset(0.,4.3611,0.));let sack=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:fungus_sack").ok()?,&LayerDefinition::create(m,32,16).bake_root()).ok()?;let stack=h.item_key(&Identifier::parse(crate::ballistic::FUNGUS).ok()?).and_then(|k|ItemStack::new(k,1))?;Some(Baked{body,bones,sack,stack})}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let _=CACHE.set(load(h));}}
pub struct Renderer{pub zombie:bool}
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{let(Some(l),Some(Some(c)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};let(mode,age)=crate::caster_visual::phase(e.id,e.partial).unwrap_or((189,6.));let held=mode&1!=0;let swing=mode&2!=0;let mut pose=c.bones.map(|p|p.map_or(PartPose::ZERO,|(_,p)|p));let stride=(l.walk_animation_pos*0.6662).cos()*l.walk_animation_speed;pose[0].x_rot=l.x_rot.to_radians();pose[0].y_rot=l.y_rot.to_radians();pose[2].x_rot=-stride;pose[3].x_rot=stride;pose[4].x_rot=1.4*stride;pose[5].x_rot=-1.4*stride;let ears=ear_angles(e.age,l.walk_animation_pos,l.walk_animation_speed);pose[6].z_rot=ears[0];pose[7].z_rot=ears[1];if held{pose[2].x_rot=pose[2].x_rot*0.5-PI/10.;}if swing{let progress=(age/6.).clamp(0.,1.);apply_swing(&mut pose,progress);}let bob=(e.age*0.067).sin()*0.05;let roll=(e.age*0.09).cos()*0.05+0.05;pose[2].x_rot+=bob;pose[3].x_rot-=bob;pose[2].z_rot+=roll;pose[3].z_rot-=roll;
 let mut over=[PartOverride::new(0,PartPose::ZERO,true);8];let mut n=0;for(i,b)in c.bones.iter().enumerate(){if let Some((id,_))=b{over[n]=PartOverride::new(*id,pose[i],true);n+=1;}}
 d.rotate_about([0.,1.,0.],-l.body_rot,[0.;3]);if l.death_time>0.{d.rotate_about([0.,0.,1.],90.*((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.),[0.;3]);}d.scale([l.scale,-l.scale,-l.scale]);d.translate([0.,-1.501,0.]);
 if !d.kept_model_with_hurt_overlay(c.body,&over[..n],if self.zombie{"dungeons_mobs:entity/piglin/zombified_fungus_thrower"}else{"dungeons_mobs:entity/piglin/fungus_thrower"},0xffffff,l.has_red_overlay){return Err("Fungus Thrower body draw".into());}if !d.kept_model(c.sack,&[],"dungeons_mobs:entity/fungus_sack",0xffffff){return Err("Fungus Sack draw".into());}
 if held{let p=pose[2];d.push();d.translate([p.x/16.,p.y/16.,p.z/16.]);d.rotate_about([0.,0.,1.],p.z_rot.to_degrees(),[0.;3]);d.rotate_about([0.,1.,0.],p.y_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],p.x_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],-90.,[0.;3]);d.rotate_about([0.,1.,0.],180.,[0.;3]);d.translate([-1./16.,0.125,-0.625]);let _=d.item(&c.stack,ItemDisplayContext::ThirdPersonRightHand,None,e.id as i32);d.pop();}
 Ok(())}}




// Original PiglinModel ear motion uses cumulative walk phase, not wall time
// alone. The custom entity type does not match vanilla ZombifiedPiglin's
// identity-only zombie-arm case, so use the original default humanoid pose.
fn ear_angles(age:f32,walk:f32,speed:f32)->[f32;2]{let phase=age*0.1+walk*0.5;let amp=0.08+speed*0.4;[-PI/6.-(phase*1.2).cos()*amp,PI/6.+phase.cos()*amp]}
fn apply_swing(p:&mut[PartPose;8],progress:f32){
 if !(0.<progress&&progress<1.){return;}
 let yaw=(progress.sqrt()*2.*PI).sin()*0.2;
 p[1].y_rot=yaw;p[2].z=yaw.sin()*5.;p[2].x=-yaw.cos()*5.;p[3].z=-yaw.sin()*5.;p[3].x=yaw.cos()*5.;p[2].y_rot+=yaw;p[3].y_rot+=yaw;p[3].x_rot+=yaw;
 let eased=(1.-(1.-progress).powi(4))*PI;let head=(progress*PI).sin()*-(p[0].x_rot-0.7)*0.75;
 p[2].x_rot-=eased.sin()*1.2+head;p[2].y_rot+=yaw*2.;p[2].z_rot-=(progress*PI).sin()*0.4;
}
#[cfg(test)]mod animation_tests{use super::*;#[test]fn source_ears_follow_travel_and_swing_has_no_stuck_pose(){let idle=ear_angles(0.,0.,0.);assert!((idle[0]+PI/6.+0.08).abs()<1e-5);assert!((idle[1]-PI/6.-0.08).abs()<1e-5);assert_ne!(ear_angles(0.,2.,0.7),idle);let mut p=[PartPose::ZERO;8];p[2].x=-5.;p[3].x=5.;apply_swing(&mut p,0.);assert_eq!(p[2].x,-5.);apply_swing(&mut p,0.5);assert!(p.iter().all(|x|x.is_finite()));assert!(p[2].x_rot.abs()>0.3);}}