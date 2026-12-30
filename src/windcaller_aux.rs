//! Windcaller temporary tornado, visual blast and authoritative moving
//! projectile. The original blast pushes actors; it does not deal HP damage.
use mod_api::*;use crate::{windcaller_mechanics as r,visual_bridge::{self,Visual}};use std::{collections::HashMap,sync::Mutex};
pub const TORNADO:&str="dungeons_mobs:tornado";pub const PROJECTILE:&str="dungeons_mobs:windcaller_blast_projectile";
#[derive(Clone,Copy,Debug,PartialEq)]struct State{age:u16,mode:u8,owner:Option<u128>,visual:Option<u128>,power:[f64;3],velocity:[f64;3],yaw:f32}
fn blank()->State{State{age:0,mode:0,owner:None,visual:None,power:[0.;3],velocity:[0.;3],yaw:0.}}
fn encode(s:&State)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Age".into(),Tag::Int(s.age.into()));n.insert("Mode".into(),Tag::Int(s.mode.into()));n.insert("Yaw".into(),Tag::Float(s.yaw.to_bits()));for(k,v)in[("Power",s.power),("Velocity",s.velocity)]{n.insert(k.into(),Tag::List(v.iter().map(|x|Tag::Double(x.to_bits())).collect()));}for(k,u)in[("Owner",s.owner),("Visual",s.visual)]{if let Some(u)=u{n.insert(k.into(),Tag::String(format!("{u:032x}").as_str().into()));}}Ok(n)}
fn decode(n:&Compound)->Result<State,AttachmentError>{let get=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};let uuid=|k:&str|match n.get(&k.into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};let vec=|k:&str|match n.get(&k.into()){Some(Tag::List(v))if v.len()==3=>std::array::from_fn(|i|match v[i]{Tag::Double(x)=>{let f=f64::from_bits(x);if f.is_finite(){f.clamp(-32.,32.)}else{0.}},_=>0.}),_=>[0.;3]};let yaw=match n.get(&"Yaw".into()){Some(Tag::Float(f))=>f32::from_bits(*f),_=>0.};Ok(State{age:get("Age").clamp(0,36)as u16,mode:get("Mode").clamp(0,2)as u8,owner:uuid("Owner"),visual:uuid("Visual"),power:vec("Power"),velocity:vec("Velocity"),yaw:if yaw.is_finite(){yaw}else{0.}})}
static SAVE:AttachmentType<State>=AttachmentType{namespace:"dungeons_mobs",name:"wind_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Default)]pub struct Winds{active:Mutex<HashMap<u32,bool>>,visuals:Mutex<HashMap<u32,(EntityRef,[f64;3],f32)>>,retire:Mutex<Vec<EntityRef>>}
pub fn register(reg:&mut dyn Registrar){reg.declare_general_entity("tornado",GeneralEntityCategory::Misc,3.25,6.,GeneralSavePolicy::Save,true,10,1,1,&[]).expect("tornado");reg.declare_general_entity("windcaller_blast_projectile",GeneralEntityCategory::Misc,2.,2.,GeneralSavePolicy::Save,true,8,1,1,&[]).expect("wind blast");}
fn visual(m:u8)->Visual{match m{1=>Visual::TornadoBlast,2=>Visual::WindBlast,_=>Visual::TornadoLift}}
fn distance(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn knock(h:&mut dyn ServerHost,t:EntityRef,p:[f64;3],v:[f64;3]){
 if let Some(root)=t.root_vehicle(h){let _=root.eject_passengers(h);}
 if let Some(l)=h.living(t){let Some(q)=t.position(h)else{return;};let dx=q[0]-p[0];let dz=q[2]-p[2];let len=dx.hypot(dz);let (dx,dz)=if len>1e-5{(dx/len,dz/len)}else{let n=v[0].hypot(v[2]).max(1e-5);(v[0]/n,v[2]/n)};let resist=l.attribute_value(h,"minecraft:knockback_resistance").unwrap_or(0.).clamp(0.,1.);let s=r::BLAST_KNOCKBACK*(1.-resist);if s<=0.{return;}if let Some(old)=t.velocity(h){let next=[old[0]*0.5+dx*s,if t.on_ground(h)==Some(true){(old[1]*0.5+s).min(0.4)}else{old[1]},old[2]*0.5+dz*s];let impulse=[next[0]-old[0],next[1]-old[1],next[2]-old[2]];if !t.push(h,impulse){let _=t.set_velocity(h,next);}log::debug!("Wind blast living actor {} impulse {:?}",t.id(),impulse);}}
 else{let _=t.push(h,[v[0]*1.5,v[1]*1.5+0.5,v[2]*1.5]);}
}
impl Winds{
 pub fn join(&self,id:u32,k:&str){if k==TORNADO||k==PROJECTILE{self.active.lock().unwrap().insert(id,k==PROJECTILE);}}
 pub fn leave(&self,id:u32,k:&str,r:LeaveReason){if k==TORNADO||k==PROJECTILE{self.active.lock().unwrap().remove(&id);if let Some((v,_,_))=self.visuals.lock().unwrap().remove(&id){if r.should_destroy(){self.retire.lock().unwrap().push(v);}}}}
 pub fn clear(&self){self.active.lock().unwrap().clear();self.visuals.lock().unwrap().clear();self.retire.lock().unwrap().clear();}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!="minecraft:item_display"{return;}let id=self.visuals.lock().unwrap().iter().find_map(|(&i,(v,_,_))|(v.id()==e.entity).then_some(i));if let(Some(id),Some(p))=(id,h.player(e.player)){if let Ok(s)=SAVE.get(h.attachments(),Holder::Entity(id)){visual_bridge::send_kind(h,p,e.entity,visual(s.mode),i32::from(s.age));}}}
 pub fn nearby(&self,h:&dyn ServerHost,p:[f64;3])->bool{self.active.lock().unwrap().iter().filter(|(_,projectile)|!**projectile).any(|(&id,_)|h.entity(id).and_then(|e|e.position(h)).is_some_and(|q|(0..3).all(|i|(p[i]-q[i]).abs()<=5.+if i==1{3.}else{1.625})) )}
 fn spawn_one(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,p:[f64;3],s:State)->Option<EntityRef>{let e=l.spawn_entity(h,if s.mode==2{PROJECTILE}else{TORNADO},p,&EntitySpawn::new(SpawnBody::General))?;let _=e.set_no_gravity(h,true);let _=e.set_invulnerable(h,true);let _=e.set_rotation(h,s.yaw,0.);
  if s.mode==1{let _=e.set_dimensions(h,0.75,2.0);}
  if SAVE.set(h.attachments(),Holder::Entity(e.id()),s).is_err(){let _=e.discard(h);return None;}if s.mode!=2{let _=e.play_sound(h,if s.mode==1{"dungeons_mobs:entity.windcaller.blast_wind"}else{"dungeons_mobs:entity.windcaller.lift_wind"},1.5,1.);}let _=owner;Some(e)
 }
 pub fn spawn(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,t:EntityRef,blast:bool)->Option<EntityRef>{
  let q=t.position(h)?;self.spawn_toward(h,l,owner,q,blast)
 } pub fn spawn_toward(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,q:[f64;3],blast:bool)->Option<EntityRef>{let p=owner.position(h)?;let owner_id=owner.known_uuid(h);
  if blast{let mut origin=p;origin[1]+=owner.dimensions(h).map_or(1.95,|d|f64::from(d[1]))*0.25;let power=r::blast_power(p,q)?;let yaw=(-power[0]).atan2(power[2]).to_degrees()as f32;let _=self.spawn_one(h,l,owner,origin,State{mode:2,owner:owner_id,power,yaw,..blank()});self.spawn_one(h,l,owner,[p[0].floor()+0.5,p[1].floor(),p[2].floor()+0.5],State{mode:1,owner:owner_id,yaw:-yaw-90.,..blank()})}
  else{self.spawn_one(h,l,owner,[q[0].floor()+0.5,q[1].floor(),q[2].floor()+0.5],State{owner:owner_id,..blank()})}
 }
 fn finish(&self,h:&mut dyn ServerHost,e:EntityRef){if let Some((v,_,_))=self.visuals.lock().unwrap().remove(&e.id()){let _=v.discard(h);}let _=e.discard(h);}
 pub fn tick(&self,h:&mut dyn ServerHost){
  for v in std::mem::take(&mut*self.retire.lock().unwrap()){let _=v.discard(h);}
  let list:Vec<_>=self.active.lock().unwrap().iter().map(|(&id,&proj)|(id,proj)).collect();
  for(id,projectile)in list{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(pos))=(e.level(h),e.position(h))else{continue;};if l.entity_ticking(h,pos.map(|x|x.floor()as i32))==Some(false){continue;}let holder=Holder::Entity(id);let Ok(mut s)=SAVE.get(h.attachments(),holder)else{continue;};if projectile{s.mode=2;}else if s.mode==1&&e.dimensions(h).is_some_and(|d|(d[0]-0.75).abs()>0.01||(d[1]-2.).abs()>0.01){let _=e.set_dimensions(h,0.75,2.);}
   let limit=if s.mode==2{r::PROJECTILE_LIFE}else{r::tornado_life(s.mode==1)};
   if s.age>=limit{self.finish(h,e);continue;}
   let mut p=pos;
   if r::tornado_impulse(s.mode==1,s.age)&&s.mode==0{for t in l.entities_in(h,[p[0]-1.625,p[1],p[2]-1.625],[p[0]+1.625,p[1]+6.,p[2]+1.625]).unwrap_or_default(){if h.living(t).is_some()&&t.is_alive(h)==Some(true){let _=t.push(h,[0.,r::LIFT_IMPULSE,0.]);}}}
   if s.mode==2{let to=std::array::from_fn(|i|pos[i]+s.velocity[i]);if distance(pos,to)>1e-6{
     let block=match l.clip_typed(h,pos,to,ClipBlock::Collider,ClipFluid::None,CollisionContext::Entity(e)){Ok(ClipOutcome::Hit(b))=>Some((distance(pos,b.location),b.location)),Ok(ClipOutcome::Miss)=>None,_=>{self.finish(h,e);continue;}};
     let owner=s.owner.and_then(|u|l.entity_by_uuid(h,EntityUuid(u)));
     let hit=l.ray_trace_entities(h,pos,to,1.,Some(e)).unwrap_or_default().into_iter().filter(|x|x.entity!=e&&Some(x.entity)!=owner&&x.entity.is_alive(h)==Some(true)&&x.entity.kind(h).map(|k|k.id(h)).is_some_and(|k|k!=TORNADO&&k!=PROJECTILE&&!matches!(k.as_str(),"minecraft:item_display"|"minecraft:block_display"|"minecraft:text_display"|"minecraft:item"|"minecraft:experience_orb"))&&!x.entity.known_uuid(h).and_then(|u|h.player(u)).and_then(|p|p.game_mode(h)).is_some_and(|g|g==GameMode::Spectator)&&block.is_none_or(|b|x.distance<=b.0)).min_by(|a,b|a.distance.total_cmp(&b.distance));
     if let Some(hit)=hit{knock(h,hit.entity,hit.location,s.velocity);}
     if let Some((_,hit))=block{p=hit;s.velocity=[0.;3];}else{p=to;}
    }s.velocity=r::next_projectile(s.velocity,s.power);if p!=pos{let _=e.teleport_to(h,p,Some([s.yaw,0.]));}}
   s.age+=1;if s.age>=limit{self.finish(h,e);continue;}
   let cached=self.visuals.lock().unwrap().get(&id).copied().filter(|(v,_,_)|matches!(h.entity_residency(*v),EntityResidency::InPlace));let old=cached.map(|(v,_,_)|v).or_else(||s.visual.and_then(|u|l.entity_by_uuid(h,EntityUuid(u))));
   if let Some(v)=old.or_else(||e.known_uuid(h).and_then(|u|visual_bridge::spawn_kind(h,l,p,visual(s.mode),u))){if cached.is_none_or(|(_,q,yaw)|q!=p||yaw!=s.yaw){let _=v.teleport_to(h,p,Some([s.yaw,0.]));}s.visual=v.known_uuid(h);self.visuals.lock().unwrap().insert(id,(v,p,s.yaw));if cached.is_none()||s.age%5==0{visual_bridge::broadcast_kind(h,v,visual(s.mode),i32::from(s.age));}}
   let _=SAVE.set(h.attachments(),holder,s);
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn roundtrip(){let s=State{age:7,mode:2,owner:Some(4),visual:Some(2),power:[0.1,0.,0.],velocity:[0.7,0.,0.],yaw:90.};assert_eq!(s,decode(&encode(&s).unwrap()).unwrap());}}

