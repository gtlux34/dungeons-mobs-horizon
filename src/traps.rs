//! Source web/vine traps and downward-pulling kelp traps. One retained
//! visual per logical trap, UUID-keyed captured positions (linear source
//! list/index scans replaced by a hash map without changing movement).
use mod_api::*;
use crate::visual_bridge::{self,Visual};
use std::{collections::{HashMap,HashSet},sync::{Mutex,OnceLock}};
pub const SIMPLE:&str="dungeons_mobs:simple_trap";pub const KELP:&str="dungeons_mobs:kelp_trap";
static CURRENT:OnceLock<ParticleKey>=OnceLock::new();
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Variant{Web,Vine,Kelp}
impl Variant{fn from_u8(n:u8)->Self{match n{1=>Self::Vine,2=>Self::Kelp,_=>Self::Web}}fn num(self)->u8{match self{Self::Web=>0,Self::Vine=>1,Self::Kelp=>2}}fn initial(self)->u16{match self{Self::Web=>7,Self::Vine=>8,Self::Kelp=>10}}fn visual(self,pulling:bool)->Visual{match self{Self::Web=>Visual::WebTrap,Self::Vine=>Visual::VineTrap,Self::Kelp=>if pulling{Visual::KelpTrapPull}else{Visual::KelpTrap}}}}
#[derive(Clone,Debug,PartialEq)]struct Saved{variant:Variant,age:u16,life:u16,trapped_time:u16,decay:u16,ensnare:u16,pulling:bool,trapping:bool,owner:Option<u128>,visual:Option<u128>,capture:HashMap<u128,[f64;3]>,audio:u8}
fn blank()->Saved{Saved{variant:Variant::Web,age:0,life:0,trapped_time:0,decay:0,ensnare:0,pulling:false,trapping:false,owner:None,visual:None,capture:HashMap::new(),audio:0}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{
 let mut n=Compound::new();for(k,v)in[("Variant",u16::from(s.variant.num())),("Age",s.age),("Life",s.life),("TrappedTime",s.trapped_time),("Decay",s.decay),("Ensnare",s.ensnare),("Audio",u16::from(s.audio))]{n.insert(k.into(),Tag::Int(v.into()));}
 n.insert("Pulling".into(),Tag::Byte(i8::from(s.pulling)));n.insert("Trapping".into(),Tag::Byte(i8::from(s.trapping)));
 for(k,u)in[("Owner",s.owner),("Visual",s.visual)]{if let Some(u)=u{n.insert(k.into(),Tag::String(format!("{u:032x}").as_str().into()));}}
 let mut captured=Vec::with_capacity(s.capture.len());for(u,p)in &s.capture{let mut c=Compound::new();c.insert("UUID".into(),Tag::String(format!("{u:032x}").as_str().into()));c.insert("Pos".into(),Tag::List(p.iter().map(|x|Tag::Double(x.to_bits())).collect()));captured.push(Tag::Compound(c));}n.insert("Captures".into(),Tag::List(captured));Ok(n)
}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{
 let i=|k:&str,cap:i32|match n.get(&k.into()){Some(Tag::Int(v))=>v.clamp(&0,&cap).to_owned()as u16,_=>0};let b=|k:&str|matches!(n.get(&k.into()),Some(Tag::Byte(1)));let uuid=|n:&Compound,k:&str|match n.get(&k.into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};
 let mut capture=HashMap::new();if let Some(Tag::List(v))=n.get(&"Captures".into()){for c in v{if let Tag::Compound(c)=c{if let(Some(u),Some(Tag::List(p)))=(uuid(c,"UUID"),c.get(&"Pos".into())){if p.len()==3{let pos=std::array::from_fn(|i|match p[i]{Tag::Double(x)=>f64::from_bits(x),_=>f64::NAN});if pos.iter().all(|v|v.is_finite()&&v.abs()<3.1e7){capture.insert(u,pos);}}}}}}
 Ok(Saved{variant:Variant::from_u8(i("Variant",2)as u8),age:i("Age",65535),life:i("Life",65535),trapped_time:i("TrappedTime",65535),decay:i("Decay",25),ensnare:i("Ensnare",5),pulling:b("Pulling"),trapping:b("Trapping"),owner:uuid(n,"Owner"),visual:uuid(n,"Visual"),capture,audio:i("Audio",40)as u8})
}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"trap_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Default)]pub struct Traps{ids:Mutex<HashSet<u32>>,visuals:Mutex<HashMap<u32,EntityRef>>,retire:Mutex<Vec<EntityRef>>,web:Mutex<HashSet<u128>>}
pub fn register(r:&mut dyn Registrar){let _=CURRENT.set(r.particle_key("minecraft:current_down"));for k in ["simple_trap","kelp_trap"]{r.declare_general_entity(k,GeneralEntityCategory::Misc,2.,0.5,GeneralSavePolicy::Save,true,10,1,1,&[]).expect("Trap entity");}}
fn can_trap(h:&dyn ServerHost,e:EntityRef,t:EntityRef,v:Variant)->bool{if e==t||t.is_alive(h)!=Some(true)||h.living(t).is_none(){return false;}if t.known_uuid(h).and_then(|u|h.player(u)).is_some_and(|p|p.is_spectator(h)==Some(true)){return false;}if v!=Variant::Web{return !crate::area_damage::plant(h,t);}let k=t.kind(h).map(|k|k.id(h)).unwrap_or_default();!h.entity_type_in_tag(&k,"minecraft:sensitive_to_bane_of_arthropods")&&!matches!(k.as_str(),"minecraft:spider"|"minecraft:cave_spider"|"minecraft:silverfish"|"minecraft:endermite"|"minecraft:bee"|"dungeons_mobs:icy_spider"|"dungeons_mobs:spider"|"dungeons_mobs:spiderclaw")}
fn dist(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn phase(s:&Saved)->(Visual,i32){let age=if s.ensnare>0{300+5-i32::from(s.ensnare)}else if s.decay>0{200+25-i32::from(s.decay)}else{i32::from(s.age.min(150))};(s.variant.visual(s.pulling),age)}
fn stage(s:&Saved)->u8{if s.ensnare>0{4}else if s.decay>0{3}else if s.age<s.variant.initial(){0}else if s.pulling{2}else{1}}
fn water_above(h:&dyn ServerHost,l:LevelRef,p:[f64;3])->i32{let c=p.map(|v|v.floor()as i32);(0..256).find(|i|!l.fluid_state(h,[c[0],c[1]+i,c[2]]).is_some_and(|f|matches!(f.fluid.id(h).as_str(),"minecraft:water"|"minecraft:flowing_water"))).unwrap_or(255)}
impl Traps{
 pub fn join(&self,id:u32,k:&str){if matches!(k,SIMPLE|KELP){self.ids.lock().unwrap().insert(id);}}
 pub fn leave(&self,id:u32,k:&str,r:LeaveReason){if matches!(k,SIMPLE|KELP){self.ids.lock().unwrap().remove(&id);if let Some(v)=self.visuals.lock().unwrap().remove(&id){if r.should_destroy(){self.retire.lock().unwrap().push(v);}}}}
 pub fn clear(&self){self.ids.lock().unwrap().clear();self.visuals.lock().unwrap().clear();self.retire.lock().unwrap().clear();self.web.lock().unwrap().clear();}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!="minecraft:item_display"{return;}let id=self.visuals.lock().unwrap().iter().find_map(|(&i,v)|(v.id()==e.entity).then_some(i));if let(Some(id),Some(p))=(id,h.player(e.player)){if let Ok(s)=SAVE.get(h.attachments(),Holder::Entity(id)){let(k,a)=phase(&s);visual_bridge::send_kind(h,p,e.entity,k,a);}}}
 pub fn web_trapped(&self,u:Option<u128>)->bool{u.is_some_and(|u|self.web.lock().unwrap().contains(&u))} pub fn spawn(&self,h:&mut dyn ServerHost,l:LevelRef,p:[f64;3],owner:EntityRef,variant:Variant)->Option<EntityRef>{self.spawn_optional(h,l,p,Some(owner),variant)} pub fn spawn_optional(&self,h:&mut dyn ServerHost,l:LevelRef,p:[f64;3],owner:Option<EntityRef>,variant:Variant)->Option<EntityRef>{let kind=if variant==Variant::Kelp{KELP}else{SIMPLE};let e=l.spawn_entity(h,kind,p,&EntitySpawn::new(SpawnBody::General))?;let s=Saved{variant,pulling:variant==Variant::Kelp,owner:owner.and_then(|o|o.known_uuid(h)),..blank()};if SAVE.set(h.attachments(),Holder::Entity(e.id()),s).is_err(){let _=e.discard(h);return None;}let _=e.set_no_gravity(h,true);let _=e.set_no_physics(h,true);let _=e.set_invulnerable(h,true);Some(e)}
 fn finish(&self,h:&mut dyn ServerHost,e:EntityRef){if let Some(v)=self.visuals.lock().unwrap().remove(&e.id()){let _=v.discard(h);}let _=e.discard(h);}
 pub fn tick(&self,h:&mut dyn ServerHost){let mut web=HashSet::new();
  for v in std::mem::take(&mut*self.retire.lock().unwrap()){let _=v.discard(h);}let ids:Vec<_>=self.ids.lock().unwrap().iter().copied().collect();
  for id in ids{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(p))=(e.level(h),e.position(h))else{continue;};if l.entity_ticking(h,p.map(|x|x.floor()as i32))==Some(false){continue;}let holder=Holder::Entity(id);let Ok(mut s)=SAVE.get(h.attachments(),holder)else{self.finish(h,e);continue;};
   if s.age==0{if e.kind(h).map(|k|k.id(h)).as_deref()==Some(KELP){s.variant=Variant::Kelp;s.pulling=true;}let _=e.set_no_gravity(h,true);let _=e.set_no_physics(h,true);let _=e.set_invulnerable(h,true);}
   let old_stage=stage(&s);s.age=s.age.saturating_add(1);s.audio=s.audio.saturating_sub(1);s.decay=s.decay.saturating_sub(1);s.ensnare=s.ensnare.saturating_sub(1);
   if s.variant==Variant::Kelp&&s.pulling{
    // Original recalculates the same vertical column for every particle.
    // Compute it once, preserving exact particle quantity and pull range.
    let n=water_above(h,l,p);if let Some(&key)=CURRENT.get(){for i in 0..n{let t=(u64::from(id)*1664525+u64::from(s.age)*1013904223+(i as u64)*7919)as f64;let _=l.send_particles(h,&ParticleOptions::simple(key),None,[p[0]+t.sin()*0.5,p[1]+f64::from(i)+0.8,p[2]+t.cos()*0.5-0.5],[0.;3],0.,1);}}
    for t in l.entities_in(h,[p[0]-1.,p[1]-f64::from(n),p[2]-1.],[p[0]+1.,p[1]+0.5+f64::from(n),p[2]+1.]).unwrap_or_default(){if t==e||t.is_alive(h)!=Some(true)||t.position(h).is_none_or(|q|q[1]<=p[1])||(h.living(t).is_some()&&!can_trap(h,e,t,s.variant)){continue;}if s.audio==0{let _=e.play_sound(h,"minecraft:block.bubble_column.whirlpool_inside",1.25,1.);s.audio=40;}let _=t.push(h,[0.,-0.1,0.]);}
   }
   if s.variant==Variant::Kelp{if s.trapping{s.trapped_time=s.trapped_time.saturating_add(1);if s.pulling&&s.ensnare==0{s.pulling=false;s.ensnare=5;}}else{s.life=s.life.saturating_add(1);}if s.trapping&&s.trapped_time==80&&s.decay==0{s.decay=25;}if s.pulling{if s.life==200{s.ensnare=5;}if s.life==205{s.decay=25;}}else if s.trapping&&s.trapped_time==100&&s.decay==0{s.decay=25;}else if !s.trapping&&s.life>=205&&s.capture.is_empty()&&s.decay==0{s.decay=25;}}
   else{s.life=s.life.saturating_add(1);if s.life==80{s.decay=25;}}
   if s.decay==2{self.finish(h,e);continue;}
   s.trapping=false;if s.variant==Variant::Kelp||s.age>=s.variant.initial(){for t in l.entities_in(h,[p[0]-1.,p[1],p[2]-1.],[p[0]+1.,p[1]+0.5,p[2]+1.]).unwrap_or_default(){if can_trap(h,e,t,s.variant){if let(Some(u),Some(q))=(t.known_uuid(h),t.position(h)){s.capture.entry(u).or_insert(q);s.trapping=true;}}}}
   s.capture.retain(|u,q|{let Some(t)=l.entity_by_uuid(h,EntityUuid(*u))else{return true;};if t.is_alive(h)!=Some(true){return false;}let _=t.set_fall_distance(h,0.);if t.position(h).is_some_and(|p|dist(p,*q)>0.5){let _=t.teleport_to(h,*q,None);}true});
   if s.variant==Variant::Web{web.extend(s.capture.keys().copied());}let cache=self.visuals.lock().unwrap().get(&id).copied().filter(|v|matches!(h.entity_residency(*v),EntityResidency::InPlace));let kind=phase(&s);
   if let Some(v)=cache.or_else(||s.visual.and_then(|u|l.entity_by_uuid(h,EntityUuid(u)))).or_else(||e.known_uuid(h).and_then(|u|visual_bridge::spawn_kind(h,l,p,kind.0,u))){if cache.is_none(){let _=v.teleport_to(h,p,None);}s.visual=v.known_uuid(h);self.visuals.lock().unwrap().insert(id,v);if cache.is_none()||stage(&s)!=old_stage||s.age%10==0{visual_bridge::broadcast_kind(h,v,kind.0,kind.1);}}
   let _=SAVE.set(h.attachments(),holder,s);
  }*self.web.lock().unwrap()=web;
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn persistence(){let mut s=Saved{variant:Variant::Kelp,age:18,life:9,trapped_time:6,decay:25,ensnare:2,pulling:false,trapping:true,owner:Some(3),visual:Some(4),audio:25,..blank()};s.capture.insert(15,[1.,2.,3.]);assert_eq!(decode(&encode(&s).unwrap()).unwrap(),s);assert_eq!(phase(&s).1,303);}}

