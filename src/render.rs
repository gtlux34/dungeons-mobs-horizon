//! Native zombie baked layers, retained once. Only animated joint overrides cross per frame.
use mod_api::*;
use std::sync::OnceLock;

const BONES:[&str;5]=["head","right_arm","left_arm","right_leg","left_leg"];
struct Baked {base:ModelPart,handle:Option<KeptModel>,bones:[(u32,PartPose);5]}
static ADULT:OnceLock<Baked>=OnceLock::new();
static BABY:OnceLock<Baked>=OnceLock::new();
fn bake(h:&mut dyn ClientHost,layer:&str,id:&str)->Option<Baked>{
    let base=h.bake_layer(layer)?;
    let mut bones=[(0,PartPose::ZERO);5];
    for(i,name)in BONES.iter().enumerate(){bones[i]=(base.part_index(name)?,base.get_child(name)?.store_pose());}
    let handle=Identifier::parse(id).ok().and_then(|id|crate::geo_bake::keep_indexed(h,&id,&base).ok());
    Some(Baked{base,handle,bones})
}
pub fn prepare(h:&mut dyn ClientHost){
    if ADULT.get().is_some()&&BABY.get().is_some(){return;}if h.local_player().is_none(){return;}
    if ADULT.get().is_none(){if let Some(b)=bake(h,"minecraft:zombie#main","dungeons_mobs:retained_adult_zombie"){let _=ADULT.set(b);}}
    if BABY.get().is_none(){if let Some(b)=bake(h,"minecraft:zombie_baby#main","dungeons_mobs:retained_baby_zombie"){let _=BABY.set(b);}}
}
pub struct ZombieRenderer{pub sprite:&'static str}
impl EntityRenderer for ZombieRenderer{
    fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{
        let Some(l)=e.living.as_ref()else{return Ok(());};
        let b=if l.is_baby{BABY.get()}else{ADULT.get()};
        let Some(b)=b else{return Ok(());};
        let mut poses=b.bones.map(|(_,p)|p);
        let walk=(l.walk_animation_pos*0.6662).cos()*1.4*l.walk_animation_speed;
        poses[0].x_rot=l.x_rot.to_radians();poses[0].y_rot=l.y_rot.to_radians();
        let arms=crate::zombie_visual::arms(crate::caster_visual::phase(e.id,e.partial),e.age);
        for i in 0..2{poses[i+1].x_rot=arms[i][0];poses[i+1].y_rot=arms[i][1];poses[i+1].z_rot=arms[i][2];}
        poses[3].x_rot=walk;poses[4].x_rot=-walk;
        let overrides:Vec<_>=b.bones.iter().zip(poses).map(|((index,_),p)|PartOverride::new(*index,p,true)).collect();
        d.rotate_about([0.,1.,0.],-l.body_rot,[0.;3]);
        if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}
        d.scale([l.scale,-l.scale,-l.scale]);d.translate([0.,-1.501,0.]);
        if b.handle.is_some_and(|h|d.kept_model_with_hurt_overlay(h,&overrides,self.sprite,0xFFFFFF,l.has_red_overlay)){return Ok(());}
        let mut full=b.base.clone();for(name,pose)in BONES.iter().zip(poses){if let Some(p)=full.get_child_mut(name){p.load_pose(pose);}}
        if !d.model_part_with_hurt_overlay(&full,self.sprite,0xFFFFFF,l.has_red_overlay){return Err("Dungeons Mobs zombie texture unavailable".into());}
        Ok(())
    }
}

