//! Retained original Necromancer mesh, armor and staff. All resource bytes
//! are looked up from the pinned user-supplied original JAR, never bundled.
use mod_api::*;
use crate::{geo,geo_bake,animation};
use std::{collections::HashMap,sync::OnceLock};
struct ArmorPart{index:u32,bone:usize,flag:u8,offset:[f32;3],rotation:[f32;3]}
struct Cache{rig:geo::Rig,body:KeptModel,indices:Vec<u32>,clips:HashMap<String,animation::Clip>,armor:KeptModel,armor_parts:Vec<ArmorPart>,right:usize,trident:ItemStack}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn resource(h:&dyn ClientHost,n:&str)->Option<Vec<u8>>{h.resource(PackType::ClientResources,&Identifier::parse(n).ok()?)}
fn load(h:&mut dyn ClientHost)->Option<Cache>{
 log::debug!("DM Necromancer prepare geometry");let rig=geo::read(&resource(h,"dungeons_mobs:geo/drowned_necromancer.geo.json")?).ok()?;let b=geo_bake::bake(&rig);
 let indices=b.names.iter().map(|n|b.flat.part_index(n)).collect::<Option<Vec<_>>>()?;
 log::debug!("DM Necromancer keep body");let body=h.keep_model(&Identifier::parse("dungeons_mobs:drowned_necromancer_body").ok()?,&b.flat).ok()?;
 log::debug!("DM Necromancer prepare animation");let clips=animation::read(&resource(h,"dungeons_mobs:animations/drowned_necromancer.animation.json")?).ok()?;
 log::debug!("DM Necromancer prepare armor");let ar=geo::read(&resource(h,"dungeons_mobs:geo/armor/drowned_necromancer_armor.geo.json")?).ok()?;let ab=geo_bake::bake(&ar);log::debug!("DM Necromancer keep armor");let armor=h.keep_model(&Identifier::parse("dungeons_mobs:drowned_necromancer_armor").ok()?,&ab.flat).ok()?;
 let mut armor_parts=Vec::new();
 for (src,dst,flag) in [("armorHead","armorBipedHead",1),("armorHood","armorBipedHead",1),("armorBody","armorBipedBody",2),("armorLegsBody","armorBipedBody",0),("armorRightArm","armorBipedRightArm",2),("armorLeftArm","armorBipedLeftArm",2),("armorLeftLeg","armorBipedLeftLeg",4),("armorRightLeg","armorBipedRightLeg",4),("armorCloak","armorBipedBody",0),("armorLeftBoot","armorBipedLeftFoot",0),("armorRightBoot","armorBipedRightFoot",0)]{
  let bone=b.names.iter().position(|n|n==dst)?;let part=ar.geometry.bones.iter().find(|n|n.name==src)?;let base=rig.geometry.bones.get(bone)?;let delta=std::array::from_fn::<_,3,_>(|i|part.pivot[i]-base.pivot[i]);
  let offset=[-delta[0],delta[1],delta[2]];let rotation=[-part.rotation[0].to_radians(),-part.rotation[1].to_radians(),part.rotation[2].to_radians()];
  armor_parts.push(ArmorPart{index:ab.flat.part_index(src)?,bone,flag,offset,rotation});
 }

 log::debug!("DM Necromancer prepare staff");let right=b.names.iter().position(|n|n=="bipedHandRight")?;let trident=h.item_key(&Identifier::parse("dungeons_mobs:necromancer_trident").ok()?).and_then(|k|ItemStack::new(k,1))?;
 log::debug!("DM Necromancer renderer prepared");Some(Cache{rig,body,indices,clips,armor,armor_parts,right,trident})
}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let c=load(h);let _=CACHE.set(c);}}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let(Some(l),Some(Some(c)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};
 let(flags,mode,age)=crate::caster_visual::mage_phase(e.id,e.partial).unwrap_or((15,0,0.));let water=l.is_in_water;
 let moving=l.walk_animation_speed.abs()>0.15;let clip=match mode{1=>"necromancer_summon",2=>"necromancer_shoot",3=>"drowned_necromancer_summon",4=>"drowned_necromancer_trident_storm",5=>"drowned_necromancer_trident_storm_land",6=>"drowned_necromancer_shoot",7=>"drowned_necromancer_shoot_land",_ if water&&moving=>"drowned_necromancer_swim",_ if water=>"drowned_necromancer_idle",_ if moving=>"necromancer_walk",_=>"necromancer_idle"};
 let Some(clip)=c.clips.get(clip)else{return Err("Necromancer animation missing".into());};
 let mut poses=[PartPose::ZERO;255];let n=c.indices.len();let q=animation::Query{life_time:e.age/20.,ground_speed:l.walk_animation_speed,..Default::default()};
 if !geo_bake::rigid_poses(&c.rig,clip,if mode!=0{age/20.}else{e.age/20.},q,Some(("bipedHead",[l.x_rot.to_radians(),l.y_rot.to_radians()])),&mut poses[..n]){return Err("Necromancer rigid pose invalid".into());}
 d.rotate_about([0.,1.,0.],180.-l.body_rot,[0.;3]);d.scale([1.5*l.scale;3]);
 if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
 let mut over=[PartOverride::new(0,PartPose::ZERO,true);255];for i in 0..n{let name=&c.rig.geometry.bones[i].name;let visible=!name.starts_with("armor")&&name!="staffParticles"&&name!="bipedPotionSlot"&&(name!="bipedCape"||flags&2!=0);over[i]=PartOverride::new(c.indices[i],poses[i],visible);}
 if !d.kept_model(c.body,&over[..n],"dungeons_mobs:entity/ocean/drowned_necromancer",0xffffff){return Err("Necromancer body draw failed".into());}
 for(i,p)in c.armor_parts.iter().enumerate(){over[i]=PartOverride::new(p.index,geo_bake::attached_pose(poses[p.bone],p.offset,p.rotation),flags&p.flag!=0);}
 if !d.kept_model(c.armor,&over[..c.armor_parts.len()],"dungeons_mobs:gui/atlases/armor/dungeons_mobs/drowned_necromancer",0xffffff){return Err("Necromancer armor draw failed".into());}
 // The original layer uses minimum pulse 1.0 and covers the whole body.
 // Native unlit draws the opaque mask (not additive blending); keep the
 // original color and do not duplicate armor geometry.
 for i in 0..n{let name=&c.rig.geometry.bones[i].name;let visible=!name.starts_with("armor")&&name!="staffParticles"&&name!="bipedPotionSlot"&&(name!="bipedCape"||flags&2!=0);let mut p=poses[i];p.x_scale=1.001;p.y_scale=1.001;p.z_scale=1.001;over[i]=PartOverride::new(c.indices[i],p,visible);}
 d.unlit(true);let _=d.kept_model(c.body,&over[..n],"dungeons_mobs:entity/ocean/drowned_necromancer_eyes",0xffffff);d.unlit(false);
 if flags&8!=0{let p=poses[c.right];d.push();d.translate([p.x/16.,p.y/16.,p.z/16.]);d.rotate_about([0.,0.,1.],p.z_rot.to_degrees(),[0.;3]);d.rotate_about([0.,1.,0.],p.y_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],p.x_rot.to_degrees()-90.,[0.;3]);let _=d.item(&c.trident,ItemDisplayContext::ThirdPersonRightHand,None,e.id as i32);d.pop();}
 Ok(())
}}


