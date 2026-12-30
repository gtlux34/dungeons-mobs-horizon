//! Windcaller caster state and independent AI. Cast decisions/timing use
//! original source values; temporary wind entities carry gameplay.
use mod_api::*;use crate::{caster_control::Control,windcaller_mechanics as rules,windcaller_aux::Winds};use std::{collections::HashMap,sync::Mutex};
pub const KIND:&str="dungeons_mobs:windcaller";
const GEAR:[(EquipmentSlot,&str,u8);3]=[(EquipmentSlot::Head,"dungeons_mobs:windcaller_helmet",1),(EquipmentSlot::Chest,"dungeons_mobs:windcaller_chestplate",2),(EquipmentSlot::MainHand,"dungeons_mobs:windcaller_staff",4)];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Saved{age:u16,kind:u8,seed:u64}
fn blank()->Saved{Saved{age:0,kind:0,seed:0}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Age".into(),Tag::Int(s.age.into()));n.insert("Kind".into(),Tag::Int(s.kind.into()));n.insert("Seed".into(),Tag::Long(s.seed as i64));Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let get=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};Ok(Saved{age:get("Age").clamp(0,32)as u16,kind:get("Kind").clamp(0,2)as u8,seed:match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>0}})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"windcaller_cast",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct State{s:Saved,control:Control,equip:bool,restore:bool,flags:u8,sync:u8,doors:bool,sound:u8}
#[derive(Default)]pub struct Windcallers{states:Mutex<HashMap<u32,State>>,retaliation:Mutex<HashMap<u32,u32>>}
fn roll(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*s>>32)as u32}
fn packet(s:State)->(u8,i32){(56|s.flags,match s.s.kind{1=>64+i32::from(s.s.age),2=>100+i32::from(s.s.age),_=>0})}
impl Windcallers{
 pub fn join(&self,id:u32,k:&str,loaded:bool){if k==KIND{self.states.lock().unwrap().insert(id,State{s:Saved{seed:id as u64+0xf984,..blank()},control:Default::default(),equip:!loaded,restore:loaded,flags:7,sync:0,doors:false,sound:0});}}
 pub fn leave(&self,id:u32,k:&str){if k==KIND{self.states.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();}
 pub fn cancel_native(&self,id:u32)->bool{self.states.lock().unwrap().contains_key(&id)}
 pub fn hurt(&self,id:u32,by:u32){if id!=by&&self.states.lock().unwrap().contains_key(&id){self.retaliation.lock().unwrap().insert(id,by);}}
 pub fn track(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!=KIND{return;}if let(Some(s),Some(p))=(self.states.lock().unwrap().get(&e.entity).copied(),h.player(e.player)){let (mode,age)=packet(s);crate::caster_visual::send(h,p,e.entity,mode,age);}}
 pub fn tick(&self,h:&mut dyn ServerHost,winds:&Winds){let list:Vec<_>=self.states.lock().unwrap().iter().map(|(&i,&s)|(i,s)).collect();for(id,mut st)in list{
  let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(pos))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}
  if st.equip{for(slot,item,_)in GEAR{if l.equipment(h,slot).is_none(){if let Some(s)=Identifier::parse(item).ok().and_then(|i|h.item_key(&i)).and_then(|k|ItemStack::new(k,1)){let _=l.set_equipment(h,slot,Some(s));}}}st.equip=false;}
  if !st.doors{let _=m.set_can_open_doors(h,true);st.doors=true;}
  let holder=Holder::Entity(id);if st.restore{if let Ok(s)=SAVE.get(h.attachments(),holder){if s.seed!=0{st.s=s;}}st.restore=false;}
  let previous=st.s;let before=packet(st);st.sync=st.sync.saturating_sub(1);if st.sync==0{st.flags=0;for(slot,item,bit)in GEAR{if l.equipment(h,slot).is_some_and(|i|i.item().id(h)==item){st.flags|=bit;}}}
  if st.control.initialize(h,e,m){
   let by=self.retaliation.lock().unwrap().remove(&id);let target=st.control.update(h,e,m,l,level,pos,false,by);
   if st.s.kind==0&&m.ai_paused(h)!=Some(true){
    if let Some(t)=target.map(|x|x.entity()){if let Some(q)=t.position(h){
     let d=(q[0]-pos[0]).hypot(q[1]-pos[1]).hypot(q[2]-pos[2]);let ground=t.on_ground(h)==Some(true);let los=l.has_line_of_sight(h,t)==Some(true);
     // Cheap source probability before querying the tornado index.
     let b=rules::blast(d,ground,los,false,roll(&mut st.s.seed),roll(&mut st.s.seed));
     let a=!b&&rules::lift(d,ground,los,false,roll(&mut st.s.seed));
     if (a||b)&&!winds.nearby(h,q)&&m.set_ai_paused(h,true).is_ok(){st.s.age=1;st.s.kind=if b{2}else{1};let _=m.stop(h);let _=e.play_sound(h,if b{"dungeons_mobs:entity.windcaller.blast_vocal"}else{"dungeons_mobs:entity.windcaller.lift_vocal"},1.,1.);}
    }}
   }else if st.s.kind!=0{
    st.s.age+=1;let blast=st.s.kind==2;let cast=if blast{rules::Cast::Blast}else{rules::Cast::Lift};
    if let Some(t)=target.map(|t|t.entity()){if let Some(q)=t.position(h){let yaw=(-(q[0]-pos[0])).atan2(q[2]-pos[2]).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);}if st.s.age==rules::action(cast){let _=winds.spawn(h,level,e,t,blast);}}
    if st.s.age>=rules::length(cast)||target.is_none(){st.s.age=0;st.s.kind=0;let _=m.set_ai_paused(h,false);}
   }
   // Source aerial steering: no teleport. Normal engine collision still
   // resolves the velocity, and the fall hook removes damage like the original.
   let grounded=e.on_ground(h)==Some(true);let mut flying=false;
   if let Some(q)=target.and_then(|t|t.entity().position(h)){
    let b=pos.map(|v|v.floor()as i32);let drop=!grounded&&(0..4).all(|i|level.block_state(h,[b[0],b[1]-i,b[2]]).is_some_and(|s|h.block_states().replaceable(s)==Some(true)));
    if let Some(v)=rules::flight(pos,q,grounded,drop){let _=m.stop(h);let _=e.set_velocity(h,v);let _=e.move_self(h,v);flying=true;}
   }
   if !flying{if !grounded{if let Some(v)=e.velocity(h){if v[1]<0.{let _=e.set_velocity(h,[v[0],v[1]*0.5,v[2]]);}}}
    if st.s.kind==0{if let Some(t)=target.map(|t|t.entity()){if t.kind(h).map(|k|k.id(h)).as_deref()==Some("minecraft:iron_golem"){st.control.ranged_evade(h,e,m,level,pos,target,false,5.,1.2);}else{st.control.navigate(h,m,level,pos,target,false,false,Some(6.));}}else{st.control.navigate(h,m,level,pos,None,false,false,Some(6.));}}
   }
   st.sound=st.sound.saturating_add(1);if st.sound>=40{st.sound=0;let _=e.play_sound(h,"dungeons_mobs:entity.windcaller.fly_loop",0.75,1.);}
  }
  let(mode,age)=packet(st);let current_phase=if age>=100{2}else if age>=64{1}else{0};let prior_phase=if before.1>=100{2}else if before.1>=64{1}else{0};if mode!=before.0||current_phase!=prior_phase||st.sync==0{crate::caster_visual::broadcast(h,e,mode,age);st.sync=10;}
  if previous!=st.s{let _=SAVE.set(h.attachments(),holder,st.s);}if let Some(s)=self.states.lock().unwrap().get_mut(&id){*s=st;}
 }}
}
#[cfg(test)]mod tests{use super::*;#[test]fn persist(){let s=Saved{age:20,kind:2,seed:22};assert_eq!(s,decode(&encode(&s).unwrap()).unwrap());}}
