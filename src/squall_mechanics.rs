//! Source Squall Golem timing and cone/impulse, independent of the SDK.
pub const OPEN:u16=60;
pub const CLOSE:u16=80;
pub const SLEEP:u16=200;
pub const ATTACK:u16=34;
pub const SOUND:u16=12;
pub const HIT:u16=30;
pub const LOCK:u16=15;
pub const COOLDOWN:u16=25;
pub const DAMAGE:f32=15.;
pub fn reach(width:f64,target_width:f64)->f64{((width-0.1)*1.8).powi(2)+target_width}
/// Source checks the non-wrapped arc with range and the wraparound separately;
/// caller limits candidates to the source's inflated bounding box.
pub fn inside(dx:f64,dz:f64,yaw:f32)->bool{let hit=(dz.atan2(dx).to_degrees()-90.).rem_euclid(360.);let d=hit-f64::from(yaw).rem_euclid(360.);(dx.hypot(dz)<=5.&&(-30.0..=30.0).contains(&d))||d>=330.||d<=-330.}
pub fn impulse(v:[f64;3],yaw:f32,strength:f64,resistance:f64,grounded:bool)->[f64;3]{let s=strength*0.8*(1.-resistance*0.35);if s<=0.{return[0.,0.3333333,0.];}let r=f64::from(yaw).to_radians();[-v[0]*0.5-r.sin()*s,if grounded{(v[1]*0.5+s).min(0.4)-v[1]+0.3333333}else{0.3333333},-v[2]*0.5+r.cos()*s]}
#[cfg(test)]mod tests{use super::*;#[test]fn source_timing(){assert_eq!((OPEN,CLOSE,SLEEP,ATTACK,SOUND,HIT,LOCK,COOLDOWN),(60,80,200,34,12,30,15,25));assert!((reach(1.9,0.6)-11.0976).abs()<0.001);}#[test]fn cone(){assert!(inside(0.,4.,0.));assert!(!inside(0.,-4.,0.));assert!(!inside(4.,0.,0.));assert!(!inside(0.,6.,0.));assert!(inside(0.2,4.,1.));assert!(inside(-0.2,4.,359.));}#[test]fn knockback(){let a=impulse([0.;3],0.,1.25,0.,true);assert_eq!(a,[0.,0.7333333,1.]);let b=impulse([0.;3],0.,1.25,1.,false);assert!((b[2]-0.65).abs()<1e-8);assert_eq!(b[1],0.3333333);}}

