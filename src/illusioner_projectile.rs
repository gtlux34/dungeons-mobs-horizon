//! Native vanilla projectiles and effect cloud, NBT verified on fbf1ec3.
use mod_api::*;use crate::illusioner_mechanics as r;
fn random(s:&mut u64)->f64{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((*s>>11)as f64+1.)/(1u64<<53)as f64}
pub(crate) fn rocket(h:&mut dyn ServerHost,e:EntityRef,t:EntityRef,d:u8,seed:&mut u64)->bool{
 let(Some(p),Some(q),Some(u))=(e.eye_position(h),t.position(h),e.known_uuid(h))else{return false;};let p=[p[0],p[1]-0.15,p[2]];
 let ht=t.dimensions(h).map(|v|v[1]as f64).unwrap_or(1.8);let delta=[q[0]-p[0],q[1]+ht/3.-p[1],q[2]-p[2]];let triangle=std::array::from_fn(|_|random(seed)-random(seed));let Some(v)=r::rocket_velocity(delta,d,triangle)else{return false;};
 let colors="{shape:\"burst\",colors:[I;14188952,8073150],fade_colors:[I;14188952,8073150]}";let explosions=std::iter::repeat_n(colors,r::rocket_explosions(d) as usize).collect::<Vec<_>>().join(",");
 let owner=[(u>>96)as i32,(u>>64)as i32,(u>>32)as i32,u as i32];let life=10+(random(seed)*6.)as u8+(random(seed)*7.)as u8;
 let cmd=format!("summon minecraft:firework_rocket {:.8} {:.8} {:.8} {{Motion:[{:.8}d,{:.8}d,{:.8}d],ShotAtAngle:1b,Life:0,LifeTime:{},Owner:[I;{},{},{},{}],FireworksItem:{{id:\"minecraft:firework_rocket\",count:1,components:{{\"minecraft:fireworks\":{{flight_duration:0,explosions:[{}]}}}}}},Tags:[\"dm_illusioner_rocket\"]}}",p[0],p[1],p[2],v[0],v[1],v[2],life,owner[0],owner[1],owner[2],owner[3],explosions);
 if e.run_command_silent(h,&cmd,PermissionLevel::Gamemasters){let _=e.play_sound(h,"minecraft:entity.firework_rocket.shoot",1.,(1./(random(seed)*0.4+0.8))as f32);true}else{false}
}
pub(crate) fn cloud(h:&mut dyn ServerHost,e:EntityRef,t:EntityRef)->bool{
 let Some(p)=t.position(h)else{return false;};let p=p.map(|x|x.floor()as i32);let cmd=format!("summon minecraft:area_effect_cloud {} {} {} {{Radius:{}f,RadiusOnUse:{}f,WaitTime:{},Duration:{},RadiusPerTick:{}f,potion_contents:{{custom_effects:[{{id:\"minecraft:blindness\",duration:{},amplifier:0}}]}},Tags:[\"dm_illusioner_cloud\"]}}",p[0],p[1],p[2],r::CLOUD_RADIUS,r::CLOUD_RADIUS_ON_USE,r::CLOUD_WAIT,r::CLOUD_DURATION,-r::CLOUD_RADIUS/(r::CLOUD_DURATION as f32),r::BLIND_DURATION);
 if e.run_command_silent(h,&cmd,PermissionLevel::Gamemasters){let _=e.play_sound(h,"minecraft:entity.illusioner.cast_spell",1.,1.);if let Some(m)=h.mob(t){let _=m.set_target(h,None);}true}else{false}
}
