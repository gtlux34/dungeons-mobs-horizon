//! Vanilla baked creeper body and charge geometry with retained joints.
use mod_api::*;use std::sync::OnceLock;
const BONES:[&str;5]=["head","right_hind_leg","left_hind_leg","right_front_leg","left_front_leg"];
struct Model{handle:KeptModel,bones:[(u32,PartPose);5]}
struct Cache{body:Model,armor:Option<Model>}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn load(h:&mut dyn ClientHost,layer:&str,id:&str)->Option<Model>{let base=h.bake_layer(layer)?;let mut bones=[(0,PartPose::ZERO);5];for(i,name)in BONES.iter().enumerate(){bones[i]=(base.part_index(name)?,base.get_child(name)?.store_pose());}let handle=h.keep_model(&Identifier::parse(id).ok()?,&base).ok()?;Some(Model{handle,bones})}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_some()||h.local_player().is_none(){return;}let m=(||Some(Cache{body:load(h,"minecraft:creeper#main","dungeons_mobs:icy_creeper_body")?,armor:load(h,"minecraft:creeper#armor","dungeons_mobs:icy_creeper_charge")}))();let _=CACHE.set(m);}
fn draw(m:&Model,l:&LivingRenderState,d:&mut dyn BlockEntityDrawContext,sprite:&str)->bool{let mut poses=m.bones.map(|(_,p)|p);poses[0].x_rot=l.x_rot.to_radians();poses[0].y_rot=l.y_rot.to_radians();let walk=(l.walk_animation_pos*0.6662).cos()*1.4*l.walk_animation_speed;poses[1].x_rot=walk;poses[2].x_rot=-walk;poses[3].x_rot=-walk;poses[4].x_rot=walk;let over:[PartOverride;5]=std::array::from_fn(|i|PartOverride::new(m.bones[i].0,poses[i],true));d.kept_model(m.handle,&over,sprite,0xffffff)}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{let(Some(l),Some(Some(c)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};let(flags,stage,a)=crate::caster_visual::mage_phase(e.id,e.partial).unwrap_or((0,0,0.));let age=match stage{1=>a.min(30.),2=>(30.-a).max(0.),_=>0.};let f=age/28.;let s=crate::icy_creeper_mechanics::scales(f);d.rotate_about([0.,1.,0.],-l.body_rot,[0.;3]);if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}d.scale([l.scale*s[0],-l.scale*s[1],-l.scale*s[2]]);d.translate([0.,-1.501,0.]);if crate::icy_creeper_mechanics::white_overlay(f)>0.{d.unlit(true);}if !draw(&c.body,l,d,"dungeons_mobs:entity/creeper/icy_creeper"){return Ok(());}d.unlit(false);if flags&1!=0{if let Some(a)=&c.armor{d.unlit(true);if !draw(a,l,d,"dungeons_mobs:gui/atlases/armor/dungeons_mobs/creeper_charge"){return Err("Icy creeper charge sprite unavailable".into());}d.unlit(false);}}Ok(())}}


