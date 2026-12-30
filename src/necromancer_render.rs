//! Retained original Necromancer mesh, armor and staff. All resource bytes
//! are looked up from the pinned user-supplied original JAR, never bundled.
use mod_api::*;
use crate::{geo,geo_bake,animation};
use std::{collections::HashMap,sync::OnceLock};
struct ArmorPart{index:u32,bone:usize,flag:u8,offset:[f32;3],rotation:[f32;3]}
struct Cache{rig:geo::Rig,body:KeptModel,indices:Vec<u32>,clips:HashMap<String,animation::Clip>,armor:KeptModel,armor_parts:Vec<ArmorPart>,right_hand:usize,left_hand:usize,head:usize,eye:KeptModel,eye_index:u32,particle_bone:usize,staff:ItemStack}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn resource(h:&dyn ClientHost,n:&str)->Option<Vec<u8>>{h.resource(PackType::ClientResources,&Identifier::parse(n).ok()?)}
fn load(h:&mut dyn ClientHost)->Option<Cache>{
 log::debug!("DM Necromancer prepare geometry");let rig=geo::read(&resource(h,"dungeons_mobs:geo/necromancer.geo.json")?).ok()?;let b=geo_bake::bake(&rig);
 let indices=b.names.iter().map(|n|b.flat.part_index(n)).collect::<Option<Vec<_>>>()?;
 log::debug!("DM Necromancer keep body");let body=h.keep_model(&Identifier::parse("dungeons_mobs:necromancer_body").ok()?,&b.flat).ok()?;
 log::debug!("DM Necromancer prepare animation");let clips=animation::read(&resource(h,"dungeons_mobs:animations/necromancer.animation.json")?).ok()?;
 log::debug!("DM Necromancer prepare armor");let ar=geo::read(&resource(h,"dungeons_mobs:geo/armor/necromancer_armor.geo.json")?).ok()?;let ab=geo_bake::bake(&ar);log::debug!("DM Necromancer keep armor");let armor=h.keep_model(&Identifier::parse("dungeons_mobs:necromancer_armor").ok()?,&ab.flat).ok()?;
 let mut armor_parts=Vec::new();
 for (src,dst,flag) in [("armorHead","armorBipedHead",1),("armorHood","armorBipedHead",1),("armorBody","armorBipedBody",2),("armorLeggingsTop","armorBipedBody",4),("flapThing","armorBipedBody",4),("armorRightArm","armorBipedRightArm",2),("armorLeftArm","armorBipedLeftArm",2),("armorLeftLeg","armorBipedLeftLeg",4),("armorRightLeg","armorBipedRightLeg",4),("armorCloak","armorBipedBody",0),("armorLeftBoot","armorBipedLeftFoot",0),("armorRightBoot","armorBipedRightFoot",0)]{
  let bone=b.names.iter().position(|n|n==dst)?;let part=ar.geometry.bones.iter().find(|n|n.name==src)?;let base=rig.geometry.bones.get(bone)?;let delta=std::array::from_fn::<_,3,_>(|i|part.pivot[i]-base.pivot[i]);
  let offset=[-delta[0],delta[1],delta[2]];let rotation=[-part.rotation[0].to_radians(),-part.rotation[1].to_radians(),part.rotation[2].to_radians()];
  armor_parts.push(ArmorPart{index:ab.flat.part_index(src)?,bone,flag,offset,rotation});
 }
 let right_hand=b.names.iter().position(|n|n=="bipedHandRight")?;let left_hand=b.names.iter().position(|n|n=="bipedHandLeft")?;
 log::debug!("DM Necromancer prepare staff");let head=b.names.iter().position(|n|n=="bipedHead")?;let particle_bone=b.names.iter().position(|n|n=="staffParticles")?;let head_part=b.flat.get_child("bipedHead")?;let eye_mesh=ModelPart::new(vec![],vec![("head".into(),ModelPart::new(head_part.polygons.clone(),vec![],PartPose::ZERO))],PartPose::ZERO);let eye_index=eye_mesh.part_index("head")?;let eye=h.keep_model(&Identifier::parse("dungeons_mobs:necromancer_eye_overlay").ok()?,&eye_mesh).ok()?;let staff=h.item_key(&Identifier::parse("dungeons_mobs:necromancer_staff").ok()?).and_then(|k|ItemStack::new(k,1))?;
 log::debug!("DM Necromancer renderer prepared");Some(Cache{rig,body,indices,clips,armor,armor_parts,right_hand,left_hand,head,eye,eye_index,particle_bone,staff})
}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let c=load(h);let _=CACHE.set(c);}}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let(Some(l),Some(Some(c)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};
 let(mode,age)=crate::caster_visual::phase(e.id,e.partial).unwrap_or((124,0.));let flags=(mode>>2)&15;
 let moving=l.walk_animation_speed.abs()>0.15;let clip=match mode&3{1=>"necromancer_summon",2=>"necromancer_shoot",_ if moving=>"necromancer_walk",_=>"necromancer_idle"};
 let Some(clip)=c.clips.get(clip)else{return Err("Necromancer animation missing".into());};
 let mut poses=[PartPose::ZERO;255];let n=c.indices.len();let q=animation::Query{life_time:e.age/20.,ground_speed:l.walk_animation_speed,..Default::default()};
 if !geo_bake::rigid_poses(&c.rig,clip,if mode&3!=0{age/20.}else{e.age/20.},q,Some(("bipedHead",[l.x_rot.to_radians(),l.y_rot.to_radians()])),&mut poses[..n]){return Err("Necromancer rigid pose invalid".into());}
 d.rotate_about([0.,1.,0.],180.-l.body_rot,[0.;3]);d.scale([1.3*l.scale;3]);
 if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
 let mut over=[PartOverride::new(0,PartPose::ZERO,true);255];for i in 0..n{let name=&c.rig.geometry.bones[i].name;let visible=!name.starts_with("armor")&&name!="staffParticles"&&name!="bipedPotionSlot"&&(name!="bipedCape"||flags&2!=0);over[i]=PartOverride::new(c.indices[i],poses[i],visible);}
 if !d.kept_model(c.body,&over[..n],"dungeons_mobs:entity/skeleton/necromancer",0xffffff){return Err("Necromancer body draw failed".into());}
 for(i,p)in c.armor_parts.iter().enumerate(){over[i]=PartOverride::new(p.index,geo_bake::attached_pose(poses[p.bone],p.offset,p.rotation),flags&p.flag!=0);}
 if !d.kept_model(c.armor,&over[..c.armor_parts.len()],"dungeons_mobs:gui/atlases/armor/dungeons_mobs/necromancer",0xffffff){return Err("Necromancer armor draw failed".into());}
 let glow=(e.age*0.2).cos().max(0.5);let rgb=(255.*glow).round()as u32;let tint=rgb*0x010101;let mut eye_pose=poses[c.head];eye_pose.x_scale=1.001;eye_pose.y_scale=1.001;eye_pose.z_scale=1.001;d.unlit(true);let _=d.kept_model(c.eye,&[PartOverride::new(c.eye_index,eye_pose,true)],"dungeons_mobs:entity/skeleton/necromancer_eyes",tint);d.unlit(false);
 if flags&8!=0{let _=c.left_hand;let p=poses[c.right_hand];d.push();d.translate([p.x/16.,p.y/16.,p.z/16.]);d.rotate_about([0.,0.,1.],p.z_rot.to_degrees(),[0.;3]);d.rotate_about([0.,1.,0.],p.y_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],p.x_rot.to_degrees()-90.,[0.;3]);let _=d.item(&c.staff,ItemDisplayContext::ThirdPersonRightHand,None,e.id as i32);d.pop();}
 Ok(())
}}

pub fn particle_position(h:&dyn ClientHost,id:u32,mode:u8,age:u8)->Option<[f64;3]>{
 let c=CACHE.get()?.as_ref()?;let e=h.entity(id)?;if !matches!(e.kind(h).map(|k|k.id(h)).as_deref(),Some(crate::necromancer::KIND|crate::necromancer::DROWNED)){return None;}let p=e.position(h)?;let [yaw,_]=e.rotation(h)?;
 let clip=c.clips.get(if mode&3==1{"necromancer_summon"}else{"necromancer_shoot"})?;
 let q=animation::Query{life_time:f32::from(age)/20.,..Default::default()};let pose=geo_bake::one_rigid_pose(&c.rig,clip,f32::from(age)/20.,q,c.particle_bone)?;
 let a=f64::from(180.-yaw).to_radians();let x=f64::from(pose.x)*1.3/16.;let y=f64::from(pose.y)*1.3/16.;let z=f64::from(pose.z)*1.3/16.;
 Some([p[0]+x*a.cos()+z*a.sin(),p[1]+y,p[2]-x*a.sin()+z*a.cos()])
}
