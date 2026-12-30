//! Windcaller original action windows, flight steering and projectile motion.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]pub(crate) enum Cast{Lift,Blast}
pub(crate) const LIFT_LENGTH:u16=25;
pub(crate) const LIFT_ACTION:u16=10;
pub(crate) const BLAST_LENGTH:u16=32;
pub(crate) const BLAST_ACTION:u16=12;
pub(crate) const LIFT_TORNADO_LIFE:u16=36;
pub(crate) const BLAST_TORNADO_LIFE:u16=14;
pub(crate) const PROJECTILE_LIFE:u16=11;
pub(crate) const LIFT_IMPULSE:f64=1.5;
pub(crate) const BLAST_KNOCKBACK:f64=2.;
pub(crate) fn length(c:Cast)->u16{match c{Cast::Lift=>LIFT_LENGTH,Cast::Blast=>BLAST_LENGTH}}
pub(crate) fn action(c:Cast)->u16{match c{Cast::Lift=>LIFT_ACTION,Cast::Blast=>BLAST_ACTION}}
pub(crate) fn blast(distance:f64,ground:bool,los:bool,near:bool,roll:u32,air_roll:u32)->bool{distance.is_finite()&&los&&!near&&roll%5==0&&(distance<=4.||!ground&&distance<7.5&&air_roll%10==0)}
pub(crate) fn lift(distance:f64,ground:bool,los:bool,near:bool,roll:u32)->bool{distance.is_finite()&&ground&&los&&!near&&roll%30==0&&distance<=16.&&distance>3.}
pub(crate) fn flight(from:[f64;3],to:[f64;3],ground:bool,drop:bool)->Option<[f64;3]>{let d=[to[0]-from[0],to[1]-from[1],to[2]-from[2]];let n=d[0].hypot(d[1]).hypot(d[2]);if !n.is_finite()||n<=4.||!((!ground&&drop)||d[1]>4.||d[1]>2.||n>10.){return None;}let vertical=if from[1]<to[1]+4.{0.05}else{-0.01};Some([d[0]/n*0.2*1.5,(d[1]/n*0.2+vertical)*1.5,d[2]/n*0.2*1.5])}
pub(crate) fn blast_power(from:[f64;3],to:[f64;3])->Option<[f64;3]>{let x=to[0]-from[0];let z=to[2]-from[2];let len=x.hypot(z);(len>1e-8&&len.is_finite()).then_some([x/len*0.1,0.,z/len*0.1])}
pub(crate) fn next_projectile(v:[f64;3],power:[f64;3])->[f64;3]{std::array::from_fn(|i|(v[i]+power[i])*1.1)}
pub(crate) fn tornado_life(is_blast:bool)->u16{if is_blast{BLAST_TORNADO_LIFE}else{LIFT_TORNADO_LIFE}}
pub(crate) fn tornado_impulse(is_blast:bool,age:u16)->bool{!is_blast&&age==15}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn source_windows(){assert_eq!((length(Cast::Lift),action(Cast::Lift),length(Cast::Blast),action(Cast::Blast)),(25,10,32,12));assert!(lift(16.,true,true,false,0));assert!(!lift(3.,true,true,false,0));assert!(!lift(10.,false,true,false,0));assert!(blast(4.,true,true,false,0,1));assert!(blast(7.49,false,true,false,0,0));assert!(!blast(7.5,false,true,false,0,0));assert!(!blast(4.,true,true,true,0,0));assert_eq!((tornado_life(false),tornado_life(true),PROJECTILE_LIFE),(36,14,11));assert!(tornado_impulse(false,15));assert!(!tornado_impulse(true,15));assert!(!tornado_impulse(false,16));}
 #[test]fn flight_and_acceleration(){assert!(flight([0.;3],[4.,0.,0.],true,false).is_none());let v=flight([0.;3],[12.,0.,0.],true,false).unwrap();assert!((v[0]-0.3).abs()<1e-10);assert!((v[1]-0.075).abs()<1e-10);let p=blast_power([0.;3],[2.,20.,0.]).unwrap();assert_eq!(p,[0.1,0.,0.]);let v=next_projectile([0.;3],p);assert!((v[0]-0.11).abs()<1e-10);}
}
