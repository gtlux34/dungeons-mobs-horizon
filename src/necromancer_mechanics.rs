//! Necromancer timing and motion, derived from the original 4.0.8-beta Java mechanics.
//! The authoritative entity controller and visual adapters are separate.
pub(crate) const SUMMON_DURATION:u8=45;
pub(crate) const SHOT_DURATION:u8=20;
pub(crate) const SHOT_ACTION:u8=13;
pub(crate) const SUMMON_CAP:usize=4;
pub(crate) const SPOT_SPAWN:u8=10;
pub(crate) const SPOT_DESPAWN:u8=18;
pub(crate) const ORB_FORM:u16=20;
pub(crate) const ORB_VANISH_AT:u16=200;
pub(crate) const ORB_VANISH_LENGTH:u16=40;
pub(crate) const ORB_DAMAGE:f32=6.;
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(crate) enum Spell{Summon,Shoot}
impl Spell{
 pub(crate) fn duration(self)->u8{match self{Self::Summon=>SUMMON_DURATION,Self::Shoot=>SHOT_DURATION}}
}
pub(crate) fn choose_spell(distance:f64,los:bool,cooldown:u16)->Option<Spell>{
 if !los||!distance.is_finite()||distance<=5.{None}else if cooldown==0{Some(Spell::Summon)}else if distance<=12.5{Some(Spell::Shoot)}else{None}
}
pub(crate) fn summon_action(elapsed:u8,random_choice:bool)->bool{matches!(elapsed,20|23|26)||matches!(elapsed,32|38)&&random_choice}
pub(crate) fn next_summon_cooldown(random:u32)->u16{200+(random%200)as u16}
pub(crate) fn initial_power(vector:[f64;3])->Option<[f64;3]>{
 let n=vector[0].hypot(vector[1]).hypot(vector[2]);
 if !n.is_finite()||n<=1e-9{return None}Some(vector.map(|v|0.1*v/n))
}
pub(crate) fn orb_velocity(old:[f64;3],power:[f64;3])->[f64;3]{std::array::from_fn(|i|(old[i]+power[i])*0.8)}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn cast_windows(){assert_eq!(choose_spell(5.,true,0),None);assert_eq!(choose_spell(5.01,true,0),Some(Spell::Summon));assert_eq!(choose_spell(12.5,true,1),Some(Spell::Shoot));assert_eq!(choose_spell(12.51,true,1),None);assert_eq!(choose_spell(10.,false,0),None);assert_eq!(choose_spell(f64::NAN,true,0),None)}
 #[test]fn original_summon_ticks(){assert_eq!((0..45).filter(|&n|summon_action(n,false)).collect::<Vec<_>>(),vec![20,23,26]);assert_eq!((0..45).filter(|&n|summon_action(n,true)).collect::<Vec<_>>(),vec![20,23,26,32,38]);assert_eq!(next_summon_cooldown(0),200);assert_eq!(next_summon_cooldown(199),399);assert_eq!(Spell::Summon.duration(),45);assert_eq!(Spell::Shoot.duration(),20);assert_eq!(SHOT_ACTION,13);assert_eq!(SUMMON_CAP,4);assert_eq!(SPOT_SPAWN,10);assert_eq!(SPOT_DESPAWN,18)}
 #[test]fn orb_acceleration(){let p=initial_power([3.,4.,0.]).unwrap();assert!((p[0]-0.06).abs()<1e-9);assert!((p[1]-0.08).abs()<1e-9);let mut v=[0.;3];for _ in 0..200{v=orb_velocity(v,p)}assert!((v[0]-0.24).abs()<1e-9);assert!((v[1]-0.32).abs()<1e-9);assert!(initial_power([0.;3]).is_none());assert_eq!((ORB_FORM,ORB_VANISH_AT,ORB_VANISH_LENGTH,ORB_DAMAGE),(20,200,40,6.))}
}
