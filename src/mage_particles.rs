use mod_api::*;use std::sync::OnceLock;static POOF:OnceLock<ParticleKey>=OnceLock::new();
pub fn register(r:&mut dyn Registrar){let _=POOF.set(r.particle_key("minecraft:poof"));}
pub fn poof_key()->Option<ParticleKey>{POOF.get().copied()}
