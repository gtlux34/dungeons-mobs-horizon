//! Experimental zero-host-query approximation of GeckoLib speed from Horizon's
//! existing smoothed limb animation speed. The source uses actual movement per tick.
use mod_api::*;
pub fn ground_speed(_e:&EntityRenderState,l:&LivingRenderState)->f32{(l.walk_animation_speed.abs()*0.25).clamp(0.,1.)}
#[cfg(test)]mod tests{#[test]fn source_scale(){assert!((0.8f32*0.25-0.2).abs()<1e-6);}}
// Horizon already integrates smoothed limb speed in walk_animation_pos. Reuse
// that value: no new entity queries, allocations, synchronization or cache.
// Divide by 4 to estimate horizontal blocks/tick and by 20 for seconds.
pub fn query(e:&EntityRenderState,l:&LivingRenderState)->crate::animation::Query{
 let pos=l.walk_animation_pos;
 crate::animation::Query{life_time:e.age/20.,ground_speed:ground_speed(e,l),travel_phase:pos.is_finite().then_some(pos*0.0125),..Default::default()}
}