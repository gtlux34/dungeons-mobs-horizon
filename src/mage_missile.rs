//! Native Mage missile: upward launch, retarget window10..20, .95 inertia,
//! 2.5 magic impact with difficulty-specific slowness. No terrain changes.
use mod_api::*;use crate::{mage_mechanics as rules,visual_bridge::{self,Visual}};use std::{collections::HashMap,sync::Mutex};
pub const KIND:&str="dungeons_mobs:mage_missile";
#[derive(Clone,Copy,Debug,PartialEq)]struct State{age:u16,owner:Option<u128>,target:Option<u128>,visual:Option<u128>,power:[f64;3],velocity:[f64;3]}
fn blank()->State{State{age:0,owner:None,target:None,visual:None,power:[0.;3],velocity:[0.;3]}}
fn encode(s:&State)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Age".into(),Tag::Int(s.age.into()));for(k,v)in[("Power",s.power),("Velocity",s.velocity)]{n.insert(k.into(),Tag::List(v.iter().map(|x|Tag::Double(x.to_bits())).collect()));}for(k,u)in[("Owner",s.owner),("Target",s.target),("Visual",s.visual)]{if let Some(u)=u{n.insert(k.into(),Tag::String(format!("{u:032x}").as_str().into()));}}Ok(n)}
fn decode(n:&Compound)->Result<State,AttachmentError>{let age=match n.get(&"Age".into()){Some(Tag::Int(v))=>v.clamp(&0,&200).to_owned()as u16,_=>0};let uuid=|k:&str|match n.get(&k.into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};let vec=|k:&str|match n.get(&k.into()){Some(Tag::List(v))if v.len()==3=>std::array::from_fn(|i|match v[i]{Tag::Double(x)=>{let f=f64::from_bits(x);if f.is_finite(){f.clamp(-3.,3.)}else{0.}},_=>0.}),_=>[0.;3]};Ok(State{age,owner:uuid("Owner"),target:uuid("Target"),visual:uuid("Visual"),power:vec("Power"),velocity:vec("Velocity")})}
static SAVE:AttachmentType<State>=AttachmentType{namespace:"dungeons_mobs",name:"mage_missile_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Default)]pub struct Missiles{active:Mutex<std::collections::HashSet<u32>>,visuals:Mutex<HashMap<u32,(EntityRef,[f64;3],[f32;2])>>,retire:Mutex<Vec<EntityRef>>}
pub fn register(r:&mut dyn Registrar){r.declare_general_entity("mage_missile",GeneralEntityCategory::Misc,0.35,0.35,GeneralSavePolicy::Save,true,8,1,1,&[]).expect("Mage missile");}
fn dist(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn rotation(v:[f64;3])->[f32;2]{[(-v[0]).atan2(v[2]).to_degrees()as f32,(-v[1]).atan2(v[0].hypot(v[2])).to_degrees()as f32]}
pub(crate) fn difficulty(l:LevelRef,h:&dyn Host)->u8{match l.difficulty(h).unwrap_or("normal"){"peaceful"=>0,"easy"=>1,"hard"=>3,_=>2}}
fn valid(h:&dyn ServerHost,t:EntityRef,owner:Option<EntityRef>)->bool{Some(t)!=owner&&t.is_alive(h)==Some(true)&&h.living(t).is_some()&&!t.known_uuid(h).and_then(|u|h.player(u)).and_then(|p|p.game_mode(h)).is_some_and(|g|matches!(g,GameMode::Spectator|GameMode::Creative))}
impl Missiles{
 pub fn join(&self,id:u32,k:&str){if k==KIND{self.active.lock().unwrap().insert(id);}}
 pub fn leave(&self,id:u32,k:&str,r:LeaveReason){if k==KIND{self.active.lock().unwrap().remove(&id);if let Some((v,_,_))=self.visuals.lock().unwrap().remove(&id){if r.should_destroy(){self.retire.lock().unwrap().push(v);}}}}
 pub fn clear(&self){self.active.lock().unwrap().clear();self.visuals.lock().unwrap().clear();self.retire.lock().unwrap().clear();}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!="minecraft:item_display"{return;}let id=self.visuals.lock().unwrap().iter().find_map(|(&i,(v,_,_))|(v.id()==e.entity).then_some(i));if let(Some(id),Some(p))=(id,h.player(e.player)){if let Ok(s)=SAVE.get(h.attachments(),Holder::Entity(id)){visual_bridge::send_kind(h,p,e.entity,Visual::MageMissile,i32::from(s.age));}}}
 pub fn spawn(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,target:EntityRef)->Option<EntityRef>{
  let p=owner.position(h)?;let q=target.position(h)?;let a=owner.rotation(h)?[0].to_radians()as f64;
  let start=[p[0]+0.3*a.cos()-0.5*a.sin(),p[1]+1.5,p[2]+0.3*a.sin()+0.5*a.cos()];
  let initial=[(q[0]-start[0])/5.,5.,(q[2]-start[2])/5.];let d=initial[0].hypot(initial[1]).hypot(initial[2]);let power=initial.map(|x|x/d*0.1);
  let s=State{owner:owner.known_uuid(h),target:target.known_uuid(h),power,..blank()};
  let e=l.spawn_entity(h,KIND,start,&EntitySpawn::new(SpawnBody::General))?;let _=e.set_no_gravity(h,true);let _=e.set_invulnerable(h,true);let rot=rotation(power);let _=e.set_rotation(h,rot[0],rot[1]);if SAVE.set(h.attachments(),Holder::Entity(e.id()),s).is_err(){let _=e.discard(h);return None;}
  Some(e)
 }
 fn finish(&self,h:&mut dyn ServerHost,e:EntityRef){if let Some((v,_,_))=self.visuals.lock().unwrap().remove(&e.id()){let _=v.discard(h);}let _=e.discard(h);}
 fn impact(&self,h:&mut dyn ServerHost,e:EntityRef,l:LevelRef,owner:Option<EntityRef>,t:EntityRef){
  let _=t.hurt(h,if owner.is_some(){"minecraft:indirect_magic"}else{"minecraft:magic"},rules::MISSILE_DAMAGE,Some(e),owner);
  let slow=rules::slow_ticks(difficulty(l,h));if slow>0{if let(Some(living),Some(k))=(h.living(t),h.effect_key("minecraft:slowness")){let _=living.add_effect(h,&ActiveEffect::new(k,slow as i32,0,false,true,true));}}
  let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.orb_impact",0.75,2.);self.finish(h,e);
 }
 pub fn tick(&self,h:&mut dyn ServerHost){
  for v in std::mem::take(&mut*self.retire.lock().unwrap()){let _=v.discard(h);}
  let list:Vec<_>=self.active.lock().unwrap().iter().copied().collect();
  for id in list{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(p))=(e.level(h),e.position(h))else{continue;};if l.entity_ticking(h,p.map(|x|x.floor()as i32))==Some(false){continue;}
   let holder=Holder::Entity(id);let Ok(mut s)=SAVE.get(h.attachments(),holder)else{continue;};if s.age>=200{self.finish(h,e);continue;}
   let owner=s.owner.and_then(|u|l.entity_by_uuid(h,EntityUuid(u)));if owner.is_some_and(|o|o.is_alive(h)==Some(false)){self.finish(h,e);continue;}
   s.age+=1;
   if let Some(t)=owner.and_then(|o|h.mob(o)).and_then(|m|m.target(h)).map(|t|t.entity()).or_else(||s.target.and_then(|u|l.entity_by_uuid(h,EntityUuid(u)))){if let Some(q)=t.position(h){if let Some(pow)=rules::missile_retarget(s.age,p,q){s.power=pow;}}}
   let overlap=l.entities_in(h,[p[0]-0.175,p[1],p[2]-0.175],[p[0]+0.175,p[1]+0.35,p[2]+0.175]).unwrap_or_default().into_iter().filter(|&t|valid(h,t,owner)).min_by(|a,b|dist(p,a.position(h).unwrap_or(p)).total_cmp(&dist(p,b.position(h).unwrap_or(p))));
   if let Some(t)=overlap{self.impact(h,e,l,owner,t);continue;}
   let to=std::array::from_fn(|i|p[i]+s.velocity[i]);if p!=to{
    let block=match l.clip_typed(h,p,to,ClipBlock::Collider,ClipFluid::None,CollisionContext::Entity(e)){Ok(ClipOutcome::Hit(b))=>Some(dist(p,b.location)),Ok(ClipOutcome::Miss)=>None,_=>{self.finish(h,e);continue;}};
    let hit=l.ray_trace_entities(h,p,to,0.175,Some(e)).unwrap_or_default().into_iter().filter(|x|valid(h,x.entity,owner)&&block.is_none_or(|b|x.distance<=b)).min_by(|a,b|a.distance.total_cmp(&b.distance));if let Some(hit)=hit{self.impact(h,e,l,owner,hit.entity);continue;}if block.is_some(){let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.orb_impact",0.75,2.);self.finish(h,e);continue;}
   }
   s.velocity=std::array::from_fn(|i|(s.velocity[i]+s.power[i])*0.95);let rot=rotation(s.velocity);if p!=to{let _=e.teleport_to(h,to,Some(rot));}
   let cache=self.visuals.lock().unwrap().get(&id).copied().filter(|(v,_,_)|matches!(h.entity_residency(*v),EntityResidency::InPlace));let old=cache.map(|(v,_,_)|v).or_else(||s.visual.and_then(|u|l.entity_by_uuid(h,EntityUuid(u))));
   if let Some(v)=old.or_else(||e.known_uuid(h).and_then(|u|visual_bridge::spawn_kind(h,l,to,Visual::MageMissile,u))){if cache.is_none_or(|(_,p,r)|p!=to||r!=rot){let _=v.teleport_to(h,to,Some(rot));}s.visual=v.known_uuid(h);self.visuals.lock().unwrap().insert(id,(v,to,rot));if cache.is_none()||s.age%10==0{visual_bridge::broadcast_kind(h,v,Visual::MageMissile,i32::from(s.age));}}
   let _=SAVE.set(h.attachments(),holder,s);
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn persist(){let s=State{age:20,owner:Some(12),target:Some(3),visual:Some(9),power:[0.,0.1,0.],velocity:[0.,0.2,0.]};assert_eq!(s,decode(&encode(&s).unwrap()).unwrap());}}
