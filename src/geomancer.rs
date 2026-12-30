//! Geomancer caster state and independent AI. Cast decisions/timing use
//! original source values; each trap feeds the native collision construct API.
use mod_api::*;use crate::{caster_control::Control,geomancer_mechanics as rules,geomancer_construct::Constructs};use std::{collections::HashMap,sync::Mutex};
pub const KIND:&str="dungeons_mobs:geomancer";
const GEAR:[(EquipmentSlot,&str,u8);3]=[(EquipmentSlot::Head,"dungeons_mobs:geomancer_helmet",1),(EquipmentSlot::Chest,"dungeons_mobs:geomancer_chestplate",2),(EquipmentSlot::MainHand,"dungeons_mobs:geomancer_staff",4)];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Saved{age:u16,kind:u8,cooldown:u16,seed:u64}
fn blank()->Saved{Saved{age:0,kind:0,cooldown:0,seed:0}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Age".into(),Tag::Int(s.age.into()));n.insert("Kind".into(),Tag::Int(s.kind.into()));n.insert("Cooldown".into(),Tag::Int(s.cooldown.into()));n.insert("Seed".into(),Tag::Long(s.seed as i64));Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let get=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};Ok(Saved{age:get("Age").clamp(0,35)as u16,kind:get("Kind").clamp(0,2)as u8,cooldown:get("Cooldown").clamp(0,139)as u16,seed:match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>0}})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"geomancer_cast",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct State{s:Saved,control:Control,equip:bool,restore:bool,flags:u8,sync:u8,doors:bool,danger:Option<u32>,danger_check:u8}
#[derive(Default)]pub struct Geomancers{states:Mutex<HashMap<u32,State>>,retaliation:Mutex<HashMap<u32,u32>>}
fn roll(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*s>>32)as u32}
fn packet(s:State)->(u8,i32){(48|s.flags,match s.s.kind{1=>64+i32::from(s.s.age),2=>100+i32::from(s.s.age),_=>0})}
impl Geomancers{
 pub fn join(&self,id:u32,k:&str,loaded:bool){if k==KIND{self.states.lock().unwrap().insert(id,State{s:Saved{seed:id as u64+0xf984,..blank()},control:Default::default(),equip:!loaded,restore:loaded,flags:7,sync:0,doors:false,danger:None,danger_check:(id%5)as u8});}}
 pub fn leave(&self,id:u32,k:&str){if k==KIND{self.states.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();}
 pub fn cancel_native(&self,id:u32)->bool{self.states.lock().unwrap().contains_key(&id)}
 pub fn hurt(&self,id:u32,by:u32){if id!=by&&self.states.lock().unwrap().contains_key(&id){self.retaliation.lock().unwrap().insert(id,by);}}
 pub fn track(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!=KIND{return;}if let(Some(s),Some(p))=(self.states.lock().unwrap().get(&e.entity).copied(),h.player(e.player)){let (mode,age)=packet(s);crate::caster_visual::send(h,p,e.entity,mode,age);}}
 pub fn tick(&self,h:&mut dyn ServerHost,constructs:&Constructs){let list:Vec<_>=self.states.lock().unwrap().iter().map(|(&i,&s)|(i,s)).collect();for(id,mut st)in list{
  let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(pos))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}
  if st.equip{for(slot,item,_)in GEAR{if l.equipment(h,slot).is_none(){if let Some(s)=Identifier::parse(item).ok().and_then(|i|h.item_key(&i)).and_then(|k|ItemStack::new(k,1)){let _=l.set_equipment(h,slot,Some(s));}}}st.equip=false;}
  if !st.doors{let _=m.set_can_open_doors(h,true);st.doors=true;}
  let holder=Holder::Entity(id);if st.restore{if let Ok(s)=SAVE.get(h.attachments(),holder){if s.seed!=0{st.s=s;}}st.restore=false;}
  let previous=st.s;let before=packet(st);st.sync=st.sync.saturating_sub(1);if st.sync==0{st.flags=0;for(slot,item,bit)in GEAR{if l.equipment(h,slot).is_some_and(|i|i.item().id(h)==item){st.flags|=bit;}}}
  if st.control.initialize(h,e,m){
   let by=self.retaliation.lock().unwrap().remove(&id);let target=st.control.update(h,e,m,l,level,pos,false,by);
   if st.s.kind==0{st.s.cooldown=st.s.cooldown.saturating_sub(1);if m.ai_paused(h)!=Some(true){if let Some(t)=target.map(|t|t.entity()){if let Some(p)=t.position(h){
    let d=(p[0]-pos[0]).hypot(p[1]-pos[1]).hypot(p[2]-pos[2]);if rules::can_cast(d,l.has_line_of_sight(h,t)==Some(true),st.s.cooldown)&&m.set_ai_paused(h,true).is_ok(){st.s.age=1;st.s.kind=1+(roll(&mut st.s.seed)%2)as u8;let _=m.stop(h);let _=e.play_sound(h,"dungeons_mobs:entity.geomancer.pre_attack",1.,1.);}
   }}}}
   else{
    st.s.age+=1;let bomb=st.s.kind==2;let cast=if bomb{rules::Cast::Bomb}else{rules::Cast::Wall};
    if let Some(t)=target.map(|t|t.entity()){if let Some(q)=t.position(h){
     let yaw=(-(q[0]-pos[0])).atan2(q[2]-pos[2]).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);
     if st.s.age==rules::action(cast){use rules::Pattern;let _=e.play_sound(h,"dungeons_mobs:entity.geomancer.attack",1.,1.);let p=if bomb{if roll(&mut st.s.seed)%2==0{Pattern::Quad}else{Pattern::Single((roll(&mut st.s.seed)%4)as u8)}}else{match roll(&mut st.s.seed)%3{0=>Pattern::OpenRing((roll(&mut st.s.seed)%4)as u8),1=>Pattern::Line{along_x:roll(&mut st.s.seed)%2==0,positive:roll(&mut st.s.seed)%2==0},_=>Pattern::Random}};for o in rules::offsets(p,||roll(&mut st.s.seed)){let life=rules::life(roll(&mut st.s.seed));let _=constructs.spawn(h,level,e,q,o,bomb,life);}}
    }}
    if st.s.age>=rules::CAST_TICKS||target.is_none(){st.s.age=0;st.s.kind=0;st.s.cooldown=rules::cooldown(roll(&mut st.s.seed));let _=m.set_ai_paused(h,false);}
   }
   let active=st.s.kind!=0;
   // Constructs are higher-priority than ordinary retreat; scan every ten
   // ticks and revalidate the nearest cached pillar before using its position.
   st.danger_check=st.danger_check.saturating_sub(1);
   if !active&&st.danger_check==0{st.danger_check=10;st.danger=level.entities_in(h,pos.map(|v|v-5.),pos.map(|v|v+5.)).unwrap_or_default().into_iter().filter(|&t|t.kind(h).map(|k|k.id(h)).is_some_and(|k|k==crate::geomancer_construct::WALL||k==crate::geomancer_construct::BOMB)).filter_map(|t|t.position(h).map(|q|((q[0]-pos[0]).hypot(q[1]-pos[1]).hypot(q[2]-pos[2]),t.id()))).filter(|(d,_)|*d<5.).min_by(|a,b|a.0.total_cmp(&b.0)).map(|(_,id)|id);}
   let danger=st.danger.and_then(|id|h.entity(id)).and_then(|t|t.position(h)).filter(|q|(q[0]-pos[0]).hypot(q[1]-pos[1]).hypot(q[2]-pos[2])<5.);
   if let Some(q)=danger.filter(|_|!active){st.control.avoid_position(h,e,m,level,pos,q,1.);}else{st.control.ranged_evade(h,e,m,level,pos,target,active,3.,1.2);}
  }
  let(mode,age)=packet(st);let current_phase=if age>=100{2}else if age>=64{1}else{0};let prior_phase=if before.1>=100{2}else if before.1>=64{1}else{0};if mode!=before.0||current_phase!=prior_phase||st.sync==0{crate::caster_visual::broadcast(h,e,mode,age);st.sync=10;}
  if previous!=st.s{let _=SAVE.set(h.attachments(),holder,st.s);}if let Some(s)=self.states.lock().unwrap().get_mut(&id){*s=st;}
 }}
}
#[cfg(test)]mod tests{use super::*;#[test]fn persist(){let s=Saved{age:20,kind:2,cooldown:100,seed:22};assert_eq!(s,decode(&encode(&s).unwrap()).unwrap());}}
