//! Leapleaf source timeline and offsets. Timings expressed as elapsed ticks.
pub const BASIC:u16=30;pub const BASIC_HIT:u16=15;pub const PREPARE:u16=30;pub const WINDUP:u16=9;pub const JUMP:u16=8;pub const SMASH:u16=25;pub const SMASH_HIT:u16=7;pub const REST:u16=100;pub const STRAFE:u16=40;pub const COOLDOWN:u16=60;pub const LAND_MIN:u16=10;
pub fn offset(p:[f64;3],yaw:f32,side:f64,forward:f64)->[f64;3]{let a=f64::from(yaw).to_radians();[p[0]-forward*a.sin()-side*a.cos(),p[1],p[2]+forward*a.cos()-side*a.sin()]}
pub fn leap(p:[f64;3],q:[f64;3])->[f64;3]{[(q[0]-p[0])*0.15,0.75+((q[1]-p[1])*0.05).clamp(0.,10.),(q[2]-p[2])*0.15]}
pub fn rest_count(difficulty:&str)->u8{match difficulty{"hard"=>3,"normal"=>2,_=>1}}
#[cfg(test)]mod tests{use super::*;#[test]fn timeline(){assert_eq!((BASIC,BASIC_HIT,PREPARE,WINDUP,JUMP,SMASH,SMASH_HIT,REST,STRAFE,COOLDOWN,LAND_MIN),(30,15,30,9,8,25,7,100,40,60,10));assert_eq!(offset([0.;3],0.,-1.,1.5),[1.,0.,1.5]);assert_eq!(leap([0.;3],[8.,4.,0.]),[1.2,0.95,0.]);assert_eq!(rest_count("normal"),2);}}
