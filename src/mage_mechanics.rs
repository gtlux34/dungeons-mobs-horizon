//! Source-verified Mage illusion, levitation/slam and clone rules, independent
//! of server API integration. Original 4.0.8-beta uses difficulty IDs 0..3.
pub(crate) const VANISH:u16=23;
pub(crate) const VANISH_ACTION:u16=22;
pub(crate) const APPEAR_DELAY:u16=11;
pub(crate) const APPEAR:u16=25;
pub(crate) const ILLUSION_COOLDOWN:u16=60;
pub(crate) const LEVITATE_LENGTH:u16=50;
pub(crate) const LEVITATE_UP:u16=32;
pub(crate) const LEVITATE_RANGE:f64=16.;
pub(crate) const UP:f64=0.1;
pub(crate) const DOWN:f64=-0.5;
pub(crate) const CEILING_HEIGHT:f64=7.;
pub(crate) const SLAM_DAMAGE:f32=10.;
pub(crate) const CLONE_SHOOT:u16=40;
pub(crate) const CLONE_SHOOT_ACTION:u16=20;
pub(crate) const SPOT_SPAWN:u16=10;
pub(crate) const SPOT_LIFE:u16=18;
pub(crate) const MISSILE_DAMAGE:f32=2.5;
pub(crate) fn clone_count(difficulty:u8)->u8{difficulty.min(3)*4}
pub(crate) fn clone_life(difficulty:u8)->u16{u16::from(difficulty.min(3))*100}
pub(crate) fn cooldown(random:u32)->u16{80+(random%120)as u16}
pub(crate) fn slow_ticks(difficulty:u8)->u32{match difficulty{2=>160,3=>320,_=>0}}
pub(crate) fn clone_shoot(distance:f64,los:bool,appearing:bool)->bool{distance.is_finite()&&distance>5.&&distance<=16.&&los&&!appearing}
pub(crate) fn illusions(ready:u16,los:bool,already_present:bool,roll:u32)->bool{ready==0&&los&&!already_present&&roll%10==0}
pub(crate) fn clone_disappears(age:u16,difficulty:u8,hit:bool,owner_hurt:bool,owner_dead:bool,has_target:bool)->bool{hit||age>=clone_life(difficulty)||owner_hurt||owner_dead||!has_target}
#[derive(Clone,Copy,Debug,PartialEq)]pub(crate) enum Lift{Up,Hold,Slam,Done}
pub(crate) fn lift_phase(elapsed:u16,mage_y:f64,target_y:f64,slammed:bool)->Lift{
 if elapsed>=LEVITATE_LENGTH||slammed{return Lift::Done;}if elapsed<=LEVITATE_UP{if target_y<mage_y+CEILING_HEIGHT{Lift::Up}else{Lift::Hold}}else{Lift::Slam}
}
/// Original center of the 25x25 search area uses offsets -12.5..11.5 before
/// flooring to the BlockPos. Preserve negative-coordinate floor semantics.
pub(crate) fn illusion_offset(random_x:u32,random_z:u32)->[i32;2]{[(random_x%25)as i32-13,(random_z%25)as i32-13]}
pub(crate) fn missile_retarget(age:u16,from:[f64;3],target:[f64;3])->Option<[f64;3]>{
 if !(10..=20).contains(&age){return None;}let v=[target[0]-from[0],target[1]-2.-from[1],target[2]-from[2]];let d=v[0].hypot(v[1]).hypot(v[2]);(d>1e-9&&d.is_finite()).then_some(v.map(|x|x/d*0.1))
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn difficulty_and_timing(){assert_eq!([clone_count(0),clone_count(1),clone_count(2),clone_count(3)],[0,4,8,12]);assert_eq!([clone_life(1),clone_life(2),clone_life(3)],[100,200,300]);assert_eq!([slow_ticks(1),slow_ticks(2),slow_ticks(3)],[0,160,320]);assert_eq!((VANISH,VANISH_ACTION,APPEAR_DELAY,APPEAR,SPOT_SPAWN,SPOT_LIFE,ILLUSION_COOLDOWN),(23,22,11,25,10,18,60));assert_eq!((CLONE_SHOOT,CLONE_SHOOT_ACTION),(40,20));assert_eq!(cooldown(119),199);}
 #[test]fn lift_and_clones(){assert_eq!(lift_phase(32,10.,16.9,false),Lift::Up);assert_eq!(lift_phase(32,10.,17.,false),Lift::Hold);assert_eq!(lift_phase(33,10.,17.,false),Lift::Slam);assert_eq!(lift_phase(33,10.,17.,true),Lift::Done);assert!(!clone_disappears(99,1,false,false,false,true));assert!(clone_disappears(100,1,false,false,false,true));assert!(clone_disappears(1,3,false,true,false,true));assert!(!clone_shoot(5.,true,false));assert!(clone_shoot(16.,true,false));assert!(illusions(0,true,false,10));assert!(!illusions(0,true,true,10));}
 #[test]fn original_positions_and_missile(){assert_eq!(illusion_offset(0,24),[-13,11]);assert_eq!(illusion_offset(25,25),[-13,-13]);assert!(missile_retarget(9,[0.;3],[0.,2.,4.]).is_none());assert_eq!(missile_retarget(10,[0.;3],[0.,2.,4.]),Some([0.,0.,0.1]));assert!(missile_retarget(21,[0.;3],[0.,2.,4.]).is_none());}
}
