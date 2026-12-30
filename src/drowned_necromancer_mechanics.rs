//! Source-derived Drowned Necromancer 4.0.8-beta clocks and aquatic rules.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]pub enum Medium{Land,Rain,Water}
impl Medium{pub fn from_state(water:bool,rain:bool)->Self{if water{Self::Water}else if rain{Self::Rain}else{Self::Land}}}
pub const LAND_SHOOT_LENGTH:u16=20;
pub const LAND_SHOOT_ACTION:u16=13;
pub const SUMMON_LENGTH:u16=45;
pub const WATER_SUMMON_ACTION:u16=22;
pub const SUMMON_CAP:u8=4;
pub const WET_SHOOT_LENGTH:u16=40;
pub const RAIN_SHOOT_ACTIONS:[u16;4]=[17,20,23,26];
pub const WATER_SHOOT_ACTIONS:[u16;6]=[17,19,21,23,25,27];
pub const WATER_SHOOT_COOLDOWN:u16=20;
pub const STORM_CAST_LENGTH:u16=45;
pub const STORM_CAST_FIRST:u16=15;
pub const STORM_CAST_LAST:u16=35;
pub const STORM_HIT_FIRST:u16=80;
pub const STORM_HIT_LAST:u16=90;
pub const STORM_LIFETIME:u16=500;
pub const STORM_DAMAGE:f32=20.;
pub const STORM_SIZE:[f32;2]=[2.,32.];
pub const ORB_INERTIA:f64=0.8;
pub const ORB_DAMAGE:f32=8.;
pub const OWNERLESS_ORB_DAMAGE:f32=6.;
pub const ORB_SIZE:f32=0.5;
pub fn land_summon(age:u16,coin:bool)->bool{matches!(age,20|23|26)||(matches!(age,32|38)&&coin)}
pub fn water_summon(age:u16)->u8{if age==WATER_SUMMON_ACTION{6}else{0}}
pub fn can_shoot(medium:Medium,distance:f64,los:bool)->bool{distance.is_finite()&&los&&distance<=match medium{Medium::Land|Medium::Rain=>12.5,Medium::Water=>14.}}
pub fn can_storm(medium:Medium,distance:f64,los:bool)->bool{los&&distance.is_finite()&&match medium{Medium::Land=>false,Medium::Rain=>distance<=13.,Medium::Water=>distance<=15.}}
pub fn storm_cast(medium:Medium,age:u16,coin:bool)->bool{(STORM_CAST_FIRST..=STORM_CAST_LAST).contains(&age)&&match medium{Medium::Land=>false,Medium::Rain=>coin,Medium::Water=>true}}
pub fn storm_range(medium:Medium)->i32{if medium==Medium::Water{20}else{15}}
pub fn summon_cooldown(medium:Medium,r:u32)->u16{200+(r%if medium==Medium::Water{250}else{200})as u16}
pub fn storm_cooldown(r:u32)->u16{100+(r%300)as u16}
pub fn storm_hits(age:u16)->bool{(STORM_HIT_FIRST..=STORM_HIT_LAST).contains(&age)}
pub fn orb_power(delta:[f64;3])->[f64;3]{let d=delta[0].hypot(delta[1]).hypot(delta[2]);if d<1e-9||!d.is_finite(){[0.;3]}else{delta.map(|x|x/d*0.1)}}
pub fn orb_velocity(v:[f64;3],p:[f64;3])->[f64;3]{std::array::from_fn(|i|(v[i]+p[i])*ORB_INERTIA)}
#[cfg(test)]mod tests{use super::*;
 #[test]fn clocks(){assert_eq!((LAND_SHOOT_LENGTH,LAND_SHOOT_ACTION,SUMMON_LENGTH,WATER_SUMMON_ACTION,WET_SHOOT_LENGTH),(20,13,45,22,40));assert_eq!(RAIN_SHOOT_ACTIONS,[17,20,23,26]);assert_eq!(WATER_SHOOT_ACTIONS,[17,19,21,23,25,27]);assert_eq!(WATER_SHOOT_COOLDOWN,20);assert_eq!(water_summon(22),6);assert!(land_summon(20,false));assert!(!land_summon(32,false));assert!(land_summon(32,true));assert_eq!(summon_cooldown(Medium::Land,199),399);assert_eq!(summon_cooldown(Medium::Water,249),449);assert_eq!(storm_cooldown(299),399);}
 #[test]fn water_and_rain(){assert_eq!(Medium::from_state(true,true),Medium::Water);assert_eq!(Medium::from_state(false,true),Medium::Rain);assert!(!can_storm(Medium::Land,1.,true));assert!(can_storm(Medium::Rain,13.,true));assert!(!can_storm(Medium::Rain,14.,true));assert!(can_storm(Medium::Water,15.,true));assert_eq!(storm_range(Medium::Water),20);assert!(can_shoot(Medium::Water,14.,true));assert!(!can_shoot(Medium::Rain,14.,true));assert_eq!(storm_range(Medium::Rain),15);assert!(!storm_cast(Medium::Rain,15,false));assert!(storm_cast(Medium::Water,35,false));assert!(!storm_cast(Medium::Water,36,true));}
 #[test]fn hit_and_inertia(){assert!(!storm_hits(79));assert!(storm_hits(80));assert!(storm_hits(90));assert!(!storm_hits(91));assert_eq!((STORM_LIFETIME,STORM_DAMAGE,STORM_SIZE),(500,20.,[2.,32.]));let p=orb_power([0.,0.,4.]);assert_eq!(p,[0.,0.,0.1]);let mut v=[0.;3];for _ in 0..100{v=orb_velocity(v,p);}assert!((v[2]-0.4).abs()<1e-8);}
}
