//! Windcaller with original floating rig, armor and staff. Separate retained
//! geometry preserves per-bone transforms.
use mod_api::*;use crate::{geo,geo_bake,animation};use std::{collections::HashMap,sync::OnceLock};
struct Armor{index:u32,bone:usize,flag:u8,offset:[f32;3],rotation:[f32;3],scale:[f32;3]}
struct Cache{rig:geo::Rig,body:KeptModel,indices:Vec<u32>,clips:HashMap<String,animation::Clip>,armor:KeptModel,parts:Vec<Armor>,staff:ItemStack,hand:usize}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn resource(h:&dyn ClientHost,n:&str)->Option<Vec<u8>>{h.resource(PackType::ClientResources,&Identifier::parse(n).ok()?)}
fn load(h:&mut dyn ClientHost)->Option<Cache>{let rig=geo::read(&resource(h,"dungeons_mobs:geo/windcaller.geo.json")?).ok()?;let b=geo_bake::bake(&rig);let indices=b.names.iter().map(|n|b.flat.part_index(n)).collect::<Option<Vec<_>>>()?;let body=h.keep_model(&Identifier::parse("dungeons_mobs:windcaller_body").ok()?,&b.flat).ok()?;let clips=animation::read(&resource(h,"dungeons_mobs:animations/windcaller.animation.json")?).ok()?;
 let ar=geo::read(&resource(h,"dungeons_mobs:geo/armor/windcaller_armor.geo.json")?).ok()?;let ab=geo_bake::bake(&ar);let armor=h.keep_model(&Identifier::parse("dungeons_mobs:windcaller_armor").ok()?,&ab.flat).ok()?;
 let mut parts=Vec::new();for (src,dst,flag)in[("armorHead","armorBipedHead",1),("armorBody","armorBipedBody",2),("armorCloak","armorBipedBody",0),("armorRightArm","armorBipedRightArm",2),("armorLeftArm","armorBipedLeftArm",2),("armorLeftLeg","armorBipedLeftLeg",0),("armorRightLeg","armorBipedRightLeg",0),("armorLeftBoot","armorBipedLeftFoot",0),("armorRightBoot","armorBipedRightFoot",0)]{let bone=b.names.iter().position(|n|n==dst)?;let part=ar.geometry.bones.iter().find(|n|n.name==src)?;let base=rig.geometry.bones.get(bone)?;let delta=std::array::from_fn::<_,3,_>(|i|part.pivot[i]-base.pivot[i]);parts.push(Armor{index:ab.flat.part_index(src)?,bone,flag,offset:[-delta[0],delta[1],if src=="armorBody"{delta[2]*1.5}else{delta[2]}],rotation:[-part.rotation[0].to_radians(),-part.rotation[1].to_radians(),part.rotation[2].to_radians()],scale:if src=="armorBody"{[1.,1.,1.5]}else{[1.;3]}});}
 let hand=b.names.iter().position(|n|n=="bipedHandRight")?;let staff=h.item_key(&Identifier::parse("dungeons_mobs:windcaller_staff").ok()?).and_then(|k|ItemStack::new(k,1))?;Some(Cache{rig,body,indices,clips,armor,parts,staff,hand})
}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let _=CACHE.set(load(h));}}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let(Some(l),Some(Some(c)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};
 let(mode,a)=crate::caster_visual::phase(e.id,e.partial).unwrap_or((55,0.));let flags=mode&7;let active=a>=64.&&a<100.;let bomb=a>=100.&&a<122.;let moving=l.walk_animation_speed.abs()>0.15;
 let name=if bomb{"windcaller_blast"}else if active{"windcaller_lift"}else if moving{"windcaller_fly"}else{"windcaller_idle"};
 let clip=c.clips.get(name).ok_or("Windcaller animation missing")?;let n=c.indices.len();let mut pose=[PartPose::ZERO;255];let q=animation::Query{life_time:e.age/20.,ground_speed:l.walk_animation_speed,..Default::default()};
 if !geo_bake::rigid_poses(&c.rig,clip,if bomb{(a-100.)/20.}else if active{(a-64.)/20.}else{e.age/20.},q,Some(("bipedHead",[l.x_rot.to_radians(),l.y_rot.to_radians()])),&mut pose[..n]){return Err("Windcaller invalid pose".into());}
 d.rotate_about([0.,1.,0.],180.-l.body_rot,[0.;3]);d.scale([0.9375*l.scale;3]);if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
 let sleeves=crate::settings::enabled(crate::settings::SLEEVES);let mut over=[PartOverride::new(0,PartPose::ZERO,true);255];for i in 0..n{let name=&c.rig.geometry.bones[i].name;over[i]=PartOverride::new(c.indices[i],pose[i],!name.starts_with("armor")&&name!="illagerArms"&&name!="bipedPotionSlot"&&(name!="bipedCape"||flags&2!=0));}
 if !d.kept_model(c.body,&over[..n],if sleeves{"dungeons_mobs:entity/illager/windcaller"}else{"dungeons_mobs:entity/illager/windcaller_sleeved"},0xffffff){return Err("Windcaller body draw failed".into());}
 for(i,a)in c.parts.iter().enumerate(){let mut p=geo_bake::attached_pose(pose[a.bone],a.offset,a.rotation);p.x_scale=a.scale[0];p.y_scale=a.scale[1];p.z_scale=a.scale[2];over[i]=PartOverride::new(a.index,p,flags&a.flag!=0&&(sleeves||!matches!(c.rig.geometry.bones[a.bone].name.as_str(),"armorBipedRightArm"|"armorBipedLeftArm")));}
 if !d.kept_model(c.armor,&over[..c.parts.len()],"dungeons_mobs:gui/atlases/armor/dungeons_mobs/windcaller",0xffffff){return Err("Windcaller armor draw failed".into());}if flags&4!=0{let p=pose[c.hand];d.push();d.translate([p.x/16.,p.y/16.,p.z/16.]);d.rotate_about([0.,0.,1.],p.z_rot.to_degrees(),[0.;3]);d.rotate_about([0.,1.,0.],p.y_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],p.x_rot.to_degrees()-90.,[0.;3]);let _=d.item(&c.staff,ItemDisplayContext::ThirdPersonRightHand,None,e.id as i32);d.pop();}Ok(())
}}

