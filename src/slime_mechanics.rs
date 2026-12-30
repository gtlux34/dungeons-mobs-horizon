//! Source Conjured Slime and Slimeball behavior shared by native simulation.
pub const SHOOT_INTERVAL:u16=40;
pub const GOAL_RESTART:u16=300;
pub const TARGET_HEIGHT:f64=4.;
pub const DAMAGE:f32=3.;
pub const SIZE:f32=0.3125;
pub const AIR_DRAG:f64=0.95;
pub const WATER_DRAG:f64=0.8;
/// The source shoots with speed equal to full Euclidean target distance,
/// no spread or acceleration. Therefore its initial velocity is the delta.
pub fn launch(from:[f64;3],to:[f64;3])->Option<[f64;3]>{let d=std::array::from_fn(|i|to[i]-from[i]);if d.iter().any(|x|!x.is_finite())||d.iter().all(|x|x.abs()<1e-9){None}else{Some(d)}}
pub fn drag(v:[f64;3],wet:bool)->[f64;3]{v.map(|x|x*if wet{WATER_DRAG}else{AIR_DRAG})}
pub fn size_stats(size:u8)->(f64,f32,f32){let s=f64::from(size.max(1));(2.04*0.255*s,(s*s)as f32,(0.2+0.1*s)as f32)}
#[cfg(test)]mod tests{use super::*;#[test]fn shot(){assert_eq!(launch([1.,2.,3.],[5.,6.,9.]),Some([4.,4.,6.]));assert!(launch([0.;3],[0.;3]).is_none());assert_eq!(drag([10.,0.,0.],false),[9.5,0.,0.]);assert_eq!(drag([10.,0.,0.],true),[8.,0.,0.]);assert_eq!((SHOOT_INTERVAL,GOAL_RESTART,DAMAGE),(40,300,3.));}#[test]fn sizing(){let(w,h,s)=size_stats(4);assert!((w-2.0808).abs()<1e-8);assert_eq!(h,16.);assert!((s-0.6).abs()<1e-5);}}

