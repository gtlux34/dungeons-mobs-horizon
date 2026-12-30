//! Mountaineer with the original shared illager rig, enabled 3D sleeves and
//! separate armor. The original cape stays on the animated body, not duplicated.
use mod_api::*;use crate::{geo,geo_bake,animation};use std::{collections::HashMap,sync::OnceLock};
struct Armor{index:u32,bone:usize,flag:u8,offset:[f32;3],rotation:[f32;3],scale:[f32;3]}
struct Cache{rig:geo::Rig,body:KeptModel,indices:Vec<u32>,clips:HashMap<String,animation::Clip>,armor:KeptModel,parts:Vec<Armor>,bow:ItemStack,left:usize,right:usize}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn resource(h:&dyn ClientHost,n:&str)->Option<Vec<u8>>{h.resource(PackType::ClientResources,&Identifier::parse(n).ok()?)}
fn load(h:&mut dyn ClientHost)->Option<Cache>{let rig=geo::read(&resource(h,"dungeons_mobs:geo/geo_illager.geo.json")?).ok()?;let b=geo_bake::bake(&rig);let indices=b.names.iter().map(|n|b.flat.part_index(n)).collect::<Option<Vec<_>>>()?;let body=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:mountaineer_body").ok()?,&b.flat).ok()?;let clips=animation::read(&resource(h,"dungeons_mobs:animations/vindicator.animation.json")?).ok()?;
 let ar=geo::read(&resource(h,"dungeons_mobs:geo/armor/mountaineer_armor.geo.json")?).ok()?;let ab=geo_bake::bake(&ar);let armor=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:mountaineer_armor").ok()?,&ab.flat).ok()?;
 let mut parts=Vec::new();for (src,dst,flag)in[("armorHead","armorBipedHead",1),("armorBody","armorBipedBody",2),("armorRightArm","armorBipedRightArm",2),("armorLeftArm","armorBipedLeftArm",2),("armorLeftLeg","armorBipedLeftLeg",4),("armorRightLeg","armorBipedRightLeg",4),("armorLeftBoot","armorBipedLeftFoot",8),("armorRightBoot","armorBipedRightFoot",8)]{let bone=b.names.iter().position(|n|n==dst)?;let part=ar.geometry.bones.iter().find(|n|n.name==src)?;let base=rig.geometry.bones.get(bone)?;let delta=std::array::from_fn::<_,3,_>(|i|part.pivot[i]-base.pivot[i]);parts.push(Armor{index:ab.flat.part_index(src)?,bone,flag,offset:[-delta[0],delta[1],delta[2]],rotation:[-part.rotation[0].to_radians(),-part.rotation[1].to_radians(),part.rotation[2].to_radians()],scale:[1.;3]});}
 let bow=h.item_key(&Identifier::parse("dungeons_mobs:mountaineer_axe").ok()?).and_then(|k|ItemStack::new(k,1))?;let left=b.names.iter().position(|n|n=="bipedHandLeft")?;let right=b.names.iter().position(|n|n=="bipedHandRight")?;Some(Cache{rig,body,indices,clips,armor,parts,bow,left,right})
}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let _=CACHE.set(load(h));}}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let(Some(l),Some(Some(c)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};
 let(mode,a)=crate::caster_visual::phase(e.id,e.partial).unwrap_or((252,0.));let flags=(mode>>2)&31;let stage=mode&3;let moving=l.walk_animation_speed.abs()>0.15;
 let name=if stage==1{if flags&16!=0{"animation.vindicator.attack_right"}else{"animation.vindicator.attack_both"}}else if stage==2&&moving{if flags&16!=0{"animation.vindicator.run_right"}else{"animation.vindicator.run_both"}}else if moving{if flags&2==0{"animation.vindicator.walk_crossed"}else{"animation.vindicator.walk"}}else if flags&2==0{"animation.vindicator.idle_crossed"}else{"animation.vindicator.idle"};
 let _clip=c.clips.get(name).ok_or("Mountaineer animation missing")?;let n=c.indices.len();let mut pose=[PartPose::ZERO;255];let mut hidden=[false;255];let q=animation::Query{life_time:e.age/20.,ground_speed:l.walk_animation_speed,..Default::default()};
 let Some(((root,scale),rotations))=crate::guard_transition::evaluate_uniform(e.id,"mountaineer",e.age,name,if stage==1{a/20.}else{e.age/20.},q,&c.rig,&c.clips,Some(("bipedHeadBaseRotator",[l.x_rot.to_radians(),l.y_rot.to_radians()])),&mut pose[..n],&mut hidden[..n],[c.right,c.right])else{return Err("Mountaineer invalid pose".into());};
 if scale<=1e-5{return Ok(());}d.rotate_about([0.,1.,0.],180.-l.body_rot,[0.;3]);d.scale([0.9375*l.scale;3]);if scale!=1.{let p=pose[root];let v=[p.x/16.,p.y/16.,p.z/16.];d.translate(v);d.scale([scale;3]);d.translate(v.map(|x|-x));}if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
 let mut over=[PartOverride::new(0,PartPose::ZERO,true);255];for i in 0..n{let name=&c.rig.geometry.bones[i].name;over[i]=PartOverride::new(c.indices[i],pose[i],!hidden[i]&&!name.starts_with("armor")&&name!="illagerArms"&&name!="bipedPotionSlot"&&(name!="bipedCape"||flags&2!=0));}
 if !d.kept_model_with_hurt_overlay(c.body,&over[..n],"dungeons_mobs:entity/illager/mountaineer",0xffffff,l.has_red_overlay){return Err("Mountaineer body draw failed".into());}
 for(i,a)in c.parts.iter().enumerate(){let q=pose[a.bone];let v=q.x_scale;let mut p=geo_bake::attached_pose(q,a.offset.map(|x|x*v),a.rotation);p.x_scale=a.scale[0]*v;p.y_scale=a.scale[1]*v;p.z_scale=a.scale[2]*v;over[i]=PartOverride::new(a.index,p,!hidden[a.bone]&&flags&a.flag!=0);}
 if !d.kept_model(c.armor,&over[..c.parts.len()],"dungeons_mobs:gui/atlases/armor/dungeons_mobs/mountaineer",0xffffff){return Err("Mountaineer armor draw failed".into());}let hand=c.right;if hidden[hand]||flags&16==0{return Ok(());}let _=geo_bake::draw_biped_held_item(d,pose[hand],rotations[0],&c.bow,e.id,false,false);Ok(())
}}

