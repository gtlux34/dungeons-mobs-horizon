//! Vanilla skeleton baked rig, original Mossy texture, retained joint overrides.
use mod_api::*;use std::{f32::consts::PI,sync::OnceLock};
struct Rig{handle:KeptModel,bones:[(u32,PartPose);5],bow:[ItemStack;4]}
static RIG:OnceLock<Rig>=OnceLock::new();
const BONES:[&str;5]=["head","right_arm","left_arm","right_leg","left_leg"];
pub fn prepare(h:&mut dyn ClientHost){if RIG.get().is_some()||h.local_player().is_none(){return;}if let Some(r)=load(h){let _=RIG.set(r);}}
fn load(h:&mut dyn ClientHost)->Option<Rig>{let base=h.bake_layer("minecraft:skeleton#main")?;let mut bones=[(0,PartPose::ZERO);5];for(i,n)in BONES.iter().enumerate(){bones[i]=(base.part_index(n)?,base.get_child(n)?.store_pose());}let id=Identifier::parse("dungeons_mobs:retained_mossy_skeleton").ok()?;let handle=crate::geo_bake::keep_indexed(h,&id,&base).ok()?;let bow=crate::bow_visual::stacks(h)?;Some(Rig{handle,bones,bow})}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let Some(l)=e.living.as_ref()else{return Ok(());};let Some(r)=RIG.get()else{return Ok(());};let mut p=r.bones.map(|(_,p)|p);
 let walk=(l.walk_animation_pos*0.6662).cos()*1.4*l.walk_animation_speed;
 p[0].x_rot=l.x_rot.to_radians();p[0].y_rot=l.y_rot.to_radians();
 let(mode,age)=crate::caster_visual::phase(e.id,e.partial).unwrap_or((0,3.));let bow=matches!(mode,crate::mossy::BOW_IDLE|crate::mossy::BOW_DRAW);let drawing=mode==crate::mossy::BOW_DRAW;
 let aim=crate::bow_visual::aiming(mode,age);let pose=-PI/2.+p[0].x_rot;
 p[1].x_rot=-walk*0.5+(pose+walk*0.5)*aim;p[2].x_rot=walk*0.5+(pose-walk*0.5)*aim;p[1].y_rot=(-0.1+p[0].y_rot)*aim;p[2].y_rot=(0.5+p[0].y_rot)*aim;
 p[3].x_rot=walk;p[4].x_rot=-walk;
 let overrides=std::array::from_fn::<_,5,_>(|i|PartOverride::new(r.bones[i].0,p[i],true));
 d.rotate_about([0.,1.,0.],-l.body_rot,[0.;3]);if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
 d.scale([l.scale,-l.scale,-l.scale]);d.translate([0.,-1.501,0.]);
 if !d.kept_model_with_hurt_overlay(r.handle,&overrides,"dungeons_mobs:entity/skeleton/mossy_skeleton",0xffffff,l.has_red_overlay){return Ok(());}
 if bow{let arm=p[1];d.push();d.translate([(arm.x+1.)/16.,arm.y/16.,arm.z/16.]);d.rotate_about([0.,0.,1.],arm.z_rot.to_degrees(),[0.;3]);d.rotate_about([0.,1.,0.],arm.y_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],arm.x_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],-90.,[0.;3]);d.rotate_about([0.,1.,0.],180.,[0.;3]);d.translate([1./16.,0.125,-0.625]);let _=d.item(&r.bow[if drawing{crate::bow_visual::index(age)}else{0}],ItemDisplayContext::ThirdPersonRightHand,None,e.id as i32);d.pop();}
 Ok(())
}}


