//! Original Conjured Slime uses vanilla inner and outer model geometry.
//! The retained draw is a cutout path (the SDK lacks per-draw translucent material).
use mod_api::*;use std::sync::OnceLock;
struct Cache{inner:KeptModel,outer:KeptModel}
static CACHE:OnceLock<Option<Cache>>=OnceLock::new();
fn load(h:&mut dyn ClientHost)->Option<Cache>{let inner=h.bake_layer("minecraft:slime#main")?;let outer=h.bake_layer("minecraft:slime#outer")?;let inner=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:conjured_slime_inner").ok()?,&inner).ok()?;let outer=crate::geo_bake::keep_indexed(h,&Identifier::parse("dungeons_mobs:conjured_slime_outer").ok()?,&outer).ok()?;Some(Cache{inner,outer})}
pub fn prepare(h:&mut dyn ClientHost){if CACHE.get().is_none()&&h.local_player().is_some(){let _=CACHE.set(load(h));}}
pub struct Renderer{pub size:u8}
impl EntityRenderer for Renderer{fn submit(&self,e:&EntityRenderState,d:&mut dyn BlockEntityDrawContext)->Result<(),String>{let Some(l)=e.living.as_ref()else{return Ok(());};let Some(Some(c))=CACHE.get()else{return Err("Conjured Slime model missing".into());};d.rotate_about([0.,1.,0.],-l.body_rot,[0.;3]);if l.death_time>0.{let f=((l.death_time-1.)/20.*1.6).max(0.).sqrt().min(1.);d.rotate_about([0.,0.,1.],90.*f,[0.;3]);}d.translate([0.,0.001,0.]);let s=f32::from(self.size)*0.999;d.scale([s,-s,-s]);d.translate([0.,-1.501,0.]);let spr="dungeons_mobs:entity/slime/conjured_slime";if !d.kept_model_with_hurt_overlay(c.inner,&[],spr,0xffffff,l.has_red_overlay)||!d.kept_model_with_hurt_overlay(c.outer,&[],spr,0xffffff,l.has_red_overlay){return Err("Conjured Slime draw failed".into());}Ok(())}}



