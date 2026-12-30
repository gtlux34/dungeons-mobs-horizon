//! Sunken Skeleton: server-owned crossbow timing and aquatic locomotion.
use mod_api::*;
use std::{collections::HashMap,sync::{Mutex,atomic::{AtomicU32,Ordering}}};
pub const KIND:&str="dungeons_mobs:sunken_skeleton";
pub const CHARGE:u8=1;pub const READY:u8=2;pub const BOW:u8=4;pub const SWIM:u8=8;
#[derive(Clone,Copy)]struct State{control:crate::caster_control::Control,charge:i32,ready:i32,cooldown:i32,seed:u64,sun:u64,equip:bool,swim:bool,weapon:u8,sync:u8}
#[derive(Default)]pub struct Sunken{states:Mutex<HashMap<u32,State>>,retaliation:Mutex<HashMap<u32,u32>>,authorized:AtomicU32}
fn packet(s:State)->(u8,i32){let mut flags=0;if s.charge>0{flags|=CHARGE;}if s.ready>0{flags|=READY;}if s.weapon==1{flags|=BOW;}if s.swim{flags|=SWIM;} // 16..47 reserved, crossbow presence encoded by +16 via high bit
 // 16 = skeleton with no weapon; 32 = crossbow or bow present
 (if s.weapon!=0{32|flags}else{16|flags},s.charge)
}
fn rand(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*s>>32)as u32}
fn distance(p:[f64;3],q:[f64;3])->f64{(q[0]-p[0]).hypot(q[1]-p[1]).hypot(q[2]-p[2])}
fn swim_to(h:&mut dyn ServerHost,e:EntityRef,p:[f64;3],q:[f64;3],range:f64){let d=distance(p,q);if !d.is_finite()||d<range{return;}let Some(v)=e.velocity(h)else{return;};let toward=[q[0]-p[0],q[1]-p[1],q[2]-p[2]];let next=std::array::from_fn(|i|(v[i]*0.8+toward[i]/d*0.06).clamp(-0.24,0.24));let _=e.set_velocity(h,next);}
impl Sunken{
 pub fn join(&self,id:u32,kind:&str,loaded:bool){if kind==KIND{self.states.lock().unwrap().insert(id,State{control:Default::default(),charge:0,ready:0,cooldown:0,seed:id as u64+2851,sun:id as u64+52901,equip:!loaded,swim:false,weapon:0,sync:0});}}
 pub fn leave(&self,id:u32,kind:&str){if kind==KIND{self.states.lock().unwrap().remove(&id);self.retaliation.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();self.retaliation.lock().unwrap().clear();}
 pub fn hit(&self,id:u32,by:u32){if id!=by&&self.states.lock().unwrap().contains_key(&id){self.retaliation.lock().unwrap().insert(id,by);}}
 pub fn cancel_native(&self,id:u32)->bool{self.authorized.load(Ordering::Relaxed)!=id&&self.states.lock().unwrap().contains_key(&id)}
 pub fn track(&self,h:&mut dyn ServerHost,ev:&PlayerStartTrackingEvent){if ev.kind!=KIND{return;}if let(Some(s),Some(p))=(self.states.lock().unwrap().get(&ev.entity).copied(),h.player(ev.player)){let(mode,age)=packet(s);crate::caster_visual::send(h,p,ev.entity,mode,age);}}
 pub fn tick(&self,h:&mut dyn ServerHost){
  let states:Vec<_>=self.states.lock().unwrap().iter().map(|(&i,&s)|(i,s)).collect();
  for(id,mut s)in states{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(p))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};if e.is_alive(h)!=Some(true){continue;}
   if s.equip{if l.equipment(h,EquipmentSlot::MainHand).is_none(){if let Some(st)=Identifier::parse("minecraft:crossbow").ok().and_then(|k|h.item_key(&k)).and_then(|i|ItemStack::new(i,1)){let _=l.set_equipment(h,EquipmentSlot::MainHand,Some(st));}}s.equip=false;}
   let before=packet(s).0;s.sync=s.sync.saturating_sub(1);if s.sync==0{let prev=s.weapon;s.weapon=match l.equipment(h,EquipmentSlot::MainHand).map(|x|x.item().id(h)).as_deref(){Some("minecraft:bow")=>1,Some("minecraft:crossbow")=>2,_=>0};if prev!=s.weapon{s.charge=0;s.ready=0;s.cooldown=0;}}
   if s.control.initialize(h,e,m){
    let water=e.is_in_water(h)==Some(true);if water&&e.air_supply(h).is_some_and(|a|a<250){let _=e.set_air_supply(h,300);}
    crate::casters::sunlight(h,level,e,l,&mut s.sun);
    let by=self.retaliation.lock().unwrap().remove(&id);let t=s.control.update(h,e,m,l,level,p,false,by);
    let swim=water&&t.is_some_and(|t|t.entity().is_in_water(h)==Some(true));
    if swim!=s.swim||(s.sync==0&&e.no_gravity(h)!=Some(swim)){let _=e.set_swimming(h,swim);let _=e.set_no_gravity(h,swim);s.swim=swim;}
    s.cooldown=(s.cooldown-1).max(0);
    if let Some(t)=t{let target=t.entity();if let Some(q)=target.position(h){let dist=distance(p,q);let los=l.has_line_of_sight(h,target)==Some(true);let d=level.difficulty(h).unwrap_or("easy");
      let yaw=(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32;let pitch=(-(q[1]-p[1])).atan2((q[0]-p[0]).hypot(q[2]-p[2])).to_degrees()as f32;let _=e.set_rotation(h,yaw,pitch);
      let range=if s.weapon==1{15.}else if s.weapon==2{10.}else{1.5};
      if s.weapon==2{
       if s.charge>0{s.charge+=1;if s.charge>=25{s.charge=0;s.ready=20+(rand(&mut s.seed)%20)as i32;let _=e.play_sound(h,"minecraft:item.crossbow.loading_end",1.,1.);}}
       else if s.ready>0{if s.ready>1{s.ready-=1;}else if los&&dist<=range{let sound=if water{"dungeons_mobs:entity.sunken_skeleton.shoot"}else{"minecraft:item.crossbow.shoot"};let _=crate::mossy::shoot_arrow(h,e,target,d,&mut s.seed,0,sound,true);s.ready=0;s.cooldown=5;}}
       else if los&&dist<=range&&s.cooldown==0{let _=m.stop(h);s.charge=1;let _=e.play_sound(h,"minecraft:item.crossbow.loading_start",1.,1.);}
      }else if s.weapon==1{if los&&dist<=range&&s.cooldown==0{s.charge+=1;if s.charge>=20{let _=crate::mossy::shoot_arrow(h,e,target,d,&mut s.seed,0,"minecraft:entity.skeleton.shoot",false);s.charge=0;s.cooldown=if d=="hard"{20}else{40};}}else{s.charge=0;}}
      else if dist<=2.1&&s.cooldown==0{self.authorized.store(id,Ordering::Relaxed);let _=m.do_hurt_target(h,target);self.authorized.store(0,Ordering::Relaxed);s.cooldown=20;}
      if swim{let _=m.stop(h);if los||s.weapon==0{swim_to(h,e,p,q,range);}if dist<=range&&s.charge>0{if let Some(v)=e.velocity(h){let _=e.set_velocity(h,v.map(|x|x*0.6));}}}
      else{s.control.navigate(h,m,level,p,Some(t),false,s.charge>0,Some(range));}
    }}else{s.charge=0;s.ready=0;s.control.navigate(h,m,level,p,None,false,false,Some(1.5));}
   }
   let(mode,age)=packet(s);if mode!=before||s.sync==0{crate::caster_visual::broadcast(h,e,mode,age);s.sync=10;}
   if let Some(x)=self.states.lock().unwrap().get_mut(&id){*x=s;}
  }
 }
}
// The zombie native harness normally requires solid ground. Apply the original aquatic
// constraints explicitly. The read-only spawn callback has no vanilla RNG; mix position
// and game tick to reproduce the original frequency without mutating other mob RNG.
pub fn spawn_check(h:&dyn Host,e:&mut MobSpawnPlacementCheckEvent){
 let p=[e.pos.x,e.pos.y,e.pos.z];let water=|q|e.level.fluid_state(h,q).is_some_and(|f|matches!(f.fluid.id(h).as_str(),"minecraft:water"|"minecraft:flowing_water"));
 let Some(biome)=e.level.biome_at(h,p)else{*e.result=SpawnCheck::Fail;return;};
 let frequent=e.level.biome_in_tag(h,&biome,"minecraft:more_frequent_drowned_spawns")==Some(true);
 let hash=(p[0]as u64).wrapping_mul(0x9e3779b185ebca87)^(p[1]as u64).wrapping_mul(0xc2b2ae3d27d4eb4f)^(p[2]as u64).wrapping_mul(0x165667b19e3779f9)^(e.level.game_time(h).unwrap_or(0)as u64).wrapping_mul(0x94d049bb133111eb);
 let r=hash^(hash>>31);let light=e.level.brightness(h,LightLayer::Block,p).unwrap_or(15);let sky=e.level.brightness(h,LightLayer::Sky,p).unwrap_or(15);
 let spawner=e.reason==SpawnReason::Spawner;let raw=(sky-e.level.get_sky_darken(h).unwrap_or(0)).max(light);
 let valid=e.level.difficulty(h)!=Some("peaceful")&&water([p[0],p[1]-1,p[2]])&&(water(p)||spawner)&&light==0&&raw<=((r>>16)%8)as i32&&sky<=((r>>8)%32)as i32&&(frequent||p[1]<e.level.sea_level(h).unwrap_or(63)-5)&&(r%if frequent{15}else{40}==0);
 *e.result=if valid{SpawnCheck::Succeed}else{SpawnCheck::Fail};
}