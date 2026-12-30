//! Mossy Skeleton: original skeleton combat on the pinned SDK's mob harness.
//! Native arrows are spawned with fixed numeric parameters and retain gravity.
use mod_api::*;
use std::{collections::HashMap,sync::{Mutex,atomic::{AtomicU32,Ordering}}};
pub const KIND:&str="dungeons_mobs:mossy_skeleton";
pub const BOW_IDLE:u8=4;pub const BOW_DRAW:u8=5;
const ARROW_PREFIX:&str="dm_mossy_poison_";
#[derive(Clone,Copy)]struct State{control:crate::caster_control::Control,windup:i32,cooldown:i32,seed:u64,sun_seed:u64,equip:bool,bow:bool,sync:u8}
#[derive(Default)]pub struct Mossy{active:Mutex<HashMap<u32,State>>,arrows:Mutex<HashMap<u32,i32>>,hits:Mutex<Vec<(u32,i32)>>,retaliation:Mutex<HashMap<u32,u32>>,authorized:AtomicU32}
fn rand(s:&mut u64)->f64{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((*s>>11)as f64+1.)/(1u64<<53)as f64}
fn poison(d:&str)->i32{match d{"normal"=>80,"hard"=>160,_=>0}}
fn cadence(d:&str)->i32{if d=="hard"{20}else{40}}
fn difficulty(d:&str)->f64{match d{"easy"=>1.,"normal"=>2.,"hard"=>3.,_=>0.}}
fn distance(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
pub(crate) fn shoot_arrow(h:&mut dyn ServerHost,e:EntityRef,t:EntityRef,d:&str,seed:&mut u64,poison_ticks:i32,sound:&str,crossbow:bool)->bool{
 let(Some(p),Some(q),Some(uuid))=(e.eye_position(h),t.position(h),e.known_uuid(h))else{return false;};
 let p=[p[0],p[1]-0.1,p[2]];let hgt=t.dimensions(h).map(|a|a[1]as f64).unwrap_or(1.8);
 let dx=q[0]-p[0];let dz=q[2]-p[2];let dy=q[1]+hgt/3.-p[1]+dx.hypot(dz)*0.2;
 let n=dx.hypot(dy).hypot(dz);if !n.is_finite()||n<1e-6{return false;}
 let spread=0.0172275*(14.-difficulty(d)*4.);let v=[dx,dy,dz].map(|k|(k/n+(rand(seed)-rand(seed))*spread)*1.6);
 let yaw=180.+dx.atan2(dz).to_degrees();let pitch=dy.atan2(dx.hypot(dz)).to_degrees();
 let illusion=e.kind(h).map(|k|k.id(h)).as_deref()==Some("dungeons_mobs:illusioner_clone");let damage=if illusion{((rand(seed)-rand(seed))*0.57425+difficulty(d)*0.11).max(0.)}else if crossbow{2.}else{(2.+(rand(seed)-rand(seed))*0.25+difficulty(d)*0.11).max(0.0)};
 let owner=[(uuid>>96)as i32,(uuid>>64)as i32,(uuid>>32)as i32,uuid as i32];
 let marker=if illusion{"dm_illusioner_clone_arrow".to_owned()}else{format!("{}{}",ARROW_PREFIX,poison_ticks)};let cmd=format!("summon minecraft:arrow {:.6} {:.6} {:.6} {{Motion:[{:.6}d,{:.6}d,{:.6}d],Rotation:[{:.6}f,{:.6}f],pickup:0b,damage:{:.6}d,Owner:[I;{},{},{},{}],Tags:[\"{}\"]}}",p[0],p[1],p[2],v[0],v[1],v[2],yaw,pitch,damage,owner[0],owner[1],owner[2],owner[3],marker);
 if e.run_command_silent(h,&cmd,PermissionLevel::Gamemasters){let _=e.play_sound(h,sound,1.,(1./(rand(seed)*0.4+0.8))as f32);true}else{false}
}
impl Mossy{
 pub fn join(&self,h:&mut dyn ServerHost,ev:&EntityJoinLevelEvent){
  if ev.kind==KIND{self.active.lock().unwrap().insert(ev.entity,State{control:Default::default(),windup:0,cooldown:0,seed:ev.entity as u64+54871,sun_seed:ev.entity as u64+0xfacada,equip:!ev.loaded_from_disk,bow:false,sync:0});}
  else if ev.kind=="minecraft:arrow"{if let Some(a)=h.entity(ev.entity){if let Some(t)=a.tags(h).unwrap_or_default().iter().find_map(|t|t.strip_prefix(ARROW_PREFIX).and_then(|v|v.parse::<i32>().ok())){self.arrows.lock().unwrap().insert(ev.entity,t.clamp(0,160));}}}
 }
 pub fn leave(&self,id:u32,kind:&str){if kind==KIND{self.active.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}else if kind=="minecraft:arrow"{self.arrows.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.active.lock().unwrap().clear();self.arrows.lock().unwrap().clear();self.hits.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();}
 pub fn cancel_native_attack(&self,id:u32)->bool{self.authorized.load(Ordering::Relaxed)!=id&&self.active.lock().unwrap().contains_key(&id)}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!=KIND{return;}if let Some(s)=self.active.lock().unwrap().get(&e.entity).copied(){if let Some(p)=h.player(e.player){crate::caster_visual::send(h,p,e.entity,if s.windup>0{BOW_DRAW}else if s.bow{BOW_IDLE}else{0},if s.windup>0{s.windup}else{3});}}}
 pub fn damage(&self,ev:&LivingDamagePostEvent){
  if ev.container.health_damage()<=0.{return;}
  let victim=ev.entity as u32;if ev.source.causing>0&&self.active.lock().unwrap().contains_key(&victim){self.retaliation.lock().unwrap().insert(victim,ev.source.causing as u32);}
  if ev.source.direct>0{if let Some(t)=self.arrows.lock().unwrap().get(&(ev.source.direct as u32)).copied(){if t>0{self.hits.lock().unwrap().push((victim,t));}}}
 }
 pub fn tick(&self,h:&mut dyn ServerHost){
  for(id,ticks)in std::mem::take(&mut *self.hits.lock().unwrap()){if let Some(t)=h.entity(id).and_then(|e|h.living(e)){if let Some(key)=h.effect_key("minecraft:poison"){let _=t.add_effect(h,&ActiveEffect::new(key,ticks,0,false,true,true));}}}
  let states:Vec<_>=self.active.lock().unwrap().iter().map(|(&id,&s)|(id,s)).collect();
  for(id,mut s)in states{
   let Some(e)=h.entity(id)else{continue;};let(Some(m),Some(l),Some(level),Some(p))=(h.mob(e),h.living(e),e.level(h),e.position(h))else{continue;};
   if e.is_alive(h)!=Some(true){continue;}
   if s.equip{if l.equipment(h,EquipmentSlot::MainHand).is_none(){if let Ok(n)=Identifier::parse("minecraft:bow"){if let Some(stack)=h.item_key(&n).and_then(|k|ItemStack::new(k,1)){let _=l.set_equipment(h,EquipmentSlot::MainHand,Some(stack));}}}s.equip=false;}
   if !s.control.initialize(h,e,m){if let Some(x)=self.active.lock().unwrap().get_mut(&id){*x=s;}continue;}
   crate::casters::sunlight(h,level,e,l,&mut s.sun_seed);
   let attacker=self.retaliation.lock().unwrap().remove(&id);let target=s.control.update(h,e,m,l,level,p,false,attacker);
   let before=s.windup;let before_bow=s.bow;s.sync=s.sync.saturating_sub(1);s.cooldown=(s.cooldown-1).max(0);
   let bow=l.equipment(h,EquipmentSlot::MainHand).is_some_and(|x|x.item().id(h)=="minecraft:bow");s.bow=bow;
   if let Some(t)=target{let t=t.entity();if let Some(q)=t.position(h){let dist=distance(p,q);let los=l.has_line_of_sight(h,t)==Some(true);let d=level.difficulty(h).unwrap_or("easy");
    if bow&&dist<=15.&&los&&s.cooldown==0{
     let _=m.stop(h);s.windup+=1;let yaw=(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32;let _=e.set_rotation(h,yaw,0.);
     if s.windup>=20{let _=shoot_arrow(h,e,t,d,&mut s.seed,poison(d),"dungeons_mobs:entity.mossy_skeleton.shoot",false);s.windup=0;s.cooldown=cadence(d);}
    }else if !bow&&dist<=2.1&&s.cooldown==0{
     self.authorized.store(id,Ordering::Relaxed);let hit=t.hurt(h,"minecraft:mob_attack",2.,Some(e),Some(e))==Some(true);self.authorized.store(0,Ordering::Relaxed);
     if hit{if let(Some(l),Some(key))=(h.living(t),h.effect_key("minecraft:poison")){let n=poison(d);if n>0{let _=l.add_effect(h,&ActiveEffect::new(key,n,0,false,true,true));}}}s.cooldown=20;s.windup=0;
    }else{s.windup=0;}
   }}else{s.windup=0;}
   if before_bow!=bow||(before==0)!=(s.windup==0)||s.sync==0{crate::caster_visual::broadcast(h,e,if s.windup>0{BOW_DRAW}else if bow{BOW_IDLE}else{0},if s.windup>0{s.windup}else if before>0{0}else{3});s.sync=10;}
   s.control.navigate(h,m,level,p,target,false,s.windup>0,Some(if bow{15.}else{1.5}));
   if let Some(x)=self.active.lock().unwrap().get_mut(&id){*x=s;}
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn poison_and_draw_rules(){assert_eq!([poison("easy"),poison("normal"),poison("hard")],[0,80,160]);assert_eq!([cadence("easy"),cadence("normal"),cadence("hard")],[40,40,20]);}}


