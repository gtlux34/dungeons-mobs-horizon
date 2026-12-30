//! Original Icy Creeper follows vanilla creeper fuse and swelling, with the
//! Dungeons Mobs Slowness I detonation and lingering cloud behavior.
pub const FUSE:u8=30;
pub const NEAR:f64=3.;
pub const FAR:f64=7.;
pub const BASE_RADIUS:f32=3.;
pub const SLOW_TICKS:u32=600;
pub const CLOUD_RADIUS:f32=2.5;
pub const CLOUD_WAIT:u16=10;
pub const CLOUD_DURATION:u16=300;
pub const CLOUD_RADIUS_ON_USE:f32=-0.5;
pub fn swell(age:u8,ignited:bool,has_target:bool,distance:f64,los:bool,avoiding_cat:bool)->u8{let activate=ignited||!avoiding_cat&&has_target&&los&&distance.is_finite()&&(distance<NEAR||age>0&&distance<=FAR);if activate{age.saturating_add(1).min(FUSE)}else{age.saturating_sub(1)}}
pub fn radius(charged:bool)->f32{BASE_RADIUS*if charged{2.}else{1.}}
pub fn scales(f:f32)->[f32;3]{let f=f.clamp(0.,1.);let jitter=1.+(f*100.).sin()*f*0.01;let f4=f*f*f*f;let x=(1.+f4*0.4)*jitter;[x,(1.+f4*0.1)/jitter,x]}
pub fn white_overlay(f:f32)->f32{if (f*10.)as i32%2==0{0.}else{f.clamp(0.5,1.)}}
#[cfg(test)]mod tests{use super::*;#[test]fn fuse(){assert_eq!(swell(0,false,true,2.9,true,false),1);assert_eq!(swell(0,false,true,3.1,true,false),0);assert_eq!(swell(4,false,true,6.9,true,false),5);assert_eq!(swell(4,false,true,7.1,true,false),3);assert_eq!(swell(4,false,true,2.,false,false),3);assert_eq!(swell(29,true,false,100.,false,true),30);assert_eq!(radius(false),3.);assert_eq!(radius(true),6.);assert_eq!((SLOW_TICKS,CLOUD_RADIUS,CLOUD_WAIT,CLOUD_DURATION,CLOUD_RADIUS_ON_USE),(600,2.5,10,300,-0.5));}#[test]fn visual(){assert_eq!(scales(0.),[1.;3]);let s=scales(1.);assert!(s[0]>1.38&&s[0]<1.42);assert!(s[1]>1.08&&s[1]<1.12);assert_eq!(white_overlay(0.),0.);assert_eq!(white_overlay(0.15),0.5);}}
