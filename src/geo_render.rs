//! External GeckoLib rig runtime. The model is retained once, not rebuilt per entity/frame.
use mod_api::*;
use std::sync::OnceLock;
use crate::{geo,geo_bake,animation};
use std::collections::HashMap;
struct Cached { rig:geo::Rig,clips:HashMap<String,animation::Clip>,hier:KeptModel,hier_indices:Vec<u32>,visible:Vec<bool> }
static REDSTONE:OnceLock<Option<Cached>>=OnceLock::new();
static WRAITH:OnceLock<Option<Cached>>=OnceLock::new();
#[derive(Clone,Copy)]
pub enum Kind { Redstone,Wraith }
impl Kind {
    fn name(self)->&'static str {match self{Self::Redstone=>"redstone_golem",Self::Wraith=>"wraith"}}
    fn sprite(self)->&'static str {match self{Self::Redstone=>"dungeons_mobs:entity/redstone/redstone_golem",Self::Wraith=>"dungeons_mobs:entity/wraith/wraith"}}
    fn cache(self)->&'static OnceLock<Option<Cached>>{match self{Self::Redstone=>&REDSTONE,Self::Wraith=>&WRAITH}}
}
fn load(h:&mut dyn ClientHost,k:Kind)->Option<Cached>{
    let id=Identifier::parse(&format!("dungeons_mobs:geo/{}.geo.json",k.name())).ok()?;
    let bytes=h.resource(PackType::ClientResources,&id)?;
    let rig=geo::read(&bytes).ok()?;
    let aid=Identifier::parse(&format!("dungeons_mobs:animations/{}.animation.json",k.name())).ok()?;
    let clips=animation::read(&h.resource(PackType::ClientResources,&aid)?).ok()?;
    let(tree,hier_indices)=geo_bake::bake_hierarchy(&rig)?;let hier=crate::geo_bake::keep_indexed(h,&Identifier::parse(&format!("dungeons_mobs:hier_{}",k.name())).ok()?,&tree).ok()?;let visible=rig.geometry.bones.iter().map(|b|!matches!(k,Kind::Wraith)||!(b.name.starts_with("armor")||b.name=="bipedCape")).collect();Some(Cached{rig,clips,hier,hier_indices,visible})
}
pub fn prepare(h:&mut dyn ClientHost){
    if [Kind::Redstone,Kind::Wraith].iter().all(|k|k.cache().get().is_some())||h.local_player().is_none(){return;}
    for k in [Kind::Redstone,Kind::Wraith]{if k.cache().get().is_none(){let v=load(h,k);let _=k.cache().set(v);}}
}
pub struct GeoRenderer(pub Kind);
impl EntityRenderer for GeoRenderer {
 fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
    let Some(l)=e.living.as_ref()else{return Ok(());};
    let Some(Some(c))=self.0.cache().get()else{return Err(format!("External geometry {} unavailable",self.0.name()));};
    d.rotate_about([0.,1.,0.],180.-l.body_rot,[0.;3]);
    d.scale([l.scale;3]);d.translate([0.,0.01,0.]);
    let moving=l.walk_animation_speed.abs()>0.15;
    let special=crate::caster_visual::phase(e.id,e.partial).and_then(|(mode,age)|{
      let name=match(self.0,mode){
       (Kind::Redstone,crate::casters::SPELL)=>"animation.redstone_golem.summon",
       (Kind::Redstone,crate::casters::MELEE)=>"animation.redstone_golem.attack",
       (Kind::Wraith,crate::casters::SPELL)=>"wraith_attack",
       (Kind::Wraith,crate::casters::TELEPORT)if age<30.=>"wraith_teleport",_=>return None
      };Some((name,age/20.))
    });
    let (idle,head)=match self.0{
        Kind::Redstone=>(if moving{"animation.redstone_golem.walk"}else{"animation.redstone_golem.general"},"head"),
        Kind::Wraith=>(if moving{"wraith_fly"}else{"wraith_idle"},"bipedHead"),
    };
    let (name,time)=special.unwrap_or((idle,e.age/20.));
    let query=crate::motion::query(e,l);let mut poses=[PartPose::ZERO;255];let n=c.hier_indices.len();
    if crate::guard_transition::evaluate_local(e.id,self.0.name(),e.age,name,time,query,&c.rig,&c.clips,2.,&mut poses[..n],[0,0]).is_none(){return Err(format!("animation {} invalid",name));}
    if special.is_none(){if let Some(i)=c.rig.geometry.bones.iter().position(|b|b.name==head){poses[i].x_rot+=l.x_rot.to_radians();poses[i].y_rot+=l.y_rot.to_radians();}}
    let mut over=[PartOverride::new(0,PartPose::ZERO,true);255];
    for i in 0..n{over[i]=PartOverride::new(c.hier_indices[i],poses[i],c.visible[i]);}
    if d.kept_model_with_hurt_overlay(c.hier,&over[..n],self.0.sprite(),0xffffff,l.has_red_overlay){return Ok(());}
    Err("Retained model draw failed".into())
 }
}