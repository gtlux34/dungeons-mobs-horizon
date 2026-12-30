//! Native authoritative auxiliary entities for the Necromancer. All gameplay state is
//! on general entities, not their temporary item-display render carrier.
use mod_api::*;
use std::{collections::HashMap,sync::Mutex};
use crate::{necromancer_mechanics as rules,visual_bridge::{self,Visual}};
pub const ORB:&str="dungeons_mobs:necromancer_orb";
pub const SPOT:&str="dungeons_mobs:summon_spot";
#[derive(Clone,Copy,Debug)]
struct Aux{age:u16,vanish:Option<u8>,owner:Option<u128>,target:Option<u128>,visual:Option<u128>,power:[f64;3],velocity:[f64;3],skeleton:bool,summon_kind:u8,spot_type:u8,mage_clone:bool}
fn blank()->Aux{Aux{age:0,vanish:None,owner:None,target:None,visual:None,power:[0.;3],velocity:[0.;3],skeleton:false,summon_kind:0,spot_type:2,mage_clone:false}}
fn encode(a:&Aux)->Result<Compound,AttachmentError>{
 let mut n=Compound::new();n.insert("Age".into(),Tag::Int(i32::from(a.age)));n.insert("Vanish".into(),Tag::Int(a.vanish.map(i32::from).unwrap_or(-1)));n.insert("Skeleton".into(),Tag::Byte(i8::from(a.skeleton)));n.insert("SummonKind".into(),Tag::Int(i32::from(a.summon_kind)));n.insert("SpotType".into(),Tag::Int(i32::from(a.spot_type)));n.insert("MageClone".into(),Tag::Byte(i8::from(a.mage_clone)));
 for(k,u)in [("Owner",a.owner),("Target",a.target),("Visual",a.visual)]{if let Some(u)=u{n.insert(k.into(),Tag::String(format!("{u:032x}").as_str().into()));}}
 for (k,v) in [("Power",a.power),("Velocity",a.velocity)]{n.insert(k.into(),Tag::List(v.into_iter().map(|x|Tag::Double(x.to_bits())).collect()));}Ok(n)
}
fn decode(n:&Compound)->Result<Aux,AttachmentError>{
 let i=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};
 let uuid=|k:&str|match n.get(&k.into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|x|u128::from_str_radix(&x,16).ok()),_=>None};
 let vec=|k:&str|{let mut a=[0.;3];if let Some(Tag::List(l))=n.get(&k.into()){for(j,t)in l.iter().take(3).enumerate(){if let Tag::Double(v)=t{let f=f64::from_bits(*v);a[j]=if f.is_finite(){f.clamp(-2.,2.)}else{0.};}}}a};
 let vanish=match n.get(&"Vanish".into()){Some(Tag::Int(t)) if (0..=40).contains(t)=>Some(*t as u8),_=>None};
 Ok(Aux{age:i("Age").clamp(0,240)as u16,vanish,owner:uuid("Owner"),target:uuid("Target"),visual:uuid("Visual"),power:vec("Power"),velocity:vec("Velocity"),skeleton:matches!(n.get(&"Skeleton".into()),Some(Tag::Byte(1))),summon_kind:i("SummonKind").clamp(0,2)as u8,spot_type:match n.get(&"SpotType".into()){Some(Tag::Int(v))=>v.clamp(&0,&3).to_owned()as u8,_=>2},mage_clone:matches!(n.get(&"MageClone".into()),Some(Tag::Byte(1)))})
}
static AUX:AttachmentType<Aux>=AttachmentType{namespace:"dungeons_mobs",name:"necromancer_aux",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct Carrier{e:EntityRef,pos:[f64;3],rotation:[f32;2]}
#[derive(Default)]pub struct Auxiliaries{active:Mutex<HashMap<u32,bool>>,spots:Mutex<HashMap<u32,(u128,u128)>>,mage_spots:Mutex<HashMap<u32,u128>>,carriers:Mutex<HashMap<u32,Carrier>>,retire:Mutex<Vec<EntityRef>>,finished:Mutex<Vec<(u128,u128,Option<u128>)>>,wildfire_finished:Mutex<Vec<(u128,u128,Option<EntityRef>)>>}
fn kind(orb:bool,a:Aux)->Visual{if orb{Visual::Orb}else if a.spot_type==3{Visual::MageSpot}else if a.spot_type==0{Visual::IllusionerSpot}else if a.spot_type==1{Visual::WildfireSpot}else{Visual::SummonSpot}}
fn distance(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn undead(h:&dyn Host,e:EntityRef)->bool{e.kind(h).map(|k|k.id(h)).is_some_and(|k|h.entity_type_in_tag(&k,"minecraft:undead")||matches!(k.as_str(),"minecraft:skeleton"|"minecraft:zombie"|"minecraft:stray"|"minecraft:husk"|"minecraft:drowned"|"dungeons_mobs:necromancer"|"dungeons_mobs:wraith"|"dungeons_mobs:mossy_skeleton"|"dungeons_mobs:sunken_skeleton"|"dungeons_mobs:jungle_zombie"|"dungeons_mobs:frozen_zombie"|"dungeons_mobs:skeleton_vanguard"))}
fn rotation(v:[f64;3])->[f32;2]{[(-v[0]).atan2(v[2]).to_degrees()as f32,(-v[1]).atan2(v[0].hypot(v[2])).to_degrees()as f32]}
pub fn register(r:&mut dyn Registrar){
 r.declare_general_entity("necromancer_orb",GeneralEntityCategory::Misc,0.5,0.5,GeneralSavePolicy::Save,true,8,1,1,&[]).expect("Necromancer orb");
 r.declare_general_entity("summon_spot",GeneralEntityCategory::Misc,1.,2.,GeneralSavePolicy::Save,true,10,3,1,&[]).expect("Necromancer summon spot");
}
impl Auxiliaries{
 pub fn join(&self,id:u32,k:&str){if matches!(k,ORB|SPOT){self.active.lock().unwrap().insert(id,k==ORB);}}
 pub fn leave(&self,id:u32,k:&str,reason:LeaveReason){if matches!(k,ORB|SPOT){self.active.lock().unwrap().remove(&id);self.mage_spots.lock().unwrap().remove(&id);if let Some((owner,spot))=self.spots.lock().unwrap().remove(&id){if reason.should_destroy(){self.finished.lock().unwrap().push((owner,spot,None));}}if let Some(v)=self.carriers.lock().unwrap().remove(&id){if reason.should_destroy(){self.retire.lock().unwrap().push(v.e);}}}}
 pub fn clear(&self){self.active.lock().unwrap().clear();self.spots.lock().unwrap().clear();self.mage_spots.lock().unwrap().clear();self.carriers.lock().unwrap().clear();self.retire.lock().unwrap().clear();self.finished.lock().unwrap().clear();self.wildfire_finished.lock().unwrap().clear();}
 pub fn wildfire_finished(&self)->Vec<(u128,u128,Option<EntityRef>)>{std::mem::take(&mut*self.wildfire_finished.lock().unwrap())} pub fn finished(&self)->Vec<(u128,u128,Option<u128>)>{std::mem::take(&mut*self.finished.lock().unwrap())}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!="minecraft:item_display"{return;}let id=self.carriers.lock().unwrap().iter().find_map(|(&id,v)|(v.e.id()==e.entity).then_some(id));if let(Some(id),Some(p))=(id,h.player(e.player)){if let(Some(orb),Ok(a))=(self.active.lock().unwrap().get(&id).copied(),AUX.get(h.attachments(),Holder::Entity(id))){visual_bridge::send_kind(h,p,e.entity,kind(orb,a),visual_age(a));}}}
 pub fn spawn(&self,h:&mut dyn ServerHost,level:LevelRef,owner:EntityRef,target:EntityRef,pos:[f64;3],power:Option<[f64;3]>,skeleton:bool)->Option<u128>{
  let mut a=blank();a.owner=Some(owner.known_uuid(h)?);a.target=target.known_uuid(h);a.power=power.unwrap_or([0.;3]);a.skeleton=skeleton;
  let orb=power.is_some();let e=level.spawn_entity(h,if orb{ORB}else{SPOT},pos,&EntitySpawn::new(SpawnBody::General))?;
  if AUX.set(h.attachments(),Holder::Entity(e.id()),a).is_err(){let _=e.discard(h);return None;}
  let _=e.set_no_gravity(h,true);let _=e.set_no_physics(h,true);let _=e.set_invulnerable(h,true);
  if orb{let rot=rotation(a.power);let _=e.set_rotation(h,rot[0],rot[1]);}
  let uuid=e.known_uuid(h)?;if !orb{self.spots.lock().unwrap().insert(e.id(),(a.owner?,uuid));}Some(uuid)
 }
 pub fn spawn_drowned_spot(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,target:EntityRef,pos:[f64;3],sunken:bool)->Option<u128>{let u=owner.known_uuid(h)?;let a=Aux{owner:Some(u),target:target.known_uuid(h),summon_kind:if sunken{2}else{1},..blank()};let e=l.spawn_entity(h,SPOT,pos,&EntitySpawn::new(SpawnBody::General))?;if AUX.set(h.attachments(),Holder::Entity(e.id()),a).is_err(){let _=e.discard(h);return None;}let _=e.set_no_gravity(h,true);let _=e.set_no_physics(h,true);let _=e.set_invulnerable(h,true);let uuid=e.known_uuid(h)?;self.spots.lock().unwrap().insert(e.id(),(u,uuid));Some(uuid)}
 pub fn has_mage_spots(&self,owner:u128)->bool{self.mage_spots.lock().unwrap().values().any(|&u|u==owner)}
 pub fn spawn_wildfire_spot(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,target:EntityRef,pos:[f64;3])->Option<u128>{let u=owner.known_uuid(h)?;let a=Aux{owner:Some(u),target:target.known_uuid(h),spot_type:1,..blank()};let e=l.spawn_entity(h,SPOT,pos,&EntitySpawn::new(SpawnBody::General))?;if AUX.set(h.attachments(),Holder::Entity(e.id()),a).is_err(){let _=e.discard(h);return None;}let _=e.set_no_gravity(h,true);let _=e.set_no_physics(h,true);let _=e.set_invulnerable(h,true);let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.summon",1.,1.);e.known_uuid(h)}
 pub fn spawn_mage_spot(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,target:EntityRef,pos:[f64;3],clone:bool)->Option<u128>{
  let u=owner.known_uuid(h)?;let a=Aux{owner:Some(u),target:target.known_uuid(h),spot_type:if owner.kind(h).map(|k|k.id(h)).as_deref()==Some("dungeons_mobs:illusioner"){0}else{3},mage_clone:clone,..blank()};
  let e=l.spawn_entity(h,SPOT,pos,&EntitySpawn::new(SpawnBody::General))?;
  if AUX.set(h.attachments(),Holder::Entity(e.id()),a).is_err(){let _=e.discard(h);return None;}
  let _=e.set_no_gravity(h,true);let _=e.set_no_physics(h,true);let _=e.set_invulnerable(h,true);self.mage_spots.lock().unwrap().insert(e.id(),u);e.known_uuid(h)
 }
 fn finish(&self,h:&mut dyn ServerHost,e:EntityRef,a:Aux,minion:Option<u128>,orb:bool){
  if !orb&&a.spot_type==2{if let(Some(owner),Some(spot))=(a.owner,e.known_uuid(h)){self.finished.lock().unwrap().push((owner,spot,minion));}}
  if let Some(v)=self.carriers.lock().unwrap().remove(&e.id()){let _=v.e.discard(h);}
  let _=e.discard(h);
 }
 pub fn tick(&self,h:&mut dyn ServerHost){
  for e in std::mem::take(&mut*self.retire.lock().unwrap()){let _=e.discard(h);}
  let list:Vec<_>=self.active.lock().unwrap().iter().map(|(&id,&o)|(id,o)).collect();
  for(id,orb) in list{
   let Some(e)=h.entity(id)else{continue;};let(Some(level),Some(pos))=(e.level(h),e.position(h))else{continue;};
   if level.entity_ticking(h,pos.map(|x|x.floor()as i32))==Some(false){continue;}
   let holder=Holder::Entity(id);let Ok(mut a)=AUX.get(h.attachments(),holder)else{continue;};if a.owner.is_none(){self.finish(h,e,a,None,orb);continue;}
   if !orb&&a.age<u16::from(rules::SPOT_SPAWN){if let (Some(owner),Some(uuid))=(a.owner,e.known_uuid(h)){if matches!(a.spot_type,0|3){self.mage_spots.lock().unwrap().insert(id,owner);}else if a.spot_type==2{self.spots.lock().unwrap().insert(id,(owner,uuid));}}}let owner=a.owner.and_then(|u|level.entity_by_uuid(h,EntityUuid(u)));
   a.age=a.age.saturating_add(1);
   let mut p=pos;let mut rot=e.rotation(h).unwrap_or([0.;2]);let mut force_sync=false;
   if orb{
    if owner.is_some_and(|o|o.is_alive(h)==Some(false)){self.finish(h,e,a,None,true);continue;}
    if let Some(v)=a.vanish{if u16::from(v)>=rules::ORB_VANISH_LENGTH-2{self.finish(h,e,a,None,true);continue;}a.vanish=Some(v+1);}
    else if a.age>=rules::ORB_VANISH_AT{a.vanish=Some(0);force_sync=true;}
    else if a.velocity==[0.;3]{a.velocity=rules::orb_velocity(a.velocity,a.power);rot=rotation(a.velocity);}
    else{
     let to=std::array::from_fn(|i|pos[i]+a.velocity[i]);
     let block=match level.clip_typed(h,pos,to,ClipBlock::Collider,ClipFluid::None,CollisionContext::Entity(e)){Ok(ClipOutcome::Hit(b))=>Some((distance(pos,b.location),b.location)),Ok(ClipOutcome::Miss)=>None,_=>{self.finish(h,e,a,None,true);continue;}};
     let hits=level.ray_trace_entities(h,pos,to,0.3,Some(e)).unwrap_or_default();
     let target=hits.into_iter().filter(|x|Some(x.entity)!=owner&&x.entity.is_alive(h)==Some(true)&&h.living(x.entity).is_some()&&!undead(h,x.entity)&&block.is_none_or(|b|x.distance<b.0)).min_by(|a,b|a.distance.total_cmp(&b.distance));
     if let Some(hit)=target{let t=hit.entity;let _=t.hurt(h,if owner.is_some(){"minecraft:indirect_magic"}else{"minecraft:magic"},rules::ORB_DAMAGE,Some(e),owner);if let Some(v)=t.velocity(h){let next=std::array::from_fn(|i|v[i]+a.velocity[i]*2.);let _=t.set_velocity(h,next);}let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.orb_impact",1.,1.);a.vanish=Some(0);a.velocity=[0.;3];p=hit.location;force_sync=true;}
     else if block.is_some(){let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.orb_impact",1.,1.);self.finish(h,e,a,None,true);continue;}
     else{p=to;a.velocity=rules::orb_velocity(a.velocity,a.power);rot=rotation(a.velocity);}
     let _=e.teleport_to(h,p,Some(rot));
    }
   }else if a.age==u16::from(rules::SPOT_SPAWN)&&matches!(a.spot_type,0|3){
    if a.mage_clone{if let Some(o)=owner.filter(|o|o.is_alive(h)==Some(true)){if let Some(m)=level.spawn_mob(h,if a.spot_type==0{"dungeons_mobs:illusioner_clone"}else{"dungeons_mobs:mage_clone"},pos,SpawnReason::MobSummoned){let _=m.add_tag(h,&format!("dm_mage_owner_{:032x}",a.owner.unwrap_or_default()));if let(Some(ol),Some(ml))=(h.living(o),h.living(m)){let hp=ol.health(h);for slot in [EquipmentSlot::Head,EquipmentSlot::Chest,EquipmentSlot::Legs,EquipmentSlot::Feet,EquipmentSlot::MainHand,EquipmentSlot::OffHand]{let stack=ol.equipment(h,slot);let _=ml.set_equipment(h,slot,stack);}if let Some(hp)=hp{let _=ml.set_health(h,hp);}}if let Some(mob)=h.mob(m){let target=a.target.and_then(|u|level.entity_by_uuid(h,EntityUuid(u))).and_then(|t|h.living(t));let _=mob.set_target(h,target);}}}}
   }else if a.age==u16::from(rules::SPOT_SPAWN)&&a.spot_type==1{let mob=owner.filter(|x|x.is_alive(h)==Some(true)).and_then(|_|level.spawn_mob(h,"minecraft:blaze",pos,SpawnReason::MobSummoned));if let Some(m)=mob{let _=m.add_tag(h,&format!("dm_wildfire_owner_{:032x}",a.owner.unwrap_or_default()));if let Some(r)=h.mob(m){let target=a.target.and_then(|u|level.entity_by_uuid(h,EntityUuid(u))).and_then(|t|h.living(t));let _=r.set_target(h,target);}}if let(Some(o),Some(u))=(a.owner,e.known_uuid(h)){self.wildfire_finished.lock().unwrap().push((o,u,mob));}}else if a.age==u16::from(rules::SPOT_SPAWN){
    let mob=level.spawn_mob(h,match a.summon_kind{1=>"minecraft:drowned",2=>"dungeons_mobs:sunken_skeleton",_ if a.skeleton=>"minecraft:skeleton",_=>"minecraft:zombie"},pos,SpawnReason::MobSummoned);
    let minion=mob.and_then(|m|{let uuid=m.known_uuid(h)?;let tag=format!("dm_necro_owner_{:032x}",a.owner?);let _=m.add_tag(h,&tag);if let Some(r)=h.mob(m){let target=a.target.and_then(|u|level.entity_by_uuid(h,EntityUuid(u))).and_then(|t|h.living(t));let _=r.set_target(h,target);}Some(uuid)});
    if let(Some(owner),Some(spot))=(a.owner,e.known_uuid(h)){self.finished.lock().unwrap().push((owner,spot,minion));}
   }else if a.age>=u16::from(rules::SPOT_DESPAWN){self.finish(h,e,a,None,a.age>=u16::from(rules::SPOT_SPAWN));continue;}
   let cache=self.carriers.lock().unwrap().get(&id).copied().filter(|v|matches!(h.entity_residency(v.e),EntityResidency::InPlace));let old=cache.map(|v|v.e).or_else(||a.visual.and_then(|u|level.entity_by_uuid(h,EntityUuid(u))));
   let carrier=if let Some(v)=old{v}else if let Some(v)=e.known_uuid(h).and_then(|u|visual_bridge::spawn_kind(h,level,p,kind(orb,a),u)){a.visual=v.known_uuid(h);v}else{let _=AUX.set(h.attachments(),holder,a);continue;};
   if cache.is_none_or(|v|v.pos!=p||v.rotation!=rot){let _=carrier.teleport_to(h,p,Some(rot));}
   self.carriers.lock().unwrap().insert(id,Carrier{e:carrier,pos:p,rotation:rot});
   if cache.is_none()||force_sync||a.age%10==0{visual_bridge::broadcast_kind(h,carrier,kind(orb,a),visual_age(a));}
   let _=AUX.set(h.attachments(),holder,a);
  }
 }
}
fn visual_age(a:Aux)->i32{a.vanish.map(|v|200+i32::from(v)).unwrap_or(i32::from(a.age))}
#[cfg(test)]mod tests{use super::*;#[test]fn attachment_roundtrip(){let a=Aux{age:35,vanish:Some(12),owner:Some(42),target:Some(47),visual:Some(9),power:[0.1,0.,0.],velocity:[0.4,0.,0.],skeleton:true,summon_kind:0,spot_type:2,mage_clone:false};let b=decode(&encode(&a).unwrap()).unwrap();assert_eq!(b.age,a.age);assert_eq!(b.vanish,a.vanish);assert_eq!(b.owner,a.owner);assert_eq!(b.target,a.target);assert_eq!(b.visual,a.visual);assert_eq!(b.power,a.power);assert_eq!(b.velocity,a.velocity);assert!(b.skeleton);}}

