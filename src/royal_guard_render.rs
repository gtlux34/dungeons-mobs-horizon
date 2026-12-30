//! The Royal Guard uses the original illager rig, separately equipped armor,
//! the vanilla shield plate/handle geometry and the original shield texture.
use mod_api::*;use crate::{geo,geo_bake,animation};use std::{collections::HashMap,sync::OnceLock};
struct ArmorPart{index:u32,bone:usize,flag:u8,offset:[f32;3],rotation:[f32;3],scale:[f32;3]}
struct Cache{rig:geo::Rig,body:KeptModel,indices:Vec<u32>,clips:HashMap<String,animation::Clip>,armor:KeptModel,parts:Vec<ArmorPart>,shield:KeptModel,shield_solid_backing:KeptModel,axe:ItemStack,left:usize,right:usize}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn resource(h:&dyn ClientHost,n:&str)->Option<Vec<u8>>{h.resource(PackType::ClientResources,&Identifier::parse(n).ok()?)}
fn load(h:&mut dyn ClientHost)->Option<Cache>{
 let rig=geo::read(&resource(h,"dungeons_mobs:geo/geo_illager.geo.json")?).ok()?;let b=geo_bake::bake(&rig);let indices=b.names.iter().map(|n|b.flat.part_index(n)).collect::<Option<Vec<_>>>()?;
 let body=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:royal_guard_body").ok()?,&b.flat).ok()?;let clips=animation::read(&resource(h,"dungeons_mobs:animations/royal_guard.animation.json")?).ok()?;
 let mut ar=geo::read(&resource(h,"dungeons_mobs:geo/armor/royal_guard_armor.geo.json")?).ok()?;separate_helmet_crown(&rig,&mut ar);let ab=geo_bake::bake(&ar);let armor=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:royal_guard_armor").ok()?,&ab.flat).ok()?;
 let mut parts=Vec::new();for(src,dst,flag)in[("armorHead","armorBipedHead",1),("armorBody","armorBipedBody",2),("chest","armorBipedBody",2),("armorRightArm","armorBipedRightArm",2),("armorLeftArm","armorBipedLeftArm",2),("armorRightLeg","armorBipedRightLeg",4),("armorLeftLeg","armorBipedLeftLeg",4),("armorRightBoot","armorBipedRightFoot",32),("armorLeftBoot","armorBipedLeftFoot",32)]{
  let bone=b.names.iter().position(|n|n==dst)?;let part=ar.geometry.bones.iter().find(|n|n.name==src)?;let base=rig.geometry.bones.get(bone)?;let delta=std::array::from_fn::<_,3,_>(|i|part.pivot[i]-base.pivot[i]);parts.push(ArmorPart{index:ab.flat.part_index(src)?,bone,flag,offset:[-delta[0],delta[1],if matches!(src,"armorBody"|"chest"){delta[2]*1.5}else{delta[2]}],rotation:[-part.rotation[0].to_radians(),-part.rotation[1].to_radians(),part.rotation[2].to_radians()],scale:if matches!(src,"armorBody"|"chest"){[1.,1.,1.5]}else{[1.;3]}});
 }
 let mut mesh=MeshDefinition::new();let root=mesh.root();
 mesh.add_or_replace_child(root,"plate",CubeListBuilder::create().tex_offs(0,0).add_box([-6.,-11.,-2.],[12.,22.,1.]),PartPose::ZERO);
 mesh.add_or_replace_child(root,"handle",CubeListBuilder::create().tex_offs(26,0).add_box([-1.,-3.,-1.],[2.,6.,6.]),PartPose::ZERO);
 let shield=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:royal_guard_shield_model").ok()?,&LayerDefinition::create(mesh,64,64).bake_root()).ok()?;
  // Forge renders the shield using an opaque entity layer. Its handle has alpha-zero
 // texels with RGB 0x6dbe03. Horizon's retained model uses cutout, so preserve
 // those original RGB values through a slightly inset solid backing, without
 // rewriting or redistributing the upstream PNG or changing its outline.
 let mut backing=MeshDefinition::new();let root=backing.root();
 backing.add_or_replace_child(root,"handle_backing",CubeListBuilder::create().tex_offs(0,0).add_box([-0.99,-2.99,-0.99],[1.98,5.98,5.98]),PartPose::ZERO);
 let shield_solid_backing=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:royal_guard_shield_solid_backing").ok()?,&LayerDefinition::create(backing,64,64).bake_root()).ok()?;
 let axe=h.item_key(&Identifier::parse("minecraft:iron_axe").ok()?).and_then(|k|ItemStack::new(k,1))?;
 let left=b.names.iter().position(|n|n=="bipedHandLeft")?;let right=b.names.iter().position(|n|n=="bipedHandRight")?;
 Some(Cache{rig,body,indices,clips,armor,parts,shield,shield_solid_backing,axe,left,right})
}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let _=CACHE.set(load(h));}}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let(Some(l),Some(Some(c)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};
 let(mode,packed_age)=crate::caster_visual::phase(e.id,e.partial).unwrap_or((252,64.));let boots=packed_age>=64.;let flags=((mode>>2)&31)|if boots{32}else{0};let age=if boots{packed_age-64.}else{packed_age};
 let attack=mode&3==1;let blocking=mode&3==2;let moving=l.walk_animation_speed.abs()>0.15;
 let name=if attack{"royal_guard_attack"}else if blocking{if moving{"royal_guard_new_walk_blocking"}else{"royal_guard_new_blocking"}}else if moving{"royal_guard_new_walk"}else{"royal_guard_new_idle"};
 if !c.clips.contains_key(name){return Err("Royal Guard clip missing".into());}
 let mut poses=[PartPose::ZERO;255];let n=c.indices.len();let q=crate::motion::query(e,l);
 let Some([right_rotation,left_rotation])=crate::guard_transition::evaluate(e.id,"royal_guard",e.age,name,if attack{age/20.}else{e.age/20.},q,&c.rig,&c.clips,Some(("bipedHeadBaseRotator",[l.x_rot.to_radians(),l.y_rot.to_radians()])),&mut poses[..n],[c.right,c.left])else{return Err("Royal Guard animation invalid".into());};
 d.rotate_about([0.,1.,0.],180.-l.body_rot,[0.;3]);d.scale([1.125*l.scale;3]);if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
 let mut over=[PartOverride::new(0,PartPose::ZERO,true);255];for i in 0..n{let s=&c.rig.geometry.bones[i].name;over[i]=PartOverride::new(c.indices[i],poses[i],!s.starts_with("armor")&&!matches!(s.as_str(),"illagerArms"|"bipedCape"|"bipedPotionSlot"));}
 if !d.kept_model_with_hurt_overlay(c.body,&over[..n],"dungeons_mobs:entity/illager/royal_guard",0xffffff,l.has_red_overlay){return Err("Royal Guard body unavailable".into());}
 for(i,a)in c.parts.iter().enumerate(){let mut p=geo_bake::attached_pose(poses[a.bone],a.offset,a.rotation);p.x_scale=a.scale[0];p.y_scale=a.scale[1];p.z_scale=a.scale[2];over[i]=PartOverride::new(a.index,p,flags&a.flag!=0);}
 if !d.kept_model(c.armor,&over[..c.parts.len()],"dungeons_mobs:gui/atlases/armor/dungeons_mobs/royal_guard",0xffffff){return Err("Royal Guard armor unavailable".into());}
 if flags&8!=0{let _=geo_bake::draw_biped_held_item(d,poses[c.right],right_rotation,&c.axe,e.id,false,false);}
 if flags&16!=0&&!geo_bake::draw_biped_source_shield(d,poses[c.left],left_rotation,c.shield,"dungeons_mobs:entity/shield/royal_guard_shield_base_no_pattern",blocking,Some(c.shield_solid_backing)){
  let p=poses[c.left];d.push();
  if blocking{d.translate([p.x/16.-0.10,p.y/16.-0.19,p.z/16.-0.25]);d.rotate_about([0.,0.,1.],p.z_rot.to_degrees().clamp(-28.,28.),[0.;3]);d.rotate_about([0.,1.,0.],-120.,[0.;3]);}
  else{d.translate([p.x/16.-0.17,p.y/16.+0.08,p.z/16.+0.06]);d.rotate_about([0.,1.,0.],-80.,[0.;3]);d.rotate_about([0.,0.,1.],95.,[0.;3]);}
  d.scale([1.,-1.,-1.]);let _=d.kept_model(c.shield_solid_backing,&[],"dungeons_mobs:entity/solid_white",0x6dbe03);let _=d.kept_model(c.shield,&[],"dungeons_mobs:entity/shield/royal_guard_shield_base_no_pattern",0xffffff);d.pop();
 }
 Ok(())
}}


// Source scalp and helmet crown are coplanar (y=34). Forge armor uses
// a separate layered pass; retained geometry can z-fight. Raise the
// crown by 1/32 model pixel, preserving the original integer box UVs.
fn separate_helmet_crown(body:&geo::Rig,armor:&mut geo::Rig)->bool{
 let Some(head)=body.geometry.bones.iter().find(|b|b.name=="bipedHead")else{return false;};
 let Some(scalp)=head.cubes.iter().find(|c|c.size==[8.,10.,8.])else{return false;};
 let Some(helmet)=armor.geometry.bones.iter_mut().find(|b|b.name=="armorHead")else{return false;};
 let Some(crown)=helmet.cubes.iter_mut().find(|c|c.size==[10.,10.,10.]&&matches!(c.uv,geo::Uv::Box([56.,32.])))else{return false;};
 if (scalp.origin[1]+scalp.size[1] - crown.origin[1]-crown.size[1]).abs()>0.0001{return false;}
 crown.size[1]+=1./32.;true
}
#[cfg(test)]
mod helmet_tests{
 use super::*;
 #[test]fn crown_depth_is_separated_without_changing_source_texel_dimensions(){
  let body=crate::reference_path("geo/geo_illager.geo.json");let armor=crate::reference_path("geo/armor/royal_guard_armor.geo.json");
  let body=geo::read(&std::fs::read(body).unwrap()).unwrap();let mut armor=geo::read(&std::fs::read(armor).unwrap()).unwrap();
  assert!(separate_helmet_crown(&body,&mut armor));let head=armor.geometry.bones.iter().find(|b|b.name=="armorHead").unwrap();
  let c=&head.cubes[0];assert_eq!(c.origin,[-5.,24.,-5.]);assert_eq!(c.size.map(f32::floor),[10.,10.,10.]);assert!(c.origin[1]+c.size[1]>34.);assert!(matches!(c.uv,geo::Uv::Box([56.,32.])));assert!(!separate_helmet_crown(&body,&mut armor));
 }
}