//! Reuse the original animated skeleton rig and separate cosmetic armor mesh.
use mod_api::*;use crate::{geo,geo_bake,animation};use std::{collections::HashMap,sync::OnceLock};
struct Cache{rig:geo::Rig,model:KeptModel,indices:Vec<u32>,visible:Vec<bool>,clips:HashMap<String,animation::Clip>,armor:KeptModel,armor_map:Vec<(u32,usize,u8)>,hands:[usize;2],sword:ItemStack,shield:KeptModel}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn resource(h:&dyn ClientHost,id:&str)->Option<Vec<u8>>{h.resource(PackType::ClientResources,&Identifier::parse(id).ok()?)}
fn load(h:&mut dyn ClientHost)->Option<Cache>{
 let rig=geo::read(&resource(h,"dungeons_mobs:geo/geo_skeleton.geo.json")?).ok()?;
 let b=geo_bake::bake(&rig);let indices=b.names.iter().map(|n|b.flat.part_index(n)).collect::<Option<Vec<_>>>()?;
 let model=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:vanguard_body").ok()?,&b.flat).ok()?;
 let visible=b.names.iter().map(|n|!n.starts_with("armor")&&n!="bipedCape").collect();
 let clips=animation::read(&resource(h,"dungeons_mobs:animations/skeleton_vanguard.animation.json")?).ok()?;
 let a=geo::read(&resource(h,"dungeons_mobs:geo/armor/vanguard_armor.geo.json")?).ok()?;let ab=geo_bake::bake(&a);
 let armor=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:vanguard_armor").ok()?,&ab.flat).ok()?;
 let mut armor_map=Vec::new();for(src,dst,flag)in[("armorHead","armorBipedHead",1),("armorBody","armorBipedBody",2),("armorRightArm","armorBipedRightArm",2),("armorLeftArm","armorBipedLeftArm",2),("armorLeftLeg","armorBipedLeftLeg",4),("armorRightLeg","armorBipedRightLeg",4)]{armor_map.push((ab.flat.part_index(src)?,b.names.iter().position(|n|n==dst)?,flag));}
 for n in ["armorLeftBoot","armorRightBoot"]{if let Some(i)=ab.flat.part_index(n){armor_map.push((i,0,0));}}
 let hands=[b.names.iter().position(|n|n=="bipedHandLeft")?,b.names.iter().position(|n|n=="bipedHandRight")?];
 let sword=h.item_key(&Identifier::parse("minecraft:iron_sword").ok()?).and_then(|k|ItemStack::new(k,1))?;
  let mut mesh=MeshDefinition::new();let root=mesh.root();for(i,(uv,o,size))in [([0,26],[-3.,-13.,-2.],[6.,2.,1.]),([24,26],[-8.,-7.,-2.],[3.,5.,1.]),([16,26],[5.,-7.,-2.],[3.,5.,1.]),([0,0],[-5.,-6.,-2.],[10.,13.,1.]),([0,17],[-6.,-11.,-2.],[12.,5.,1.])].into_iter().enumerate(){mesh.add_or_replace_child(root,&format!("plate_{i}"),CubeListBuilder::create().tex_offs(uv[0],uv[1]).add_box(o,size),PartPose::ZERO);}
 let shield=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:vanguard_shield_model").ok()?,&LayerDefinition::create(mesh,32,32).bake_root()).ok()?;
 Some(Cache{rig,model,indices,visible,clips,armor,armor_map,hands,sword,shield})
}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let c=load(h);let _=CACHE.set(c);}}
pub struct Renderer;
fn item(d:&mut dyn BlockEntityDrawContext,p:PartPose,stack:&ItemStack,id:u32,shield:bool){d.push();d.translate([p.x/16.,p.y/16.,p.z/16.]);d.rotate_about([0.,0.,1.],p.z_rot.to_degrees(),[0.;3]);d.rotate_about([0.,1.,0.],p.y_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],p.x_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],-45.,[0.;3]);if shield{d.translate([0.,0.125,0.25]);d.rotate_about([0.,1.,0.],180.,[0.;3]);}else{d.translate([0.,0.29,0.]);}let _=d.item(stack,ItemDisplayContext::ThirdPersonRightHand,None,id as i32);d.pop();}
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let(Some(l),Some(Some(c)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};let(mode,age)=crate::caster_visual::phase(e.id,e.partial).unwrap_or((128,0.));let flags=(mode>>2)&31;
 let attack=mode&3==1;let block=mode&3==2;let moving=l.walk_animation_speed.abs()>0.15;
 let clip=if attack{"skeleton_vanguard_attack"}else if block{if moving{"skeleton_vanguard_new_walk_blocking"}else{"skeleton_vanguard_new_blocking"}}else if moving{"skeleton_vanguard_new_walk"}else{"skeleton_vanguard_new_idle"};
 let clip_name=clip;let Some(_clip)=c.clips.get(clip_name)else{return Err("Vanguard clip missing".into());};let mut poses=[PartPose::ZERO;255];let n=c.indices.len();
 let q=crate::motion::query(e,l);
 let Some(hand_rotations)=crate::guard_transition::evaluate(e.id,"skeleton_vanguard",e.age,clip_name,if attack{age/20.}else{e.age/20.},q,&c.rig,&c.clips,Some(("bipedHead",[l.x_rot.to_radians(),l.y_rot.to_radians()])),&mut poses[..n],c.hands)else{return Err("Vanguard animation incompatible".into());};
 d.rotate_about([0.,1.,0.],180.-l.body_rot,[0.;3]);d.scale([l.scale;3]);if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
 let mut over=[PartOverride::new(0,PartPose::ZERO,true);255];for i in 0..n{over[i]=PartOverride::new(c.indices[i],poses[i],c.visible[i]);}
 if !d.kept_model_with_hurt_overlay(c.model,&over[..n],"dungeons_mobs:entity/skeleton/skeleton_vanguard",0xffffff,l.has_red_overlay){return Ok(());}
 for (i,&(idx,bone,bit))in c.armor_map.iter().enumerate(){over[i]=PartOverride::new(idx,poses[bone],flags&bit!=0);}
 if !d.kept_model(c.armor,&over[..c.armor_map.len()],"dungeons_mobs:gui/atlases/armor/dungeons_mobs/vanguard",0xffffff){return Err("Vanguard armor unavailable".into());}
 if flags&8!=0{let _=geo_bake::draw_biped_held_item(d,poses[c.hands[0]],hand_rotations[0],&c.sword,e.id,false,false);}
  if flags&16!=0&&!geo_bake::draw_biped_source_shield(d,poses[c.hands[1]],hand_rotations[1],c.shield,"dungeons_mobs:entity/shield/vanguard_shield",block,None){
 let p=poses[c.hands[1]];d.push();if block{d.translate([p.x/16.,p.y/16.+0.1,p.z/16.-0.29]);d.rotate_about([0.,0.,1.],p.z_rot.to_degrees().clamp(-20.,20.),[0.;3]);}else{d.translate([p.x/16.+0.13,p.y/16.+0.05,p.z/16.-0.03]);d.rotate_about([1.,0.,0.],-30.,[0.;3]);d.rotate_about([0.,1.,0.],90.,[0.;3]);}
d.scale([1.,-1.,-1.]);let _=d.kept_model(c.shield,&[],"dungeons_mobs:entity/shield/vanguard_shield",0xffffff);d.pop();
 }
 Ok(())}}
