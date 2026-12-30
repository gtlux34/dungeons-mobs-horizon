//! Exact source timing and motion for Iceologer / IceCloud from Dungeons Mobs 4.0.8-beta.
//! Kept separate from the server actor adapter so fixed scenarios can be tested.
pub(crate) const CAST:u16=60;
pub(crate) const CAST_ACTION:u16=20;
pub(crate) const CAST_CHANCE:u32=20;
pub(crate) const FORM:u16=40;
pub(crate) const HOVER:u16=101;
pub(crate) const DROP_WARN:u16=17;
pub(crate) const LAND:u16=22;
pub(crate) const MAX_FORMED_LIFE:u16=151;
pub(crate) const DAMAGE:f32=15.;
pub(crate) const SLOW_TICKS:i32=60;
pub(crate) const SLOW_AMPLIFIER:i32=2;
pub(crate) const IMPACT_EXPAND:f64=2.5;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) enum Phase{Form,Hover,Warn,Fall,Land,Done}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) struct Clock{pub phase:Phase,pub age:u16,pub formed_age:u16}
impl Clock{
 pub(crate) fn new()->Self{Self{phase:Phase::Form,age:0,formed_age:0}}
 pub(crate) fn impact(&mut self)->bool{if matches!(self.phase,Phase::Land|Phase::Done){false}else{self.phase=Phase::Land;self.age=0;true}}
 pub(crate) fn tick(&mut self,target_alive:bool){
  if self.phase==Phase::Done{return;}
  self.age=self.age.saturating_add(1);
  if self.phase!=Phase::Form{self.formed_age=self.formed_age.saturating_add(1);}
  if self.formed_age>=MAX_FORMED_LIFE{self.phase=Phase::Done;return;}
  match self.phase{
   Phase::Form if self.age>=FORM=>{self.age=0;self.phase=if target_alive{Phase::Hover}else{Phase::Warn};},
   Phase::Hover if self.formed_age>=HOVER||!target_alive=>{self.age=0;self.phase=Phase::Warn;},
   Phase::Warn if self.age>=DROP_WARN=>{self.age=0;self.phase=Phase::Fall;},
   Phase::Land if self.age>=LAND-1=>{self.phase=Phase::Done;},
   _=>{}
  }
 }
}
pub(crate) fn should_cast(distance:f64,los:bool,active_owned:bool,random:u32)->bool{distance.is_finite()&&distance<=12.&&los&&!active_owned&&random%CAST_CHANCE==0}
pub(crate) fn next_hover(pos:[f64;3],target:[f64;3],target_height:f64)->[f64;3]{
 let delta=[target[0]-pos[0],target[1]+target_height+3.-pos[1],target[2]-pos[2]];
 if delta[0].hypot(delta[2])<=1.{return pos;}
 let d=delta[0].hypot(delta[1]).hypot(delta[2]);if !d.is_finite()||d<=1e-9{return pos;}
 std::array::from_fn(|i|pos[i]+0.2*delta[i]/d)
}
pub(crate) fn fall_velocity(previous:f64)->f64{previous-1.25}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn cast_rules(){assert!(should_cast(12.,true,false,0));assert!(!should_cast(12.1,true,false,0));assert!(!should_cast(5.,false,false,0));assert!(!should_cast(5.,true,true,0));assert!(!should_cast(5.,true,false,1));assert_eq!((CAST,CAST_ACTION),(60,20));}
 #[test]fn original_lifecycle(){let mut c=Clock::new();for _ in 0..40{c.tick(true)}assert_eq!(c.phase,Phase::Hover);for _ in 0..101{c.tick(true)}assert_eq!(c.phase,Phase::Warn);for _ in 0..17{c.tick(true)}assert_eq!(c.phase,Phase::Fall);assert!(c.impact());assert!(!c.impact());for _ in 0..21{c.tick(true)}assert_eq!(c.phase,Phase::Done);}
 #[test]fn lost_target_drops_once(){let mut c=Clock::new();for _ in 0..40{c.tick(false)}assert_eq!(c.phase,Phase::Warn);for _ in 0..17{c.tick(false)}assert_eq!(c.phase,Phase::Fall);}
 #[test]fn movement_and_impact(){let p=[0.,5.,0.];let q=next_hover(p,[3.,0.,4.],2.);assert!((q[0]-0.12).abs()<1e-9&&(q[2]-0.16).abs()<1e-9);assert_eq!(next_hover(p,[0.6,7.,0.],2.),p);assert_eq!(fall_velocity(fall_velocity(0.)),-2.5);assert_eq!((DAMAGE,SLOW_TICKS,SLOW_AMPLIFIER,IMPACT_EXPAND),(15.,60,2,2.5));}
}
