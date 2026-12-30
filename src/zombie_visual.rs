//! Visual only: original vanilla zombie arms use native aggression and swing.
//! The current Horizon living render state does not expose those two values.
//! Sync only the two custom zombie kinds, with bounded staggered state checks.
//! No entity queries in the renderer and no gameplay/AI changes.
use mod_api::*;
use std::{collections::HashMap,sync::Mutex};
pub const PASSIVE:u8=187;pub const AGGRESSIVE:u8=192;pub const SWING:u8=193;
const SWING_TICKS:u32=6;const REFRESH:u32=20;
#[derive(Default,Clone,Copy)]
struct State{aggressive:bool,swing:Option<u32>,last_mode:u8,last_sent:u32}
#[derive(Default)]
struct Cache{tick:u32,states:HashMap<u32,State>}
#[derive(Default)]
pub struct Visuals(Mutex<Cache>);
fn kind(k:&str)->bool{matches!(k,crate::JUNGLE|crate::FROZEN)}
fn mode(s:State,now:u32)->(u8,u32){if let Some(start)=s.swing{let age=now.wrapping_sub(start);if age<SWING_TICKS{return(SWING,age);}}(if s.aggressive{AGGRESSIVE}else{PASSIVE},3)}
impl Visuals{
 pub fn join(&self,id:u32,k:&str){if kind(k){self.0.lock().unwrap().states.insert(id,State::default());}}
 pub fn leave(&self,id:u32){self.0.lock().unwrap().states.remove(&id);}
 pub fn clear(&self){*self.0.lock().unwrap()=Cache::default();}
 pub fn track(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if !kind(e.kind){return;}let (m,a)={let c=self.0.lock().unwrap();mode(c.states.get(&e.entity).copied().unwrap_or_default(),c.tick)};if let Some(p)=h.player(e.player){crate::caster_visual::send(h,p,e.entity,m,a as i32);}}
 pub fn swing(&self,h:&mut dyn ServerHost,e:EntityRef){let mut c=self.0.lock().unwrap();let now=c.tick;if let Some(s)=c.states.get_mut(&e.id()){s.swing=Some(now);s.last_mode=SWING;s.last_sent=now;drop(c);crate::caster_visual::broadcast(h,e,SWING,0);}}
 pub fn tick(&self,h:&mut dyn ServerHost){
  let mut c=self.0.lock().unwrap();c.tick=c.tick.wrapping_add(1);let now=c.tick;let mut updates=Vec::new();
  for (&id,s) in c.states.iter_mut(){
   let phase=s.swing.map(|start|now.wrapping_sub(start));if phase.is_some_and(|age|age<SWING_TICKS){continue;}s.swing=None;
   if (now&3)!=(id&3)&&s.last_mode!=SWING{continue;}
   let Some(e)=h.entity(id)else{continue;};let Some(aggressive)=h.mob(e).and_then(|m|m.is_aggressive(h))else{continue;};s.aggressive=aggressive;
   let (m,_)=mode(*s,now);let changed=m!=s.last_mode;
   if changed||now.wrapping_sub(s.last_sent)>=REFRESH{
    let initial=s.last_mode==0||s.last_mode==SWING;s.last_mode=m;s.last_sent=now;updates.push((e,m,if changed&&!initial{0}else{3}));
   }
  }
  drop(c);for(e,m,a)in updates{crate::caster_visual::broadcast(h,e,m,a);}
 }
}
// Original 1.19.2 AnimationUtils zombie-arm equations, sampled using the
// confirmed source swing event. State changes blend the rest stance briefly.
pub fn arms(phase:Option<(u8,f32)>,age:f32)->[[f32;3];2]{
 use std::f32::consts::PI;
 let(m,t)=phase.unwrap_or((PASSIVE,3.));let ramp=(t/2.).clamp(0.,1.);
 let low=-PI/2.25;let high=-PI/1.5;
 let base=match m{AGGRESSIVE=>low+(high-low)*ramp,PASSIVE=>high+(low-high)*ramp,SWING=>high,_=>low};
 let progress=if m==SWING{(t/SWING_TICKS as f32).clamp(0.,1.)}else{0.};
 let sin=(progress*PI).sin();let eased=((1.-(1.-progress)*(1.-progress))*PI).sin();
 let pitch=base+sin*1.2-eased*0.4;let yaw=0.1-sin*0.6;let bob=(age*0.067).sin()*0.05;let roll=(age*0.09).cos()*0.05+0.05;
 [[pitch+bob,-yaw,roll],[pitch-bob,yaw,-roll]]
}
#[cfg(test)]mod tests{use super::*;#[test]fn source_stances_and_symmetric_swing(){let rest=arms(Some((PASSIVE,3.)),0.);let aggro=arms(Some((AGGRESSIVE,3.)),0.);assert!((rest[0][0]+std::f32::consts::PI/2.25).abs()<1e-5);assert!((aggro[0][0]+std::f32::consts::PI/1.5).abs()<1e-5);let middle=arms(Some((SWING,3.)),0.);assert!(middle[0][0]>aggro[0][0]+0.8);assert_eq!(middle[0][1],-middle[1][1]);assert!((arms(Some((SWING,6.)),0.)[0][0]-aggro[0][0]).abs()<1e-5);}}