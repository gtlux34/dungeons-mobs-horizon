//! Original Necromancy sprite and stationary 15-tick fade; native declarative
//! particle motion avoids a WASM call per particle per tick.
use mod_api::*;use std::sync::OnceLock;
static KEY:OnceLock<ParticleKey>=OnceLock::new();static SNOW:OnceLock<ParticleKey>=OnceLock::new();static WIND:OnceLock<ParticleKey>=OnceLock::new();static CORRUPTED:OnceLock<ParticleKey>=OnceLock::new();static MAGIC:OnceLock<ParticleKey>=OnceLock::new();
pub fn register(r:&mut dyn Registrar){let _=KEY.set(r.particle_key("dungeons_mobs:necromancy"));let _=SNOW.set(r.particle_key("dungeons_mobs:snowflake"));let _=WIND.set(r.particle_key("dungeons_mobs:wind"));let _=CORRUPTED.set(r.particle_key("dungeons_mobs:corrupted_dust"));let _=MAGIC.set(r.particle_key("dungeons_mobs:corrupted_magic"));}
pub fn spawn(h:&mut dyn ClientHost,p:[f64;3]){if let Some(&key)=KEY.get(){let _=h.add_particle(&ParticleOptions::simple(key),p,[0.;3]);}}

pub fn snow(h:&mut dyn ClientHost,p:[f64;3],v:[f64;3]){if let Some(&key)=SNOW.get(){let _=h.add_particle(&ParticleOptions::simple(key),p,v);}}
pub fn wind(h:&mut dyn ClientHost,p:[f64;3],v:[f64;3]){if let Some(&k)=WIND.get(){let _=h.add_particle(&ParticleOptions::simple(k),p,v);}}

pub fn corrupted(h:&mut dyn ClientHost,p:[f64;3]){if let Some(&k)=CORRUPTED.get(){let _=h.add_particle(&ParticleOptions::simple(k),p,[0.;3]);}}
pub fn magic(h:&mut dyn ClientHost,p:[f64;3]){if let Some(&k)=MAGIC.get(){let _=h.add_particle(&ParticleOptions::simple(k),p,[0.;3]);}}