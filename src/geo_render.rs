//! External GeckoLib rig runtime. The model is retained once, not rebuilt per entity/frame.
use mod_api::*;
use std::sync::OnceLock;
use crate::{geo,geo_bake,animation};
use std::collections::HashMap;
struct Cached { handle:Option<KeptModel>,hidden:Vec<PartOverride>,rig:geo::Rig,clips:HashMap<String,animation::Clip>,indices:Vec<u32>,hier:KeptModel,hier_indices:Vec<u32>,visible:Vec<bool> }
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
    let mut b=geo_bake::bake(&rig);
    // Original Wraith model explicitly hides the cape and armor geometry
    // until an equipped armor layer is drawn; no untextured slabs.
    let mut hidden=Vec::new();
    if matches!(k,Kind::Wraith){
        for n in &b.names{
            if n.starts_with("armor")||n=="bipedCape"{
                let index=b.flat.part_index(n)?;
                let part=b.flat.get_child_mut(n)?;
                part.polygons.clear();
                hidden.push(PartOverride::new(index,part.store_pose(),false));
            }
        }
    }
    let aid=Identifier::parse(&format!("dungeons_mobs:animations/{}.animation.json",k.name())).ok()?;
    let clips=animation::read(&h.resource(PackType::ClientResources,&aid)?).ok()?;
    let indices=b.names.iter().map(|n|b.flat.part_index(n)).collect::<Option<Vec<_>>>()?;
    let handle=h.keep_model(&Identifier::parse(&format!("dungeons_mobs:retained_{}",k.name())).ok()?,&b.flat).ok();
    let(tree,hier_indices)=geo_bake::bake_hierarchy(&rig)?;let hier=h.keep_model(&Identifier::parse(&format!("dungeons_mobs:hier_{}",k.name())).ok()?,&tree).ok()?;let visible=rig.geometry.bones.iter().map(|b|!matches!(k,Kind::Wraith)||!(b.name.starts_with("armor")||b.name=="bipedCape")).collect();Some(Cached{handle,hidden,rig,clips,indices,hier,hier_indices,visible})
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
    if let Some((mode,age))=crate::caster_visual::phase(e.id,e.partial){
      let special=match(self.0,mode){(Kind::Redstone,crate::casters::SPELL)=>Some("animation.redstone_golem.summon"),(Kind::Redstone,crate::casters::MELEE)=>Some("animation.redstone_golem.attack"),(Kind::Wraith,crate::casters::SPELL)=>Some("wraith_attack"),(Kind::Wraith,crate::casters::TELEPORT)if age<30.=>Some("wraith_teleport"),_=>None};
      if let Some(clip)=special.and_then(|n|c.clips.get(n)){let n=c.hier_indices.len();let mut pose=[PartPose::ZERO;255];let mut overrides=[PartOverride::new(0,PartPose::ZERO,true);255];let q=animation::Query{life_time:e.age/20.,ground_speed:l.walk_animation_speed,..Default::default()};if geo_bake::local_poses(&c.rig,clip,age/20.,q,&mut pose[..n]){for i in 0..n{overrides[i]=PartOverride::new(c.hier_indices[i],pose[i],c.visible[i]);}if d.kept_model(c.hier,&overrides[..n],self.0.sprite(),0xffffff){return Ok(());}}}
    }
    let (clip,head)=match self.0{
        Kind::Redstone=>(if moving{"animation.redstone_golem.walk"}else{"animation.redstone_golem.general"},"head"),
        Kind::Wraith=>(if moving{"wraith_fly"}else{"wraith_idle"},"bipedHead"),
    };
    let query=animation::Query{life_time:e.age/20.,ground_speed:l.walk_animation_speed,..Default::default()};
    let mut poses=[PartPose::ZERO;255];
    let len=c.indices.len();
    let anim=c.clips.get(clip).is_some_and(|clip|geo_bake::rigid_poses(&c.rig,clip,e.age/20.,query,Some((head,[l.x_rot.to_radians(),l.y_rot.to_radians()])),&mut poses[..len]));
    if !anim{return Err(format!("animation {} unavailable or requires scaled hierarchy",clip));}
    // One shallow retained draw; no per-face geometry or texture data crosses the ABI.
    let overrides=c.indices.iter().zip(&poses).map(|(&i,&p)|PartOverride::new(i,p,!c.hidden.iter().any(|h|h.index==i))).collect::<Vec<_>>();
    if c.handle.is_some_and(|handle|d.kept_model(handle,&overrides,self.0.sprite(),0xffffff)){return Ok(());}
    return Err("Retained model registration or draw failed".into());
 }
}

