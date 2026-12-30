//! Original 4.0.8-beta Geomancer cast timings and bounded trap patterns.
//! Pure functions keep procedural geometry independent of the Horizon host.
pub(crate) const CAST_TICKS:u16=35;
pub(crate) const WALL_ACTION:u16=15;
pub(crate) const BOMB_ACTION:u16=20;
pub(crate) const RANGE:f64=20.;
pub(crate) const MIN_LIFE:u16=100;
pub(crate) const MAX_LIFE:u16=109;
pub(crate) const BOMB_POWER:f32=3.;
pub(crate) const APPEAR_END:u16=75;
pub(crate) const WALL_RETRACT:u16=40;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) enum Cast{Wall,Bomb}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) enum Pattern{OpenRing(u8),Line{along_x:bool,positive:bool},Random,Quad,Single(u8)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) struct Offset{pub x:i32,pub z:i32,pub facing:u8}
const RING:[(i32,i32);16]=[(-2,0),(-2,1),(-2,2),(-1,2),(0,2),(1,2),(2,2),(2,1),(2,0),(2,-1),(2,-2),(1,-2),(0,-2),(-1,-2),(-2,-2),(-2,-1)];
const OMIT:[[usize;5];4]=[[2,3,4,5,6],[6,7,8,9,10],[10,11,12,13,14],[14,15,0,1,2]];
const QUAD:[(i32,i32);4]=[(-2,0),(2,0),(0,-2),(0,2)];
pub(crate) fn action(c:Cast)->u16{match c{Cast::Wall=>WALL_ACTION,Cast::Bomb=>BOMB_ACTION}}
pub(crate) fn cooldown(random:u32)->u16{100+(random%40)as u16}
pub(crate) fn life(random:u32)->u16{MIN_LIFE+(random%10)as u16}
pub(crate) fn can_cast(distance:f64,los:bool,cooldown:u16)->bool{distance.is_finite()&&distance<=RANGE&&los&&cooldown==0}
/// Fixed cap of 25 candidate positions (the original maximum). Reject any
/// duplicate cell before touching the world: the original construct removes
/// overlapping duplicates during its initial lifetime anyway.
pub(crate) fn offsets(p:Pattern,mut rand:impl FnMut()->u32)->Vec<Offset>{
 let mut out=Vec::with_capacity(25);
 let mut add=|x,z,facing|{if !out.iter().any(|o:&Offset|o.x==x&&o.z==z){out.push(Offset{x,z,facing});}};
 match p{
  Pattern::OpenRing(row)=>for(i,&(x,z))in RING.iter().enumerate(){if !OMIT[(row%4)as usize].contains(&i){add(x,z,(rand()%4)as u8);}},
  Pattern::Line{along_x,positive}=>{let edge=if positive{3}else{-3};for i in -7..7{if along_x{add(i,edge,0)}else{add(edge,i,0)}}},
  Pattern::Random=>for _ in 0..25{let x=(rand()%16)as i32-8;let z=(rand()%16)as i32-8;add(x,z,0);},
  Pattern::Quad=>for(x,z)in QUAD{add(x,z,0)},
  Pattern::Single(i)=>{let(x,z)=QUAD[(i%4)as usize];add(x,z,0)}
 }
 out
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn clocks(){assert_eq!((CAST_TICKS,action(Cast::Wall),action(Cast::Bomb)),(35,15,20));assert_eq!(cooldown(39),139);assert_eq!(cooldown(40),100);assert_eq!(life(9),MAX_LIFE);assert!(can_cast(20.,true,0));assert!(!can_cast(20.001,true,0));assert!(!can_cast(5.,false,0));assert!(!can_cast(5.,true,1));}
 #[test]fn ring_has_open_side(){for row in 0..4{let got=offsets(Pattern::OpenRing(row),||2);assert_eq!(got.len(),11);for i in OMIT[row as usize]{let(x,z)=RING[i];assert!(!got.iter().any(|o|o.x==x&&o.z==z));}assert!(got.iter().all(|o|o.facing==2));}}
 #[test]fn wall_bomb_and_random(){for along_x in [false,true]{for positive in [false,true]{let got=offsets(Pattern::Line{along_x,positive},||0);assert_eq!(got.len(),14);assert!(got.iter().all(|p|if along_x{p.z==if positive{3}else{-3}}else{p.x==if positive{3}else{-3}}));}}assert_eq!(offsets(Pattern::Quad,||0).len(),4);assert_eq!(offsets(Pattern::Single(2),||0)[0],Offset{x:0,z:-2,facing:0});assert_eq!(offsets(Pattern::Random,||3).len(),1);}
}
