//! Original Sunken Skeleton thin-limbed rig, coral details and crossbow poses.
use mod_api::*;
use std::{f32::consts::PI,sync::OnceLock};
struct Rig{handle:KeptModel,bones:[(u32,PartPose);6],cross:[ItemStack;5],bow:[ItemStack;4]}
static RIG:OnceLock<Option<Rig>>=OnceLock::new();
const BONES:[&str;6]=["head","right_arm","left_arm","right_leg","left_leg","hat"];
fn variant(h:&dyn ClientHost,item:&str,model:Option<&str>)->Option<ItemStack>{let mut s=Identifier::parse(item).ok().and_then(|i|h.item_key(&i)).and_then(|k|ItemStack::new(k,1))?;if let Some(m)=model{let mut c=Compound::new();c.insert("minecraft:item_model".into(),Tag::String(m.into()));s.set_components(c).ok()?;}Some(s)}
fn load(h:&mut dyn ClientHost)->Option<Rig>{
 let mut mesh=MeshDefinition::new();let r=mesh.root();
 // Java renders the normal humanoid head/hat/body, and overrides limb UVs.
 // Its extra root coral parts are not in HumanoidModel's render-part lists.
 // Match the actual reference screenshots, not unused model children.
 mesh.add_or_replace_child(r,"head",CubeListBuilder::create().tex_offs(0,0).add_box([-4.,-8.,-4.],[8.,8.,8.]),PartPose::ZERO);
 mesh.add_or_replace_child(r,"hat",CubeListBuilder::create().tex_offs(32,0).add_box_with([-4.,-8.,-4.],[8.,8.,8.],CubeDeformation::new(0.5)),PartPose::ZERO);
 mesh.add_or_replace_child(r,"body",CubeListBuilder::create().tex_offs(16,16).add_box([-4.,0.,-2.],[8.,12.,4.]),PartPose::ZERO);
 mesh.add_or_replace_child(r,"right_arm",CubeListBuilder::create().tex_offs(0,16).add_box([-1.,-2.,-1.],[2.,12.,2.]),PartPose::offset(-5.,2.,0.));
 mesh.add_or_replace_child(r,"left_arm",CubeListBuilder::create().tex_offs(0,16).mirror().add_box([-1.,-2.,-1.],[2.,12.,2.]),PartPose::offset(5.,2.,0.));
 mesh.add_or_replace_child(r,"right_leg",CubeListBuilder::create().tex_offs(40,16).add_box([-1.,0.,-1.],[2.,12.,2.]),PartPose::offset(-2.,12.,0.));
 mesh.add_or_replace_child(r,"left_leg",CubeListBuilder::create().tex_offs(40,16).mirror().add_box([-1.,0.,-1.],[2.,12.,2.]),PartPose::offset(2.,12.,0.));
 let model=LayerDefinition::create(mesh,64,32).bake_root();let mut bones=[(0,PartPose::ZERO);6];for(i,n)in BONES.iter().enumerate(){bones[i]=(model.part_index(n)?,model.get_child(n)?.store_pose());}
 let handle=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:retained_sunken_skeleton").ok()?,&model).ok()?;
 let cross=[variant(h,"minecraft:crossbow",None)?,variant(h,"minecraft:crossbow",Some("dungeons_mobs:crossbow_pull_0"))?,variant(h,"minecraft:crossbow",Some("dungeons_mobs:crossbow_pull_1"))?,variant(h,"minecraft:crossbow",Some("dungeons_mobs:crossbow_pull_2"))?,variant(h,"minecraft:crossbow",Some("dungeons_mobs:crossbow_arrow"))?];let bow=crate::bow_visual::stacks(h)?;
 Some(Rig{handle,bones,cross,bow})
}
pub fn prepare(h:&mut dyn ClientHost){if RIG.get().is_some()||h.local_player().is_none(){return;}let r=load(h);let _=RIG.set(r);}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
 let(Some(l),Some(Some(r)))=(e.living.as_ref(),RIG.get())else{return Ok(());};let mut p=r.bones.map(|(_,p)|p);
 let walk=(l.walk_animation_pos*0.6662).cos()*1.4*l.walk_animation_speed;
 let(mode,age)=crate::caster_visual::phase(e.id,e.partial).unwrap_or((16,0.));let armed=mode>=32;let charging=mode&1!=0;let ready=mode&2!=0;let bow=mode&4!=0;let swim=mode&8!=0;
 p[0].x_rot=l.x_rot.to_radians();p[0].y_rot=l.y_rot.to_radians();p[1].x_rot=-walk*0.5;p[2].x_rot=walk*0.5;p[3].x_rot=walk;p[4].x_rot=-walk;
 if armed{if bow{p[1].x_rot=-PI/2.+p[0].x_rot;p[2].x_rot=p[1].x_rot;p[1].y_rot=-0.1+p[0].y_rot;p[2].y_rot=0.5+p[0].y_rot;}
 else if charging{let f=(age/25.).clamp(0.,1.);p[1].y_rot=-0.8;p[1].x_rot=-0.97079635;p[2].y_rot=0.4+0.45*f;p[2].x_rot=-0.97079635-0.6*f;}
 else{p[1].y_rot=-0.3+p[0].y_rot;p[2].y_rot=0.6+p[0].y_rot;p[1].x_rot=-PI/2.+p[0].x_rot+0.1;p[2].x_rot=-1.5+p[0].x_rot;}}
 if swim{let s=(e.age*0.1).sin();p[1].x_rot=-2.5132742+0.35*s;p[2].x_rot=-2.5132742-0.35*s;p[1].z_rot=-0.15;p[2].z_rot=0.15;p[3].x_rot+=0.55*s;p[4].x_rot-=0.55*s;p[0].x_rot=0.;}
 p[5]=p[0];
 let over=std::array::from_fn::<_,6,_>(|i|PartOverride::new(r.bones[i].0,p[i],true));
 d.rotate_about([0.,1.,0.],-l.body_rot,[0.;3]);if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
 if swim{d.translate([0.,0.7,0.]);d.rotate_about([1.,0.,0.],80.+l.x_rot,[0.;3]);d.translate([0.,-0.7,0.]);}
 d.scale([l.scale,-l.scale,-l.scale]);d.translate([0.,-1.501,0.]);if !d.kept_model_with_hurt_overlay(r.handle,&over,"dungeons_mobs:entity/ocean/sunken_skeleton",0xffffff,l.has_red_overlay){return Ok(());}
 if armed{let arm=p[1];d.push();d.translate([(arm.x+1.)/16.,arm.y/16.,arm.z/16.]);d.rotate_about([0.,0.,1.],arm.z_rot.to_degrees(),[0.;3]);d.rotate_about([0.,1.,0.],arm.y_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],arm.x_rot.to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],-90.,[0.;3]);d.rotate_about([0.,1.,0.],180.,[0.;3]);d.translate([1./16.,0.125,-0.625]);let i=if ready{4}else if charging{1+((age/25.*3.)as usize).min(2)}else{0};let stack=if bow{&r.bow[if charging{crate::bow_visual::index(age)}else{0}]}else{&r.cross[i]};let _=d.item(stack,ItemDisplayContext::ThirdPersonRightHand,None,e.id as i32);d.pop();}
 Ok(())
}}
