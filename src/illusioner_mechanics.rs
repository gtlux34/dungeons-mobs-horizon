//! Rules verified against DungeonsIllusionerEntity and IllusionerCloneEntity
//! in Dungeons Mobs 4.0.8-beta. Kept separate from Mage spell timings.
pub(crate) const VANISH:u16=20;
pub(crate) const VANISH_ACTION:u16=19;
pub(crate) const APPEAR_DELAY:u16=11;
pub(crate) const APPEAR:u16=20;
pub(crate) const SHOOT:u16=35;
pub(crate) const SHOOT_ACTION:u16=20;
pub(crate) const CLONE_SHOOT:u16=38;
pub(crate) const CLONE_SHOOT_ACTION:u16=22;
pub(crate) const BLIND:u16=30;
pub(crate) const BLIND_ACTION:u16=12;
pub(crate) const BLIND_DURATION:u32=100;
pub(crate) const CLOUD_RADIUS:f32=3.;
pub(crate) const CLOUD_WAIT:u16=10;
pub(crate) const CLOUD_RADIUS_ON_USE:f32=-0.5;
pub(crate) const CLOUD_DURATION:u16=600;
pub(crate) const APPROACH:f64=7.5;
pub(crate) fn shoot_ready(distance:f64,los:bool,cooldown:u16)->bool{distance.is_finite()&&distance<=12.5&&los&&cooldown==0}
pub(crate) fn blind_ready(distance:f64,los:bool,cooldown:u16,random:u32)->bool{distance.is_finite()&&distance<=10.&&los&&cooldown==0&&random%30==0}
pub(crate) fn shoot_cooldown(random:u32,clone:bool)->u16{(if clone{20}else{60})+(random%40)as u16}
pub(crate) fn blind_cooldown(random:u32)->u16{200+(random%100)as u16}
pub(crate) fn rocket_explosions(difficulty:u8)->u8{difficulty.min(3)*2}
pub(crate) fn rocket_inaccuracy(difficulty:u8)->f64{18.-f64::from(difficulty.min(3))*7.5}
pub(crate) fn rocket_velocity(delta:[f64;3],difficulty:u8,triangle:[f64;3])->Option<[f64;3]>{let n=delta[0].hypot(delta[1]).hypot(delta[2]);if n<1e-9||!n.is_finite(){return None;}let scale=0.0172275*rocket_inaccuracy(difficulty);Some(std::array::from_fn(|i|delta[i]/n+triangle[i]*scale))}
#[cfg(test)] mod tests{use super::*;
 #[test] fn source_timing(){assert_eq!((VANISH,VANISH_ACTION,APPEAR_DELAY,APPEAR),(20,19,11,20));assert_eq!((SHOOT,SHOOT_ACTION,CLONE_SHOOT,CLONE_SHOOT_ACTION,BLIND,BLIND_ACTION),(35,20,38,22,30,12));assert_eq!((BLIND_DURATION,CLOUD_RADIUS,CLOUD_WAIT,CLOUD_RADIUS_ON_USE,CLOUD_DURATION,APPROACH),(100,3.,10,-0.5,600,7.5));}
 #[test] fn distance_and_cooldown(){assert!(shoot_ready(12.5,true,0));assert!(!shoot_ready(12.6,true,0));assert!(!shoot_ready(5.,false,0));assert!(blind_ready(10.,true,0,30));assert!(!blind_ready(10.1,true,0,30));assert!(!blind_ready(5.,true,1,30));assert_eq!([shoot_cooldown(0,false),shoot_cooldown(39,false),shoot_cooldown(0,true),shoot_cooldown(39,true),blind_cooldown(0),blind_cooldown(99)],[60,99,20,59,200,299]);}
 #[test] fn rocket_parameters(){assert_eq!([rocket_explosions(0),rocket_explosions(1),rocket_explosions(2),rocket_explosions(3)],[0,2,4,6]);assert_eq!([rocket_inaccuracy(1),rocket_inaccuracy(2),rocket_inaccuracy(3)],[10.5,3.,-4.5]);assert_eq!(rocket_velocity([0.,0.,9.],2,[0.;3]),Some([0.,0.,1.]));assert!(rocket_velocity([0.;3],2,[0.;3]).is_none());}
}
