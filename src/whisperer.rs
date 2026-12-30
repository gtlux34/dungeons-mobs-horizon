//! Whisperer and Wavewhisperer share source spell timing, target selection,
//! terrain-safe summons, and the original 11-vine ring with one open side.
use mod_api::*;
use crate::{caster_control::Control,quick_vine::{Vines,Flavor,Settings},traps::{Traps,Variant}};
use std::{collections::HashMap,sync::Mutex};
pub const KIND:&str="dungeons_mobs:whisperer";pub const WAVE:&str="dungeons_mobs:wavewhisperer";
pub fn is_kind(k:&str)->bool{matches!(k,KIND|WAVE)}
const RING:[(i32,i32);16]=[(-2,0),(-2,1),(-2,2),(-1,2),(0,2),(1,2),(2,2),(2,1),(2,0),(2,-1),(2,-2),(1,-2),(0,-2),(-1,-2),(-2,-2),(-2,-1)];
const ROWS:[[usize;5];4]=[[2,3,4,5,6],[6,7,8,9,10],[10,11,12,13,14],[14,15,0,1,2]];
fn ring(row:usize)->impl Iterator<Item=(i32,i32)>{RING.into_iter().enumerate().filter(move|(i,_)|!ROWS[row%4].contains(i)).map(|(_,p)|p)}
fn length(height:f64,roll:u32,poison:bool)->u8{(((height+3.+f64::from(roll%6))*16.).round()/22.).floor().clamp(if poison{2.}else{1.},26.)as u8}
fn duration(stage:u8)->u16{match stage{1=>30,2=>65,3=>70,4=>40,_=>0}}
#[derive(Clone,Copy,Debug,PartialEq)]struct Saved{stage:u8,age:u16,grapple:u16,poison:u16,quick:u16,seed:u64,yaw:f32}
fn blank()->Saved{Saved{stage:0,age:0,grapple:0,poison:0,quick:0,seed:0,yaw:0.}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();for(k,v)in[("Stage",u16::from(s.stage)),("Age",s.age),("GrappleCooldown",s.grapple),("PoisonCooldown",s.poison),("QuickCooldown",s.quick)]{n.insert(k.into(),Tag::Int(v.into()));}n.insert("Seed".into(),Tag::Long(s.seed as i64));n.insert("Yaw".into(),Tag::Float(s.yaw.to_bits()));Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let i=|k:&str,m:i32|match n.get(&k.into()){Some(Tag::Int(v))=>v.clamp(&0,&m).to_owned()as u16,_=>0};let yaw=match n.get(&"Yaw".into()){Some(Tag::Float(v))=>f32::from_bits(*v),_=>0.};Ok(Saved{stage:i("Stage",4)as u8,age:i("Age",70),grapple:i("GrappleCooldown",600),poison:i("PoisonCooldown",500),quick:i("QuickCooldown",200),seed:match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>0},yaw:if yaw.is_finite(){yaw}else{0.}})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"whisperer_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct State{s:Saved,control:Control,wave:bool,restore:bool,sync:u8}
#[derive(Default)]pub struct Whisperers{states:Mutex<HashMap<u32,State>>,retaliation:Mutex<HashMap<u32,u32>>}
fn roll(seed:&mut u64)->u32{*seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*seed>>32)as u32}
fn packet(s:State)->(u8,i32){(112|s.s.stage,i32::from(s.s.age))}
fn dist(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn ground(h:&dyn ServerHost,l:LevelRef,p:[f64;3],x:i32,z:i32)->Option<[f64;3]>{
 let a=p.map(|v|v.floor()as i32);let x=a[0]+x;let z=a[2]+z;
 for y in (a[1]-64..=a[1]).rev(){let cell=[x,y,z];if !l.is_loaded(h,cell){return None;}if l.block_face_sturdy(h,[x,y-1,z],BlockFace::Up,SupportType::Full)!=Some(true){continue;}
 let state=l.block_state(h,cell)?;if h.block_states().replaceable(state)==Some(true)||l.fluid_state(h,cell).is_some_and(|f|!f.is_empty()){return Some([f64::from(x),f64::from(y),f64::from(z)]);}return None;
 }None
}
fn freeze(h:&mut dyn ServerHost,e:EntityRef,m:MobRef,wet:bool){let _=m.stop(h);if let Some(v)=e.velocity(h){let _=e.set_velocity(h,[0.,if wet{v[1]*0.2}else{v[1]},0.]);}}
fn sound(h:&mut dyn ServerHost,e:EntityRef,name:&str,volume:f32){let _=e.play_sound(h,&format!("dungeons_mobs:entity.{name}"),volume,1.);}
fn swim(h:&mut dyn ServerHost,e:EntityRef,p:[f64;3],q:[f64;3]){let d=dist(p,q);if d<1e-6{return;}let v=e.velocity(h).unwrap_or([0.;3]);let next=std::array::from_fn(|i|(v[i]*0.8+(q[i]-p[i])/d*0.06).clamp(-0.24,0.24));let _=e.set_velocity(h,next);}
fn find_water(h:&dyn ServerHost,l:LevelRef,p:[f64;3])->Option<[f64;3]>{let a=p.map(|v|v.floor()as i32);for r in [1i32,3,5,8]{for(dx,dz)in [(r,0),(-r,0),(0,r),(0,-r),(r,r),(-r,r),(r,-r),(-r,-r)]{for dy in [0,-1,-2,1]{let c=[a[0]+dx,a[1]+dy,a[2]+dz];if l.is_loaded(h,c)&&l.fluid_state(h,c).is_some_and(|f|matches!(f.fluid.id(h).as_str(),"minecraft:water"|"minecraft:flowing_water")){return Some(c.map(|v|f64::from(v)+0.5));}}}}None}
impl Whisperers{
 pub fn join(&self,id:u32,k:&str,loaded:bool){if is_kind(k){self.states.lock().unwrap().insert(id,State{s:Saved{seed:u64::from(id)+0x41ca,..blank()},control:Default::default(),wave:k==WAVE,restore:loaded,sync:0});}}
 pub fn leave(&self,id:u32,k:&str){if is_kind(k){self.states.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();}
 pub fn managed(&self,id:u32)->bool{self.states.lock().unwrap().contains_key(&id)}
 pub fn hurt(&self,id:u32,attacker:u32){if self.managed(id)&&id!=attacker&&attacker>0{self.retaliation.lock().unwrap().insert(id,attacker);}}
 pub fn track(&self,h:&mut dyn ServerHost,ev:&PlayerStartTrackingEvent){if !is_kind(ev.kind){return;}let s=self.states.lock().unwrap().get(&ev.entity).copied();if let(Some(s),Some(p))=(s,h.player(ev.player)){let(m,a)=packet(s);crate::caster_visual::send(h,p,ev.entity,m,a);}}
 fn vine(h:&mut dyn ServerHost,l:LevelRef,vines:&Vines,base:[f64;3],offset:(i32,i32),f:Flavor,seed:&mut u64,target:Option<EntityRef>){
  let Some(p)=ground(h,l,base,offset.0,offset.1)else{return;};let len=length(base[1]-p[1],roll(seed),f.poison());let stay=if f.poison(){300+(roll(seed)%50)as u16}else{100+(roll(seed)%20)as u16};
  if let Some(e)=vines.spawn_flavor(h,l,p,f,Settings{length:len,stay,vanish:true,always:true,retract:false}){if let Some(t)=target{vines.set_initial_target(h,e,t);}}
 }
 pub fn tick(&self,h:&mut dyn ServerHost,vines:&Vines,traps:&Traps){
  let states:Vec<_>=self.states.lock().unwrap().iter().map(|(&id,&s)|(id,s)).collect();
  for(id,mut st)in states{let Some(e)=h.entity(id)else{continue;};let(Some(m),Some(l),Some(level),Some(p))=(h.mob(e),h.living(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}
   let holder=Holder::Entity(id);if st.restore{if let Ok(s)=SAVE.get(h.attachments(),holder){if s.seed!=0{st.s=s;}}st.restore=false;}let before=st.s;let mode_before=packet(st).0;st.sync=st.sync.saturating_sub(1);
   let wet=e.is_in_water(h)==Some(true);if st.wave&&wet&&e.air_supply(h).is_some_and(|v|v<250){let _=e.set_air_supply(h,300);}
   if st.wave&&!wet&&roll(&mut st.s.seed)%200==0{let _=e.hurt(h,"minecraft:out_of_world",1000.,None,None);continue;}
   if st.control.initialize(h,e,m){
    let by=self.retaliation.lock().unwrap().remove(&id).filter(|&id|h.entity(id).is_some_and(|t|!crate::area_damage::plant(h,t)));
    let target=st.control.update(h,e,m,l,level,p,false,by);let t=target.map(|t|t.entity());let q=t.and_then(|t|t.position(h));let d=q.map_or(f64::INFINITY,|q|dist(p,q));let sight=target.is_some_and(|t|l.has_line_of_sight(h,t.entity())==Some(true));let can=!st.wave||wet;
    st.s.grapple=st.s.grapple.saturating_sub(1);st.s.poison=st.s.poison.saturating_sub(1);st.s.quick=st.s.quick.saturating_sub(1);
    if let Some(q)=q{st.s.yaw=(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32;let _=e.set_rotation(h,st.s.yaw,0.);}
    if st.s.stage==0{
     let stage=if can&&sight&&d<=3.&&roll(&mut st.s.seed)%20==0{1}else if can&&sight&&d<=15.&&st.s.grapple==0{2}else if can&&sight&&d<=12.5&&st.s.poison==0{3}else if can&&sight&&d<=15.&&st.s.quick==0{4}else{0};
     if stage!=0{st.s.stage=stage;st.s.age=0;freeze(h,e,m,st.wave&&wet);sound(h,e,match stage{1=>"whisperer.attack_foley",2=>"whisperer.grapple_foley",3 if st.wave=>"wavewhisperer.summon_pa_foley",3=>"whisperer.summon_pqv_foley",_=>"whisperer.summon_qgv_foley"},1.);}
     else if st.wave&&!wet{if st.s.seed%10==0{if let Some(w)=find_water(h,level,p){let _=m.move_to(h,w,1.25);}}let _=roll(&mut st.s.seed);}
     else if st.wave&&wet{if let Some(q)=q{let _=m.stop(h);if d>7.{swim(h,e,p,q);}else if d<4.{swim(h,e,p,std::array::from_fn(|i|2.*p[i]-q[i]));}else if let Some(v)=e.velocity(h){let _=e.set_velocity(h,v.map(|v|v*0.7));}}}
     else if d<4.{if let Some(q)=q{st.control.avoid_position(h,e,m,level,p,q,1.);}}
     else{st.control.navigate(h,m,level,p,target,false,false,Some(7.));}
    }else{
     freeze(h,e,m,st.wave&&wet);st.s.age+=1;let a=st.s.age;let stage=st.s.stage;
     match stage{
      1=>{if a==7{sound(h,e,if st.wave{"wavewhisperer.attack"}else{"whisperer.attack_vocal"},1.25);}if a==(if st.wave{14}else{12}){if let Some(t)=t.filter(|_|d<3.5){let _=t.hurt(h,"minecraft:mob_attack",6.,Some(e),Some(e));}}},
      2=>{if a==30{sound(h,e,if st.wave{"wavewhisperer.grapple"}else{"whisperer.grapple_vocal"},1.25);}if a==(if st.wave{45}else{42}){if let Some(q)=q{if let Some(at)=ground(h,level,q,0,0){let _=traps.spawn(h,level,at,e,if st.wave{Variant::Kelp}else{Variant::Vine});}}}},
      3=>{if a==12{sound(h,e,if st.wave{"wavewhisperer.summon_pa_vocal"}else{"whisperer.summon_pqv_vocal"},1.25);}if matches!(a,17|40)&&t.is_some(){let o=[(3,0),(-3,0),(0,3),(0,-3)][(roll(&mut st.s.seed)%4)as usize];Self::vine(h,level,vines,p,o,if st.wave{Flavor::Anemone}else{Flavor::Poison},&mut st.s.seed,t);}},
      4=>{if a==5{sound(h,e,if st.wave{"wavewhisperer.summon_qgk"}else{"whisperer.summon_qgv_vocal"},1.25);}if a==20{if let Some(q)=q{let row=(roll(&mut st.s.seed)%4)as usize;for o in ring(row){Self::vine(h,level,vines,q,o,if st.wave{Flavor::Kelp}else{Flavor::Quick},&mut st.s.seed,None);}}}},_=>{}
     }
     if a>=duration(stage){match stage{2=>st.s.grapple=200+(roll(&mut st.s.seed)%400)as u16,3=>st.s.poison=350+(roll(&mut st.s.seed)%150)as u16,4=>st.s.quick=150+(roll(&mut st.s.seed)%50)as u16,_=>{}}st.s.stage=0;st.s.age=0;}
    }
   }
   let(mode,age)=packet(st);if mode!=mode_before||st.sync==0{crate::caster_visual::broadcast(h,e,mode,age);st.sync=10;}if before!=st.s{let _=SAVE.set(h.attachments(),holder,st.s);}if let Some(v)=self.states.lock().unwrap().get_mut(&id){*v=st;}
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn source_ring(){for row in 0..4{let v:Vec<_>=ring(row).collect();assert_eq!(v.len(),11);assert!(!v.contains(&RING[ROWS[row][2]]));}assert_eq!([1,2,3,4].map(duration),[30,65,70,40]);assert_eq!(length(0.,0,false),2);assert_eq!(length(0.,5,true),5);}#[test]fn save(){let s=Saved{stage:3,age:40,poison:500,grapple:3,quick:20,seed:2,yaw:50.};assert_eq!(decode(&encode(&s).unwrap()).unwrap(),s);}}
