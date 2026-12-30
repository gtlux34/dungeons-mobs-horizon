//! Authoritative Necromancer spell/AI state. Auxiliary effects are independent
//! registered entities, with their own persistence, contact and delayed spawning.
use mod_api::*;
use crate::{caster_control::Control,necromancer_aux::Auxiliaries,necromancer_mechanics as rules,drowned_necromancer_mechanics as dr,drowned_aux::DrownedAux};
use std::{collections::HashMap,sync::Mutex};
pub const KIND:&str="dungeons_mobs:necromancer";pub const DROWNED:&str="dungeons_mobs:drowned_necromancer";const DGEAR:[(EquipmentSlot,&str,u8);4]=[(EquipmentSlot::Head,"dungeons_mobs:drowned_necromancer_helmet",1),(EquipmentSlot::Chest,"dungeons_mobs:drowned_necromancer_chestplate",2),(EquipmentSlot::Legs,"dungeons_mobs:drowned_necromancer_leggings",4),(EquipmentSlot::MainHand,"dungeons_mobs:necromancer_trident",8)];
const STAFF:&str="dungeons_mobs:necromancer_staff";
const GEAR:[(EquipmentSlot,&str,u8);4]=[(EquipmentSlot::Head,"dungeons_mobs:necromancer_helmet",1),(EquipmentSlot::Chest,"dungeons_mobs:necromancer_chestplate",2),(EquipmentSlot::Legs,"dungeons_mobs:necromancer_leggings",4),(EquipmentSlot::MainHand,STAFF,8)];
#[derive(Clone,Copy,PartialEq)]struct Saved{mode:u8,age:u8,cooldown:u16,storm_wait:u16,wet_wait:u16,seed:u64,owned:[Option<u128>;rules::SUMMON_CAP]}
fn blank()->Saved{Saved{mode:0,age:0,cooldown:0,storm_wait:0,wet_wait:0,seed:0,owned:[None;rules::SUMMON_CAP]}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();for(k,v)in[("Mode",i32::from(s.mode)),("Age",i32::from(s.age)),("Cooldown",i32::from(s.cooldown)),("StormWait",i32::from(s.storm_wait)),("WetWait",i32::from(s.wet_wait))]{n.insert(k.into(),Tag::Int(v));}n.insert("Seed".into(),Tag::Long(s.seed as i64));n.insert("Owned".into(),Tag::List(s.owned.iter().flatten().map(|u|Tag::String(format!("{u:032x}").as_str().into())).collect()));Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let mut s=blank();let i=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};s.mode=i("Mode").clamp(0,7)as u8;s.age=i("Age").clamp(0,if matches!(s.mode,1|3|4|5){45}else if matches!(s.mode,6|7){40}else{20})as u8;s.cooldown=i("Cooldown").clamp(0,449)as u16;s.storm_wait=i("StormWait").clamp(0,399)as u16;s.wet_wait=i("WetWait").clamp(0,20)as u16;s.seed=match n.get(&"Seed".into()){Some(Tag::Long(t))=>*t as u64,_=>0};if let Some(Tag::List(l))=n.get(&"Owned".into()){for (i,x) in l.iter().take(rules::SUMMON_CAP).enumerate(){if let Tag::String(t)=x{s.owned[i]=t.to_string().ok().and_then(|u|u128::from_str_radix(&u,16).ok());}}}Ok(s)}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"necromancer_cast",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct State{s:Saved,control:Control,equip:bool,restore:bool,drowned:bool,swim:bool,flags:u8,sync:u8,owner:Option<u128>}
#[derive(Default)]pub struct Necromancers{states:Mutex<HashMap<u32,State>>,retaliation:Mutex<HashMap<u32,u32>>,minions:Mutex<HashMap<u32,(u128,u128)>>,changes:Mutex<HashMap<u128,Vec<(u128,Option<u128>)>>>}
fn roll(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*s>>32)as u32}
fn packet(s:State)->(u8,i32){(64|(s.flags<<2)|s.s.mode,i32::from(s.s.age))}
fn path_clear(h:&dyn Host,level:LevelRef,from:[f64;3],target:[f64;3])->bool{matches!(level.clip_typed(h,from,target,ClipBlock::Collider,ClipFluid::None,CollisionContext::Empty),Ok(ClipOutcome::Miss))}
fn summon_pos(h:&dyn Host,level:LevelRef,owner:EntityRef,pos:[f64;3],target:EntityRef,seed:&mut u64)->Option<[f64;3]>{
 let eye=target.eye_position(h)?;
 // Try original wide range, near range, then owner position; search a bounded
 // vertical interval so the portal never appears inside solid terrain or in the air.
 for range in [3i32,1,0]{let off=|s:&mut u64|if range==0{0}else{(roll(s)%(2*range+1)as u32)as i32-range};let x=pos[0].floor()as i32+off(seed);let z=pos[2].floor()as i32+off(seed);let y=pos[1].floor()as i32;
  for dy in [0,-1,1,-2,2]{let p=[x as f64+0.5,(y+dy)as f64,z as f64+0.5];let b=[x,y+dy,z];if !level.is_loaded(h,b)||level.block_face_sturdy(h,[x,b[1]-1,z],BlockFace::Up,SupportType::Full)!=Some(true){continue;}let a=[p[0]-0.3,p[1],p[2]-0.3,p[0]+0.3,p[1]+2.,p[2]+0.3];if level.no_collision(h,Some(owner),a)==Some(true)&&path_clear(h,level,[p[0],p[1]+1.,p[2]],eye){return Some(p);}
  }
 }None
}
fn equip(h:&mut dyn ServerHost,l:LivingRef,slot:EquipmentSlot,id:&str){if l.equipment(h,slot).is_none(){if let Some(st)=Identifier::parse(id).ok().and_then(|k|h.item_key(&k)).and_then(|i|ItemStack::new(i,1)){let _=l.set_equipment(h,slot,Some(st));}}}
impl Necromancers{
 pub fn join(&self,h:&dyn ServerHost,e:&EntityJoinLevelEvent){
  if matches!(e.kind,KIND|DROWNED){log::debug!("DM Necromancer joined {}",e.entity);let mut s=blank();s.seed=e.entity as u64+0x442912;self.states.lock().unwrap().insert(e.entity,State{s,control:Default::default(),equip:!e.loaded_from_disk,restore:e.loaded_from_disk,drowned:e.kind==DROWNED,swim:false,flags:15,sync:0,owner:None});}
  else if matches!(e.kind,"minecraft:zombie"|"minecraft:skeleton"|"minecraft:drowned"|"dungeons_mobs:sunken_skeleton"){if let Some(a)=h.entity(e.entity){if let(Some(u),Some(owner))=(a.known_uuid(h),a.tags(h).unwrap_or_default().iter().find_map(|s|s.strip_prefix("dm_necro_owner_").and_then(|x|u128::from_str_radix(x,16).ok()))){self.minions.lock().unwrap().insert(e.entity,(owner,u));}}}
 }
 pub fn leave(&self,e:&EntityLeaveLevelEvent){if matches!(e.kind,KIND|DROWNED){let old=self.states.lock().unwrap().remove(&e.entity);self.retaliation.lock().unwrap().remove(&e.entity);if e.reason.should_destroy(){if let Some(owner)=old.and_then(|s|s.owner){self.changes.lock().unwrap().remove(&owner);self.minions.lock().unwrap().retain(|_,(u,_)|*u!=owner);}}}else{let old=self.minions.lock().unwrap().remove(&e.entity);if e.reason.should_destroy(){if let Some((owner,u))=old{self.record_change(owner,u,None);}}}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();self.minions.lock().unwrap().clear();self.changes.lock().unwrap().clear();}
 pub fn cancel_native(&self,id:u32)->bool{self.states.lock().unwrap().contains_key(&id)}
 pub fn hurt(&self,id:u32,by:u32){if id!=by&&self.states.lock().unwrap().contains_key(&id){self.retaliation.lock().unwrap().insert(id,by);}}
 pub fn track(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if !matches!(e.kind,KIND|DROWNED){return;}if let(Some(s),Some(p))=(self.states.lock().unwrap().get(&e.entity).copied(),h.player(e.player)){if s.drowned{crate::caster_visual::mage_send(h,p,e.entity,s.flags,s.s.mode,u16::from(s.s.age));}else{let(m,a)=packet(s);crate::caster_visual::send(h,p,e.entity,m,a);}}}
 fn record_change(&self,owner:u128,old:u128,next:Option<u128>){let mut all=self.changes.lock().unwrap();if !all.contains_key(&owner)&&all.len()>=4096{return;}let entries=all.entry(owner).or_default();if let Some(e)=entries.iter_mut().find(|x|x.0==old){if e.1.is_none(){e.1=next;}}else if entries.len()<rules::SUMMON_CAP*2{entries.push((old,next));}}
 pub fn tick(&self,h:&mut dyn ServerHost,aux:&Auxiliaries,drowned_aux:&DrownedAux){
  for(owner,old,next)in aux.finished(){self.record_change(owner,old,next);}
  let list:Vec<_>=self.states.lock().unwrap().iter().map(|(&id,&s)|(id,s)).collect();
  for(id,mut st)in list{
   let Some(e)=h.entity(id)else{continue;};let(Some(m),Some(l),Some(level),Some(pos))=(h.mob(e),h.living(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}
   let Some(owner)=e.known_uuid(h)else{continue;};st.owner=Some(owner);
   let gear:&[(EquipmentSlot,&str,u8)]=if st.drowned{&DGEAR}else{&GEAR};if st.equip{for &(slot,item,_)in gear{log::debug!("DM Necromancer equip {item}");equip(h,l,slot,item);}st.equip=false;}
   let holder=Holder::Entity(id);if st.restore{if let Ok(s)=SAVE.get(h.attachments(),holder){if s.seed!=0{st.s=s;}}st.restore=false;}
   let previous=st.s;let before_flags=st.flags;let (before_mode,_)=packet(st);st.sync=st.sync.saturating_sub(1);if st.sync==0{st.flags=0;for &(slot,item,flag)in gear{if l.equipment(h,slot).is_some_and(|i|i.item().id(h)==item){st.flags|=flag;}}}
   if let Some(changes)=self.changes.lock().unwrap().remove(&owner){for(old,next)in changes{if let Some(i)=st.s.owned.iter().position(|&v|v==Some(old)){st.s.owned[i]=next;if let Some(u)=next{if let Some(e)=level.entity_by_uuid(h,EntityUuid(u)){self.minions.lock().unwrap().insert(e.id(),(owner,u));}}}}}
   for slot in &mut st.s.owned{if let Some(u)=*slot{if let Some(a)=level.entity_by_uuid(h,EntityUuid(u)){if a.is_alive(h)==Some(false)&&a.kind(h).is_some_and(|k|matches!(k.id(h).as_str(),"minecraft:zombie"|"minecraft:skeleton"|"minecraft:drowned"|"dungeons_mobs:sunken_skeleton")){*slot=None;}}}}
   if st.control.initialize(h,e,m){
    let by=self.retaliation.lock().unwrap().remove(&id);
    let t=st.control.update(h,e,m,l,level,pos,false,by);
    if st.drowned{drowned_tick(h,&mut st,e,m,l,level,pos,t,aux,drowned_aux);}else{
    st.s.cooldown=st.s.cooldown.saturating_sub(1);
    if st.s.mode==0{if let Some(target)=t.map(|x|x.entity()){if let Some(p)=target.position(h){
     let distance=(p[0]-pos[0]).hypot(p[1]-pos[1]).hypot(p[2]-pos[2]);if let Some(spell)=rules::choose_spell(distance,l.has_line_of_sight(h,target)==Some(true),st.s.cooldown){
      if m.ai_paused(h)!=Some(true)&&m.set_ai_paused(h,true).is_ok(){st.s.mode=if spell==rules::Spell::Summon{1}else{2};st.s.age=0;let _=m.stop(h);if st.s.mode==1{let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.prepare_summon",1.,1.);}}
     }
    }}}
    if st.s.mode!=0{
     st.s.age=st.s.age.saturating_add(1);
     if let Some(target)=t.map(|v|v.entity()){if let Some(q)=target.position(h){let yaw=(-(q[0]-pos[0])).atan2(q[2]-pos[2]).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);
      if st.s.mode==1&&rules::summon_action(st.s.age,if matches!(st.s.age,32|38){roll(&mut st.s.seed)%2==0}else{false}){if let Some(i)=st.s.owned.iter().position(Option::is_none){if let Some(p)=summon_pos(h,level,e,pos,target,&mut st.s.seed){let skeleton=roll(&mut st.s.seed)%2==0;if let Some(uuid)=aux.spawn(h,level,e,target,p,None,skeleton){st.s.owned[i]=Some(uuid);let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.summon",1.,1.);}}}}
      if st.s.mode==2&&st.s.age==rules::SHOT_ACTION{
       let a=f64::from(yaw).to_radians();let p=[pos[0]+0.3*a.cos()-0.5*a.sin(),pos[1]+1.5,pos[2]+0.3*a.sin()+0.5*a.cos()];let ty=q[1]+target.dimensions(h).map_or(1.08,|v|f64::from(v[1])*0.6);
       if let Some(power)=rules::initial_power([q[0]-p[0],ty-p[1],q[2]-p[2]]){let _=aux.spawn(h,level,e,target,p,Some(power),false);let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.shoot",1.,1.);}
      }
     }}
     if st.s.age>=(if st.s.mode==1{rules::Spell::Summon}else{rules::Spell::Shoot}).duration(){if st.s.mode==1{st.s.cooldown=rules::next_summon_cooldown(roll(&mut st.s.seed));}st.s.mode=0;st.s.age=0;let _=m.set_ai_paused(h,false);}
    }
    st.control.necromancer_navigate(h,e,m,level,pos,t,st.s.mode!=0);}
   }
   let(mode,age)=packet(st);if st.drowned{if st.s.mode!=previous.mode||st.flags!=before_flags||st.sync==0{crate::caster_visual::mage_broadcast(h,e,st.flags,st.s.mode,u16::from(st.s.age));st.sync=10;}}else if mode!=before_mode||st.sync==0{crate::caster_visual::broadcast(h,e,mode,age);st.sync=10;}
   if previous!=st.s{let _=SAVE.set(h.attachments(),holder,st.s);}if let Some(s)=self.states.lock().unwrap().get_mut(&id){*s=st;}
  }
 }
}
fn drowned_pos(h:&dyn Host,l:LevelRef,owner:EntityRef,at:[f64;3],target:EntityRef,seed:&mut u64,water:bool)->Option<[f64;3]>{let eye=target.eye_position(h)?;let base=at.map(|v|v.floor()as i32);for range in [5i32,2,0]{let off=|s:&mut u64|if range==0{0}else{(roll(s)%(2*range+1)as u32)as i32-range};let x=base[0]+off(seed);let z=base[2]+off(seed);for dy in [0,-1,1,-2,2]{let y=base[1]+dy;let b=[x,y,z];if !l.is_loaded(h,b){continue;}let in_water=l.fluid_state(h,b).is_some_and(|f|matches!(f.fluid.id(h).as_str(),"minecraft:water"|"minecraft:flowing_water"));if water!=in_water{continue;}if !water&&l.block_face_sturdy(h,[x,y-1,z],BlockFace::Up,SupportType::Full)!=Some(true){continue;}let p=[x as f64+0.5,y as f64,z as f64+0.5];if l.no_collision(h,Some(owner),[p[0]-0.3,p[1],p[2]-0.3,p[0]+0.3,p[1]+2.,p[2]+0.3])==Some(true)&&path_clear(h,l,[p[0],p[1]+1.,p[2]],eye){return Some(p);}}}None}
pub(crate) fn storm_pos(h:&dyn Host,l:LevelRef,at:[f64;3],range:i32,seed:&mut u64)->Option<[f64;3]>{let p=at.map(|v|v.floor()as i32);let x=p[0]+(roll(seed)%(2*range)as u32)as i32-range;let z=p[2]+(roll(seed)%(2*range)as u32)as i32-range;for y in (p[1]-64..=p[1]).rev(){if !l.is_loaded(h,[x,y,z]){break;}if l.block_face_sturdy(h,[x,y,z],BlockFace::Up,SupportType::Full)==Some(true){return Some([x as f64,y as f64+1.,z as f64]);}if l.block_face_sturdy(h,[x,y-1,z],BlockFace::Up,SupportType::Full)==Some(true){return Some([x as f64,y as f64,z as f64]);}}None}
fn gaussian(seed:&mut u64)->f64{let x=(f64::from(roll(seed))+1.)/(f64::from(u32::MAX)+2.);let y=f64::from(roll(seed))/f64::from(u32::MAX);(-2.*x.ln()).sqrt()*(std::f64::consts::TAU*y).cos()}
fn drowned_tick(h:&mut dyn ServerHost,st:&mut State,e:EntityRef,m:MobRef,l:LivingRef,level:LevelRef,pos:[f64;3],t:Option<LivingRef>,aux:&Auxiliaries,drowned_aux:&DrownedAux){
 let water=e.is_in_water(h)==Some(true);let b=pos.map(|v|v.floor()as i32);let rain=level.is_raining_at(h,b)==Some(true)||level.is_raining_at(h,[b[0],b[1]+2,b[2]])==Some(true);let medium=dr::Medium::from_state(water,rain);if water&&e.air_supply(h).is_some_and(|a|a<250){let _=e.set_air_supply(h,300);}let swim=water&&t.is_some_and(|t|t.entity().is_in_water(h)==Some(true));if swim!=st.swim||st.sync==0&&e.no_gravity(h)!=Some(swim){let _=e.set_no_gravity(h,swim);let _=e.set_swimming(h,swim);st.swim=swim;}
 st.s.cooldown=st.s.cooldown.saturating_sub(1);st.s.storm_wait=st.s.storm_wait.saturating_sub(1);st.s.wet_wait=st.s.wet_wait.saturating_sub(1);
 if let Some(target)=t.map(|t|t.entity()){if let Some(q)=target.position(h){let dist=(q[0]-pos[0]).hypot(q[1]-pos[1]).hypot(q[2]-pos[2]);let los=l.has_line_of_sight(h,target)==Some(true);
  if st.s.mode==0{let mode=if st.s.cooldown==0&&los&&st.s.owned.iter().any(Option::is_none){if water{3}else{1}}else if st.s.storm_wait==0&&dr::can_storm(medium,dist,los){if water{4}else{5}}else if dr::can_shoot(medium,dist,los)&&(!water||st.s.wet_wait==0){match medium{dr::Medium::Land=>2,dr::Medium::Water=>6,dr::Medium::Rain=>7}}else{0};if mode!=0&&m.set_ai_paused(h,true).is_ok(){st.s.mode=mode;st.s.age=0;let _=m.stop(h);match mode{1=>{let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.prepare_summon",1.,1.);},3=>{let _=e.play_sound(h,"dungeons_mobs:entity.drowned_necromancer.strong_attack",1.,1.);},6=>{let _=e.play_sound(h,"dungeons_mobs:entity.drowned_necromancer.steam_missile",1.5,1.);},_=>{}}}}
  if st.s.mode!=0{st.s.age=st.s.age.saturating_add(1);let age=u16::from(st.s.age);let yaw=(-(q[0]-pos[0])).atan2(q[2]-pos[2]).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);if water{if let Some(v)=e.velocity(h){let _=e.set_velocity(h,v.map(|x|x*0.6));}}
   let count=match st.s.mode{1=>u8::from(dr::land_summon(age,roll(&mut st.s.seed)%2==0)),3=>dr::water_summon(age),_=>0};for _ in 0..count{let Some(i)=st.s.owned.iter().position(Option::is_none)else{break;};if let Some(p)=drowned_pos(h,level,e,pos,target,&mut st.s.seed,st.s.mode==3){let sunken=roll(&mut st.s.seed)%2==0;if let Some(u)=aux.spawn_drowned_spot(h,level,e,target,p,sunken){st.s.owned[i]=Some(u);let _=e.play_sound(h,if st.s.mode==3{"dungeons_mobs:entity.drowned_necromancer.summon"}else{"dungeons_mobs:entity.necromancer.summon"},1.,1.);}}}
   if matches!(st.s.mode,4|5){let med=if st.s.mode==4{dr::Medium::Water}else{dr::Medium::Rain};if age==dr::STORM_CAST_FIRST{let _=e.play_sound(h,"dungeons_mobs:entity.drowned_necromancer.prepare_trident_storm",3.,1.);}if dr::storm_cast(med,age,roll(&mut st.s.seed)%2==0){if let Some(p)=storm_pos(h,level,pos,dr::storm_range(med),&mut st.s.seed){let y=(roll(&mut st.s.seed)%360)as f32;let _=drowned_aux.spawn(h,level,e,p,[0.;3],y,true);}}}
   let shoot=match st.s.mode{2=>age==dr::LAND_SHOOT_ACTION,6=>dr::WATER_SHOOT_ACTIONS.contains(&age),7=>dr::RAIN_SHOOT_ACTIONS.contains(&age),_=>false};if shoot{let a=f64::from(yaw).to_radians();let p=[pos[0]+0.3*a.cos()-0.5*a.sin(),pos[1]+1.5,pos[2]+0.3*a.sin()+0.5*a.cos()];let ty=q[1]+target.dimensions(h).map_or(1.08,|v|f64::from(v[1])*0.6);let delta=[q[0]-p[0],ty-p[1],q[2]-p[2]];if st.s.mode==2{if let Some(power)=rules::initial_power(delta){let _=aux.spawn(h,level,e,target,p,Some(power),false);let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.shoot",1.,1.);}}else{if age==17{let _=e.play_sound(h,"dungeons_mobs:entity.drowned_necromancer.shoot",1.,1.);if st.s.mode==6{let _=e.play_sound(h,"dungeons_mobs:entity.drowned_necromancer.attack",1.5,1.);}}let spread=if st.s.mode==6{[1.25,0.5,1.25]}else{[1.,0.25,1.]};let v=std::array::from_fn(|i|delta[i]+gaussian(&mut st.s.seed)*spread[i]);let _=drowned_aux.spawn(h,level,e,p,v,0.,false);}}
  }
  if st.s.mode==0&&swim&&dist>7.5&&dist.is_finite(){let _=m.stop(h);if let Some(v)=e.velocity(h){let d=[q[0]-pos[0],q[1]-pos[1],q[2]-pos[2]];let _=e.set_velocity(h,std::array::from_fn(|i|(v[i]*0.8+d[i]/dist*0.09).clamp(-0.36,0.36)));}}
 }}
 let duration=match st.s.mode{1|3=>dr::SUMMON_LENGTH,4|5=>dr::STORM_CAST_LENGTH,2=>dr::LAND_SHOOT_LENGTH,6|7=>dr::WET_SHOOT_LENGTH,_=>0};if st.s.mode!=0&&(u16::from(st.s.age)>=duration||t.is_none()){match st.s.mode{1|3=>st.s.cooldown=dr::summon_cooldown(if st.s.mode==3{dr::Medium::Water}else{dr::Medium::Land},roll(&mut st.s.seed)),4|5=>st.s.storm_wait=dr::storm_cooldown(roll(&mut st.s.seed)),6=>st.s.wet_wait=dr::WATER_SHOOT_COOLDOWN,_=>{}}st.s.mode=0;st.s.age=0;let _=m.set_ai_paused(h,false);}if !swim{st.control.navigate(h,m,level,pos,t,false,st.s.mode!=0,Some(7.5));}
}
#[cfg(test)]mod tests{use super::*;#[test]fn saved_state(){let mut s=blank();s.mode=1;s.age=23;s.cooldown=300;s.seed=7;s.owned[0]=Some(42);let b=decode(&encode(&s).unwrap()).unwrap();assert_eq!((b.mode,b.age,b.cooldown,b.seed,b.owned),(1,23,300,7,s.owned));}}
