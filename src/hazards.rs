//! Native general-entity hazards, neither ticking zombie placeholders nor block mutations.
use mod_api::*;
use std::{collections::HashMap,sync::Mutex};
pub const MINE:&str="dungeons_mobs:redstone_mine";
pub const FIRE:&str="dungeons_mobs:wraith_fire";
const MINE_LIFE:i32=250;
const FIRE_LIFE:i32=82;
#[derive(Clone,Copy)]
struct Clock{age:i32,owner:Option<u128>,visual:Option<u128>}
fn default_clock()->Clock{Clock{age:0,owner:None,visual:None}}
fn encode(c:&Clock)->Result<Compound,AttachmentError>{
 let mut n=Compound::new();n.insert("Age".into(),Tag::Int(c.age));
 if let Some(u)=c.owner{n.insert("Owner".into(),Tag::String(format!("{u:032x}").as_str().into()));}if let Some(u)=c.visual{n.insert("Visual".into(),Tag::String(format!("{u:032x}").as_str().into()));}Ok(n)
}
fn decode(n:&Compound)->Result<Clock,AttachmentError>{
 let age=match n.get(&"Age".into()){Some(Tag::Int(a))=>*a,_=>0};
 let owner=match n.get(&"Owner".into()){Some(Tag::String(s))=>s.to_string().ok().and_then(|x|u128::from_str_radix(&x,16).ok()),_=>None};
 let visual=match n.get(&"Visual".into()){Some(Tag::String(s))=>s.to_string().ok().and_then(|x|u128::from_str_radix(&x,16).ok()),_=>None};Ok(Clock{age:age.clamp(-600,250),owner,visual})
}
static CLOCK:AttachmentType<Clock>=AttachmentType{namespace:"dungeons_mobs",name:"hazard_clock",default:default_clock,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
pub fn register(r:&mut dyn Registrar){
 for(name,w,h,track,update)in [("redstone_mine",1.,0.5,6,2),("wraith_fire",3.25,1.25,10,3)]{
  r.declare_general_entity(name,GeneralEntityCategory::Misc,w,h,GeneralSavePolicy::Save,true,track,update,1,&[]).expect("register hazard general entity");
 }
}
#[derive(Default)]pub struct Hazards{active:Mutex<HashMap<u32,bool>>,visuals:Mutex<HashMap<u32,(EntityRef,[f64;3])>>,retire:Mutex<Vec<EntityRef>>,loaded_displays:Mutex<HashMap<u32,u8>>}
impl Hazards{
 pub fn join(&self,id:u32,kind:&str,loaded:bool){if kind==MINE||kind==FIRE{self.active.lock().unwrap().insert(id,kind==MINE);}else if kind=="minecraft:item_display"&&loaded{self.loaded_displays.lock().unwrap().insert(id,20);}}
 pub fn leave(&self,id:u32,kind:&str,reason:LeaveReason){if kind==MINE||kind==FIRE{self.active.lock().unwrap().remove(&id);if let Some((v,_))=self.visuals.lock().unwrap().remove(&id){if reason.should_destroy(){self.retire.lock().unwrap().push(v);}}}}
 pub fn clear(&self){self.active.lock().unwrap().clear();self.visuals.lock().unwrap().clear();self.retire.lock().unwrap().clear();self.loaded_displays.lock().unwrap().clear();}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!="minecraft:item_display"{return;}let id=self.visuals.lock().unwrap().iter().find_map(|(&id,(v,_))|(v.id()==e.entity).then_some(id));if let (Some(id),Some(p))=(id,h.player(e.player)){let mine=self.active.lock().unwrap().get(&id).copied();if let (Some(mine),Ok(c))=(mine,CLOCK.get(h.attachments(),Holder::Entity(id))){crate::visual_bridge::send(h,p,e.entity,mine,c.age);}}}
 /// Store the owner and prior countdown at the authoritative spawn; no client authority.
 pub fn spawn(&self,h:&mut dyn ServerHost,level:LevelRef,owner:EntityRef,kind:&str,pos:[f64;3],delay:i32)->Option<EntityRef>{
  let uuid=owner.known_uuid(h)?;
  let actor=level.spawn_entity(h,kind,pos,&EntitySpawn::new(SpawnBody::General))?;
  if CLOCK.set(h.attachments(),Holder::Entity(actor.id()),Clock{age:if kind==MINE{-delay.max(0)}else{0},owner:Some(uuid),visual:None}).is_err(){let _=actor.discard(h);return None;}
  let _=actor.set_no_gravity(h,true); let _=actor.set_render_bounding_box(h,Some(if kind==MINE{[[-0.75,-0.25,-0.75],[0.75,0.75,0.75]]}else{[[-2.,-0.25,-2.],[2.,2.,2.]]})); Some(actor)
 }
 pub fn tick(&self,h:&mut dyn ServerHost){
  for v in std::mem::take(&mut *self.retire.lock().unwrap()){let _=v.discard(h);} let mut pending=std::mem::take(&mut *self.loaded_displays.lock().unwrap());pending.retain(|id,t|{if *t>0{*t-=1;return true;}if let Some(v)=h.entity(*id){if let Some(tag)=v.tags(h).unwrap_or_default().into_iter().find_map(|t|t.strip_prefix("dm_hazard_visual_").and_then(|n|u128::from_str_radix(n,16).ok())){if let Some(l)=v.level(h){if l.entity_by_uuid(h,EntityUuid(tag)).is_none(){let _=v.discard(h);}}}}false});self.loaded_displays.lock().unwrap().extend(pending); let list:Vec<_>=self.active.lock().unwrap().iter().map(|(&id,&mine)|(id,mine)).collect();
  let mut candidates:HashMap<(LevelRef,[i32;3]),Vec<EntityRef>>=HashMap::new();for(id,mine)in list{
   let Some(e)=h.entity(id)else{continue;};
   let(Some(level),Some(pos))=(e.level(h),e.position(h))else{continue;};
   if level.entity_ticking(h,pos.map(|v|v.floor()as i32))==Some(false){continue;}
   let holder=Holder::Entity(id);let Ok(mut c)=CLOCK.get(h.attachments(),holder)else{continue;};
   c.age+=1;
   let cached=self.visuals.lock().unwrap().get(&id).copied().filter(|(v,_)|matches!(h.entity_residency(*v),EntityResidency::InPlace));let existing=cached.map(|(v,_)|v).or_else(||c.visual.and_then(|u|level.entity_by_uuid(h,EntityUuid(u))).filter(|v|v.kind(h).map(|k|k.id(h)).as_deref()==Some("minecraft:item_display")));
   let v=if let Some(v)=existing{v}else if let Some(v)=e.known_uuid(h).and_then(|parent|crate::visual_bridge::spawn(h,level,pos,mine,parent)){if let Some(uuid)=v.known_uuid(h){c.visual=Some(uuid);v}else{let _=v.discard(h);let _=e.discard(h);continue;}}else{let _=e.discard(h);continue;};
   if existing.is_some()&&cached.map(|(_,p)|p!=pos).unwrap_or(true)&&!v.teleport_to(h,pos,None){let _=v.discard(h);c.visual=None;self.visuals.lock().unwrap().remove(&id);let _=CLOCK.set(h.attachments(),holder,c);continue;}
   self.visuals.lock().unwrap().insert(id,(v,pos));
   if existing.is_none()||c.age%10==0{crate::visual_bridge::broadcast(h,v,mine,c.age);}

   let owner=c.owner.and_then(|u|level.entity_by_uuid(h,EntityUuid(u)));
   if mine {
    if c.age>=MINE_LIFE{let _=v.discard(h);let _=e.discard(h);continue;}
    // No damage during first 3 ticks, last 6 ticks, or pre-activation delay.
    if c.age>3&&c.age<MINE_LIFE-6{
     let min=[pos[0]-0.8,pos[1]-0.3,pos[2]-0.8];let max=[pos[0]+0.8,pos[1]+0.8,pos[2]+0.8];
     let tile=mine_tile(pos);let nearby=candidates.entry((level,tile)).or_insert_with(||{let (lo,hi)=tile_bounds(tile);level.entities_in(h,lo,hi).unwrap_or_default().into_iter().filter(|&t|h.living(t).is_some()).collect()});let hit=nearby.iter().copied().any(|t|Some(t)!=owner&&t!=e&&t.is_alive(h)==Some(true)&&t.permanently_invulnerable(h)!=Some(true)&&t.bounding_box(h).is_some_and(|b|overlap(min,max,b)));
     if hit {
      if level.explode(h,owner.or(Some(e)),[pos[0],pos[1]+0.03125,pos[2]],1.,false,ExplosionInteraction::None,ExplosionSettings::default()).is_ok(){candidates.clear();let _=v.discard(h);let _=e.discard(h);continue;}
     }
    }
   }else{
    if c.age>=FIRE_LIFE||e.is_on_fire(h)==Some(true){let _=v.discard(h);let _=e.discard(h);continue;}
    if burning(c.age){candidates.clear(); // A damage hook may teleport or spawn a target. Requery subsequent mines.
     let target=owner.and_then(|o|h.mob(o)).and_then(|m|m.target(h)).map(|l|l.entity());
     let min=[pos[0]-1.625,pos[1],pos[2]-1.625];let max=[pos[0]+1.625,pos[1]+1.25,pos[2]+1.625];
     // In the original an owned Wraith Fire only injures its Wraith's target.
     if owner.is_some(){if let Some(t)=target{if let Some(b)=t.bounding_box(h){if overlap(min,max,b)&&h.living(t).is_some_and(|l|l.can_freeze(h)==Some(true)){let _=t.hurt(h,"minecraft:freeze",4.,None,None);}}}}
     else{for t in level.entities_in(h,min,max).unwrap_or_default(){if h.living(t).is_some_and(|l|l.can_freeze(h)==Some(true)){let _=t.hurt(h,"minecraft:freeze",4.,None,None);}}}
    }
   }
   let _=CLOCK.set(h.attachments(),holder,c);
  }
 }
}
fn mine_tile(p:[f64;3])->[i32;3]{p.map(|v|(v.floor() as i32).div_euclid(16))}
fn tile_bounds(tile:[i32;3])->([f64;3],[f64;3]){(tile.map(|v|v as f64*16.-1.),tile.map(|v|v as f64*16.+17.))}
fn overlap(min:[f64;3],max:[f64;3],b:[[f64;3];2])->bool{(0..3).all(|i|min[i]<b[1][i]&&max[i]>b[0][i])}
fn burning(age:i32)->bool{(20..=70).contains(&age)}
#[cfg(test)]mod tests{use super::*;#[test]fn fire_window(){assert!(!burning(19));assert!(burning(20));assert!(burning(70));assert!(!burning(71));}#[test]fn broadphase_contains_trigger_box(){for p in [[-16.,-1.,-0.01],[15.98,31.99,0.],[0.,140.,-16.99]]{let(lo,hi)=tile_bounds(mine_tile(p));assert!((0..3).all(|i|lo[i]<=p[i]-0.8&&hi[i]>=p[i]+0.8));}}#[test]fn clock_roundtrip(){let x=Clock{age:17,owner:Some(u128::MAX),visual:Some(123)};let y=decode(&encode(&x).unwrap()).unwrap();assert_eq!(y.age,17);assert_eq!(y.owner,x.owner);assert_eq!(y.visual,x.visual);}}



