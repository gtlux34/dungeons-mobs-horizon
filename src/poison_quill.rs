//! Poison Quill: original straight projectile, accelerates toward its initial
//! aim, poisons on impact, embeds in solid blocks, and expires after 200 ticks.
use mod_api::*;
use crate::visual_bridge::{self,Visual};
use std::{collections::{HashMap,HashSet},sync::Mutex};
pub const KIND:&str="dungeons_mobs:poison_quill";
#[derive(Clone,Copy,Debug,PartialEq)]
struct Saved{age:u16,owner:Option<u128>,visual:Option<u128>,power:[f64;3],velocity:[f64;3],rotation:[f32;2],kelp:bool,stuck:bool}
fn blank()->Saved{Saved{age:0,owner:None,visual:None,power:[0.;3],velocity:[0.;3],rotation:[0.;2],kelp:false,stuck:false}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{
 let mut n=Compound::new();n.insert("Age".into(),Tag::Int(s.age.into()));
 for(k,v)in[("Power",s.power),("Velocity",s.velocity)]{n.insert(k.into(),Tag::List(v.iter().map(|x|Tag::Double(x.to_bits())).collect()));}
 n.insert("Rotation".into(),Tag::List(s.rotation.iter().map(|x|Tag::Float(x.to_bits())).collect()));
 for(k,u)in[("Owner",s.owner),("Visual",s.visual)]{if let Some(u)=u{n.insert(k.into(),Tag::String(format!("{u:032x}").as_str().into()));}}
 n.insert("Kelp".into(),Tag::Byte(i8::from(s.kelp)));n.insert("Stuck".into(),Tag::Byte(i8::from(s.stuck)));Ok(n)
}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{
 let age=match n.get(&"Age".into()){Some(Tag::Int(v))=>v.clamp(&0,&200).to_owned()as u16,_=>0};
 let uuid=|k:&str|match n.get(&k.into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};
 let vec=|k:&str|match n.get(&k.into()){Some(Tag::List(v))if v.len()==3=>std::array::from_fn(|i|match v[i]{Tag::Double(x)=>{let f=f64::from_bits(x);if f.is_finite(){f.clamp(-32.,32.)}else{0.}},_=>0.}),_=>[0.;3]};
 let rotation=match n.get(&"Rotation".into()){Some(Tag::List(v))if v.len()==2=>std::array::from_fn(|i|match v[i]{Tag::Float(x)=>{let f=f32::from_bits(x);if f.is_finite(){f}else{0.}},_=>0.}),_=>[0.;2]};
 let b=|k:&str|matches!(n.get(&k.into()),Some(Tag::Byte(1)));
 Ok(Saved{age,owner:uuid("Owner"),visual:uuid("Visual"),power:vec("Power"),velocity:vec("Velocity"),rotation,kelp:b("Kelp"),stuck:b("Stuck")})
}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"poison_quill_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Default)]
pub struct Quills{ids:Mutex<HashSet<u32>>,visuals:Mutex<HashMap<u32,(EntityRef,[f64;3],[f32;2])>>,retire:Mutex<Vec<EntityRef>>}
pub fn register(r:&mut dyn Registrar){r.declare_general_entity("poison_quill",GeneralEntityCategory::Misc,0.35,0.35,GeneralSavePolicy::Save,true,8,1,1,&[]).expect("Poison quill");}
fn distance(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn rotation(v:[f64;3])->[f32;2]{[(-v[0]).atan2(v[2]).to_degrees()as f32,(-v[1]).atan2(v[0].hypot(v[2])).to_degrees()as f32]}
fn power(d:[f64;3])->Option<[f64;3]>{let n=distance(d,[0.;3]);(n.is_finite()&&n>1e-8).then(||d.map(|x|x/n*0.1))}
fn poison_ticks(d:u8)->i32{match d{2=>160,3=>320,_=>0}}
fn next_velocity(v:[f64;3],p:[f64;3],wet:bool,kelp:bool)->[f64;3]{std::array::from_fn(|i|(v[i]+p[i])*if wet&&!kelp{0.8}else{1.})}
fn valid(h:&dyn ServerHost,t:EntityRef,owner:Option<EntityRef>)->bool{Some(t)!=owner&&t.is_alive(h)==Some(true)&&h.living(t).is_some()&&!t.known_uuid(h).and_then(|u|h.player(u)).and_then(|p|p.game_mode(h)).is_some_and(|g|matches!(g,GameMode::Spectator|GameMode::Creative))}
fn visual(s:Saved)->Visual{if s.kelp{Visual::WaterPoisonQuill}else{Visual::PoisonQuill}}
fn impact_sound(h:&mut dyn ServerHost,e:EntityRef,s:Saved){let pitch=1.+((u64::from(e.id())*1664525+u64::from(s.age)*1013904223)%1024)as f32/2048.;let _=e.play_sound(h,"dungeons_mobs:entity.jungle_zombie.step",0.75,pitch);}
impl Quills{
 pub fn join(&self,id:u32,k:&str){if k==KIND{self.ids.lock().unwrap().insert(id);}}
 pub fn leave(&self,id:u32,k:&str,r:LeaveReason){if k==KIND{self.ids.lock().unwrap().remove(&id);if let Some((v,_,_))=self.visuals.lock().unwrap().remove(&id){if r.should_destroy(){self.retire.lock().unwrap().push(v);}}}}
 pub fn clear(&self){self.ids.lock().unwrap().clear();self.visuals.lock().unwrap().clear();self.retire.lock().unwrap().clear();}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!="minecraft:item_display"{return;}let id=self.visuals.lock().unwrap().iter().find_map(|(&i,(v,_,_))|(v.id()==e.entity).then_some(i));if let(Some(id),Some(p))=(id,h.player(e.player)){if let Ok(s)=SAVE.get(h.attachments(),Holder::Entity(id)){visual_bridge::send_kind(h,p,e.entity,visual(s),i32::from(s.age));}}}
 pub fn spawn(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,p:[f64;3],target:[f64;3],kelp:bool)->Option<EntityRef>{
  let pow=power(std::array::from_fn(|i|target[i]-p[i]))?;let rot=rotation(pow);
  let mut spec=EntitySpawn::new(SpawnBody::General);spec.rotation=Some(rot);
  let e=l.spawn_entity(h,KIND,p,&spec)?;let _=e.set_no_gravity(h,true);let _=e.set_no_physics(h,true);let _=e.set_invulnerable(h,true);
  let s=Saved{owner:owner.known_uuid(h),power:pow,rotation:rot,kelp,..blank()};
  if SAVE.set(h.attachments(),Holder::Entity(e.id()),s).is_err(){let _=e.discard(h);return None;}Some(e)
 }
 fn finish(&self,h:&mut dyn ServerHost,e:EntityRef){if let Some((v,_,_))=self.visuals.lock().unwrap().remove(&e.id()){let _=v.discard(h);}let _=e.discard(h);}
 fn hit(&self,h:&mut dyn ServerHost,e:EntityRef,l:LevelRef,owner:Option<EntityRef>,target:EntityRef,s:Saved){
  impact_sound(h,e,s);let _=target.hurt(h,"minecraft:mob_projectile",5.,Some(e),owner);
  let ticks=poison_ticks(crate::mage_missile::difficulty(l,h));if ticks>0{if let(Some(living),Some(k))=(h.living(target),h.effect_key("minecraft:poison")){let _=living.add_effect(h,&ActiveEffect::new(k,ticks,0,false,true,true));}}
  self.finish(h,e);
 }
 pub fn tick(&self,h:&mut dyn ServerHost){
  for v in std::mem::take(&mut*self.retire.lock().unwrap()){let _=v.discard(h);}
  let ids:Vec<_>=self.ids.lock().unwrap().iter().copied().collect();
  for id in ids{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(p))=(e.level(h),e.position(h))else{continue;};if l.entity_ticking(h,p.map(|x|x.floor()as i32))==Some(false){continue;}
   let holder=Holder::Entity(id);let Ok(mut s)=SAVE.get(h.attachments(),holder)else{self.finish(h,e);continue;};if s.age>=200{self.finish(h,e);continue;}
   let owner=s.owner.and_then(|u|l.entity_by_uuid(h,EntityUuid(u)));if owner.is_some_and(|o|o.is_alive(h)==Some(false)){self.finish(h,e);continue;}s.age+=1;
   let mut to=p;
   if !s.stuck{
    let overlap=l.entities_in(h,[p[0]-0.175,p[1],p[2]-0.175],[p[0]+0.175,p[1]+0.35,p[2]+0.175]).unwrap_or_default().into_iter().filter(|&t|valid(h,t,owner)).min_by(|a,b|distance(p,a.position(h).unwrap_or(p)).total_cmp(&distance(p,b.position(h).unwrap_or(p))));
    if let Some(t)=overlap{self.hit(h,e,l,owner,t,s);continue;}
    let next=std::array::from_fn(|i|p[i]+s.velocity[i]);
    if p!=next{
     if !l.is_loaded(h,next.map(|v|v.floor()as i32)){self.finish(h,e);continue;}
     let block=match l.clip_typed(h,p,next,ClipBlock::Collider,ClipFluid::None,CollisionContext::Entity(e)){Ok(ClipOutcome::Hit(b))=>Some(b.location),Ok(ClipOutcome::Miss)=>None,_=>{self.finish(h,e);continue;}};
     let hit=l.ray_trace_entities(h,p,next,0.175,Some(e)).unwrap_or_default().into_iter().filter(|x|valid(h,x.entity,owner)&&block.is_none_or(|b|x.distance<=distance(p,b))).min_by(|a,b|a.distance.total_cmp(&b.distance));
     if let Some(hit)=hit{self.hit(h,e,l,owner,hit.entity,s);continue;}
     if let Some(b)=block{impact_sound(h,e,s);s.stuck=true;s.power=[0.;3];s.velocity=[0.;3];to=b;}else{to=next;}
    }
    if !s.stuck{let wet=l.fluid_state(h,p.map(|x|x.floor()as i32)).is_some_and(|f|matches!(f.fluid.id(h).as_str(),"minecraft:water"|"minecraft:flowing_water"));s.velocity=next_velocity(s.velocity,s.power,wet,s.kelp);if distance(s.velocity,[0.;3])>1e-8{s.rotation=rotation(s.velocity);}}
    if p!=to{let _=e.teleport_to(h,to,Some(s.rotation));}
   }
   let cache=self.visuals.lock().unwrap().get(&id).copied().filter(|(v,_,_)|matches!(h.entity_residency(*v),EntityResidency::InPlace));
   let old=cache.map(|(v,_,_)|v).or_else(||s.visual.and_then(|u|l.entity_by_uuid(h,EntityUuid(u))));
   if let Some(v)=old.or_else(||e.known_uuid(h).and_then(|u|visual_bridge::spawn_kind(h,l,to,visual(s),u))){
    if cache.is_none_or(|(_,p,r)|p!=to||r!=s.rotation){let _=v.teleport_to(h,to,Some(s.rotation));}
    s.visual=v.known_uuid(h);self.visuals.lock().unwrap().insert(id,(v,to,s.rotation));
    if cache.is_none()||s.age%20==0{visual_bridge::broadcast_kind(h,v,visual(s),i32::from(s.age));}
   }
   let _=SAVE.set(h.attachments(),holder,s);
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn motion_and_poison(){let p=power([3.,4.,0.]).unwrap();assert!((p[0]-0.06).abs()<1e-12);assert!((p[1]-0.08).abs()<1e-12);assert_eq!(next_velocity([0.;3],p,false,false),p);assert!((next_velocity(p,p,true,false)[0]-0.096).abs()<1e-12);assert_eq!(next_velocity(p,p,true,true),next_velocity(p,p,false,false));assert_eq!([0,1,2,3].map(poison_ticks),[0,0,160,320]);}#[test]fn persistence(){let s=Saved{age:120,owner:Some(2),visual:Some(3),rotation:[20.,10.],stuck:true,kelp:true,..blank()};assert_eq!(decode(&encode(&s).unwrap()).unwrap(),s);}}
