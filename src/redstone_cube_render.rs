//! The source Java model is one 8x8x8 cube with a 128x64 UV atlas and scale 2.
use mod_api::*;use std::sync::OnceLock;
static CACHE:OnceLock<Option<KeptModel>>=OnceLock::new();
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_some()||h.local_player().is_none(){return;}let mut mesh=MeshDefinition::new();let root=mesh.root();mesh.add_or_replace_child(root,"cube",CubeListBuilder::create().tex_offs(0,0).add_box([-4.,16.,-4.],[8.;3]),PartPose::ZERO);let model=LayerDefinition::create(mesh,128,64).bake_root();let id=Identifier::parse("dungeons_mobs:redstone_cube_retained").unwrap();let _=CACHE.set(h.keep_model(&id,&model).ok());}
pub struct Renderer;
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{let(Some(l),Some(Some(m)))=(e.living.as_ref(),CACHE.get())else{return Ok(());};d.rotate_about([0.,1.,0.],-l.body_rot,[0.;3]);if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}if crate::caster_visual::phase(e.id,e.partial).is_some_and(|(m,_)|m==33){d.rotate_about([1.,0.,0.],-18.*e.age,[0.,0.5,0.]);}d.translate([0.,0.001,0.]);d.scale([2.*l.scale,-2.*l.scale,-2.*l.scale]);d.translate([0.,-1.501,0.]);if !d.kept_model(*m,&[],"dungeons_mobs:entity/redstone/redstone_cube",0xffffff){return Err("Redstone Cube draw failed".into());}Ok(())}}

