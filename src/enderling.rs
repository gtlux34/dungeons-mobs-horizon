//! Shared Enderling ground-safe teleports and melee. First two species:
 //! Watchling (target-acquisition teleport) and Endersent (animated boss).
use mod_api::*;
use crate::caster_control::Control;
use std::{collections::HashMap,sync::{Mutex,OnceLock}};
pub const WATCH:&str="dungeons_mobs:watchling";pub const BOSS:&str="dungeons_mobs:endersent";pub const BLAST:&str="dungeons_mobs:blastling";pub const SNARE:&str="dungeons_mobs:snareling";
static PORTAL:OnceLock<ParticleKey>=OnceLock::new();static POOF:OnceLock<ParticleKey>=OnceLock::new();
pub fn register(r:&mut dyn Registrar){let _=PORTAL.set(r.particle_key("minecraft:portal"));let _=POOF.set(r.particle_key("minecraft:poof"));}
pub fn is_kind(k:&str)->bool{matches!(k,WATCH|BOSS|BLAST|SNARE)}
#[derive(Clone,Copy,Debug,PartialEq)]struct Saved{attack:u16,age:u16,shoot:u16,cooldown:u16,teleport:u16,run:u16,seed:u64,target:Option<u128>,stared:bool,stare_ticks:u16,death:bool,death_age:u16,credited:bool,looting:u8}
fn blank()->Saved{Saved{attack:0,age:0,shoot:0,cooldown:20,teleport:0,run:0,seed:0,target:None,stared:false,stare_ticks:0,death:false,death_age:0,credited:false,looting:0}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();for(k,v)in[("Attack",s.attack),("Age",s.age),("Shoot",s.shoot),("Cooldown",s.cooldown),("Teleport",s.teleport),("Run",s.run),("StareTicks",s.stare_ticks),("DeathAge",s.death_age),("Looting",u16::from(s.looting))]{n.insert(k.into(),Tag::Int(v.into()));}for(k,v)in[("Stared",s.stared),("Dying",s.death),("Credited",s.credited)]{n.insert(k.into(),Tag::Byte(i8::from(v)));}n.insert("Seed".into(),Tag::Long(s.seed as i64));if let Some(u)=s.target{n.insert("Target".into(),Tag::String(format!("{u:032x}").as_str().into()));}Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let i=|k:&str,max:i32|match n.get(&k.into()){Some(Tag::Int(v))=>v.clamp(&0,&max).to_owned()as u16,_=>0};let b=|k:&str|matches!(n.get(&k.into()),Some(Tag::Byte(1)));let target=match n.get(&"Target".into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};Ok(Saved{attack:i("Attack",30),age:i("Age",100),shoot:i("Shoot",80),cooldown:i("Cooldown",20),teleport:i("Teleport",50),run:i("Run",10),seed:match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>0},target,stared:b("Stared"),stare_ticks:i("StareTicks",1000),death:b("Dying"),death_age:i("DeathAge",100),credited:b("Credited"),looting:i("Looting",255)as u8})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"enderling_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct State{s:Saved,control:Control,boss:bool,ranged:u8,restore:bool,sync:u8}
#[derive(Default)]pub struct Enderlings{states:Mutex<HashMap<u32,State>>,hits:Mutex<HashMap<u32,u32>>,bars:Mutex<HashMap<u32,String>>,retire:Mutex<Vec<String>>}
fn roll(seed:&mut u64)->u32{*seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*seed>>32)as u32}
fn frac(seed:&mut u64)->f64{f64::from(roll(seed))/f64::from(u32::MAX)}
fn dist(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn reach(boss:bool,w:f64,other:f64)->f64{(w*if boss{5.}else{3.}).powi(2)+other}
fn packet(st:State)->(u8,i32){if st.s.death{(124,i32::from(st.s.death_age))}else if st.s.teleport>0{(123,i32::from(50-st.s.teleport))}else if st.s.shoot>0{(125,i32::from((if st.ranged==1{15u16}else{80u16}).saturating_sub(st.s.shoot)))}else if st.s.attack>0{(121,i32::from(st.s.age.min(100)))}else if st.s.run>0{(122,0)}else{(120,0)}}
fn wet(h:&dyn ServerHost,l:LevelRef,p:[i32;3])->bool{l.fluid_state(h,p).is_some_and(|f|matches!(f.fluid.id(h).as_str(),"minecraft:water"|"minecraft:flowing_water"))}
fn teleport(h:&mut dyn ServerHost,e:EntityRef,l:LevelRef,p:[f64;3],boss:bool)->bool{
 if !p.iter().all(|v|v.is_finite()){return false;}let c=p.map(|v|v.floor()as i32);let Some([width,height])=e.dimensions(h)else{return false;};
 for y in (c[1]-64..=c[1]).rev(){let at=[c[0],y,c[2]];if !l.is_loaded(h,at){return false;}if l.block_face_sturdy(h,[c[0],y-1,c[2]],BlockFace::Up,SupportType::Full)!=Some(true){continue;}if wet(h,l,[c[0],y-1,c[2]])||wet(h,l,at){return false;}let q=[p[0],f64::from(y),p[2]];let r=f64::from(width)*0.5;let bb=[q[0]-r,q[1],q[2]-r,q[0]+r,q[1]+f64::from(height),q[2]+r];if l.no_collision(h,Some(e),bb)!=Some(true){return false;}let sound=if boss{"dungeons_mobs:entity.endersent.teleport"}else{"minecraft:entity.enderman.teleport"};let _=e.play_sound(h,sound,1.,1.);let ok=e.teleport_to(h,q,None);if ok{let _=e.play_sound(h,sound,1.,1.);}return ok;
 }false
}
fn random_teleport(h:&mut dyn ServerHost,e:EntityRef,l:LevelRef,p:[f64;3],s:&mut Saved,boss:bool){let r=if boss{32.}else{64.};let dy=if boss{(roll(&mut s.seed)%8)as f64-4.}else{(roll(&mut s.seed)%64)as f64-32.};let q=[p[0]+(frac(&mut s.seed)-0.5)*r,p[1]+dy,p[2]+(frac(&mut s.seed)-0.5)*r];let _=teleport(h,e,l,q,boss);}
fn looking(h:&dyn ServerHost,e:EntityRef,t:EntityRef)->bool{if h.living(t).and_then(|l|l.equipment(h,EquipmentSlot::Head)).is_some_and(|item|item.item().id(h)=="minecraft:carved_pumpkin"){return false;}if let(Some(a),Some(b),Some(v))=(t.eye_position(h),e.eye_position(h),t.view_vector(h)){let d=dist(a,b);if d>1e-8{let dot=(0..3).map(|i|v[i]*(b[i]-a[i])/d).sum::<f64>();return dot>1.-0.025/d&&h.living(t).is_some_and(|l|l.has_line_of_sight(h,e)==Some(true));}}false}
fn boss_id(h:&dyn ServerHost,e:EntityRef)->Option<String>{Some(format!("dungeons_mobs:endersent_{:032x}",e.known_uuid(h)?))}
fn boss_bar(h:&mut dyn ServerHost,e:EntityRef,l:LivingRef,id:&str){
 let name=e.custom_name(h).ok().flatten().unwrap_or_else(||Text::translate("entity.dungeons_mobs.endersent",vec![]));
 let bar=h.boss_bar(id).or_else(||h.create_boss_bar(id,name.clone()).ok().flatten());let Some(b)=bar else{return;};
 if b.max(h)!=Some(200){let _=b.set_max(h,200);let _=b.set_color(h,BossBarColor::Purple);let _=b.set_overlay(h,BossBarOverlay::Progress);let _=b.set_create_world_fog(h,true);let _=b.set_play_boss_music(h,true);}
 let _=b.set_name(h,name);
 let value=l.health(h).unwrap_or(0.).round().clamp(0.,200.)as i32;if b.value(h)!=Some(value){let _=b.set_value(h,value);}
 let watchers=e.trackers(h).unwrap_or_default();let old=b.players(h).unwrap_or_default();for p in old.iter().copied(){if !watchers.contains(&p){let _=b.remove_player(h,p);}}for p in watchers{if !old.contains(&p){let _=b.add_player(h,p);}}
}
impl Enderlings{
 pub fn join(&self,id:u32,k:&str,loaded:bool){if is_kind(k){self.states.lock().unwrap().insert(id,State{s:Saved{seed:u64::from(id)+0x912d,..blank()},control:Default::default(),boss:k==BOSS,ranged:if k==BLAST{1}else if k==SNARE{2}else{0},restore:loaded,sync:0});}}
 pub fn leave(&self,id:u32,k:&str){if is_kind(k){self.states.lock().unwrap().remove(&id);self.hits.lock().unwrap().remove(&id);if let Some(b)=self.bars.lock().unwrap().remove(&id){self.retire.lock().unwrap().push(b);}}}
 pub fn remove_bars(&self,h:&mut dyn ServerHost){for b in h.boss_bars(){if b.id(h).is_some_and(|id|id.starts_with("dungeons_mobs:endersent_")){let _=b.remove(h);}}}pub fn clear(&self){self.states.lock().unwrap().clear();self.hits.lock().unwrap().clear();self.bars.lock().unwrap().clear();self.retire.lock().unwrap().clear();}
 pub fn managed(&self,id:u32)->bool{self.states.lock().unwrap().contains_key(&id)}
 pub fn dying(&self,id:u32)->bool{self.states.lock().unwrap().get(&id).is_some_and(|s|s.s.death)}
 pub fn hurt(&self,id:u32,attacker:u32){if self.managed(id){self.hits.lock().unwrap().insert(id,attacker);}}
 pub fn track(&self,h:&mut dyn ServerHost,ev:&PlayerStartTrackingEvent){if !is_kind(ev.kind){return;}let s=self.states.lock().unwrap().get(&ev.entity).copied();if let(Some(st),Some(p))=(s,h.player(ev.player)){let(m,a)=packet(st);crate::caster_visual::send(h,p,ev.entity,m,a);if st.boss{if let Some(e)=h.entity(ev.entity){if let(Some(l),Some(id))=(h.living(e),boss_id(h,e)){boss_bar(h,e,l,&id);self.bars.lock().unwrap().insert(e.id(),id);}}}}}
 pub fn death(&self,h:&mut dyn ServerHost,ev:&LivingDeathEvent)->Flow{if ev.kind!=BOSS||ev.source.damage_type=="minecraft:out_of_world"{return Flow::Continue;}let Some(e)=h.entity(ev.entity as u32)else{return Flow::Continue;};let Some(l)=h.living(e)else{return Flow::Continue;};
  let saved={let mut states=self.states.lock().unwrap();let Some(st)=states.get_mut(&e.id())else{return Flow::Continue;};if st.s.death{return Flow::Cancel;}st.s.death=true;st.s.death_age=0;st.s.looting=h.entity(ev.source.causing.max(0) as u32).and_then(|e|h.living(e)).and_then(|l|l.enchantment_level(h,EquipmentSlot::MainHand,"minecraft:looting")).unwrap_or(0).min(255)as u8;st.s.credited=ev.source.causing>0&&h.entity(ev.source.causing as u32).and_then(|x|x.known_uuid(h)).and_then(|u|h.player(u)).is_some();st.s};
  let _=l.set_health(h,1.);if let Some(b)=boss_id(h,e).and_then(|id|h.boss_bar(&id)){let _=b.set_value(h,0);}let _=e.set_pose(h,Pose::Dying,false);if let Some(m)=h.mob(e){let _=m.stop(h);let _=m.set_no_ai(h,true);}let _=SAVE.set(h.attachments(),Holder::Entity(e.id()),saved);crate::caster_visual::broadcast(h,e,124,0);let _=e.play_sound(h,"dungeons_mobs:entity.endersent.death",2.,1.);Flow::Cancel
 }
 pub fn tick(&self,h:&mut dyn ServerHost,shots:&crate::ender_shots::Shots){
  for id in std::mem::take(&mut*self.retire.lock().unwrap()){if let Some(b)=h.boss_bar(&id){let _=b.remove(h);}}
  let states:Vec<_>=self.states.lock().unwrap().iter().map(|(&id,&s)|(id,s)).collect();
  for(id,mut st)in states{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(p))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};let holder=Holder::Entity(id);
   if st.restore{if let Ok(s)=SAVE.get(h.attachments(),holder){if s.seed!=0{st.s=s;}}st.restore=false;}
   if st.s.death{st.s.death_age=st.s.death_age.saturating_add(1);let _=m.stop(h);let _=e.set_pose(h,Pose::Dying,false);let _=e.set_velocity(h,[0.;3]);if st.s.death_age>=100{if !matches!(level.game_rule(h,"minecraft:mob_drops").ok().flatten(),Some(GameRuleValue::Bool(false))){let n=roll(&mut st.s.seed)%2+(f64::from(st.s.looting)*frac(&mut st.s.seed)).round()as u32;if n>0{if let Some(k)=h.item_key(&Identifier::parse("minecraft:ender_pearl").unwrap()){if let Some(it)=ItemStack::new(k,n.min(64)){let _=level.spawn_item(h,p[0],p[1],p[2],it,10);}}}if st.s.credited{let _=level.award_experience(h,p[0],p[1],p[2],50);}}if let Some(&k)=POOF.get(){let _=level.send_particles(h,&ParticleOptions::simple(k),None,[p[0],p[1]+2.8,p[2]],[0.8,2.8,0.8],0.02,20);}if let Some(b)=boss_id(h,e).and_then(|id|h.boss_bar(&id)){let _=b.remove(h);}let _=e.discard(h);continue;}if st.s.death_age%5==0{crate::caster_visual::broadcast(h,e,124,i32::from(st.s.death_age));}let _=SAVE.set(h.attachments(),holder,st.s);if let Some(v)=self.states.lock().unwrap().get_mut(&id){*v=st;}continue;}
   if e.is_alive(h)!=Some(true){continue;}let before=st.s;let old=packet(st).0;st.sync=st.sync.saturating_sub(1);st.s.cooldown=st.s.cooldown.saturating_sub(1);st.s.attack=st.s.attack.saturating_sub(1);st.s.run=st.s.run.saturating_sub(1);if st.s.attack>0{st.s.age=(st.s.age+1)%80;}
   if st.boss&&(st.sync==0||!self.bars.lock().unwrap().contains_key(&id)){if let Some(b)=boss_id(h,e){boss_bar(h,e,l,&b);self.bars.lock().unwrap().insert(id,b);}}
   if st.control.initialize(h,e,m){
    let hit=self.hits.lock().unwrap().remove(&id);if hit==Some(0)&&roll(&mut st.s.seed)%2==0{random_teleport(h,e,level,p,&mut st.s,st.boss);}
    if e.is_in_water(h)==Some(true){let _=e.hurt(h,"minecraft:drown",1.,None,None);}
    let by=hit.filter(|&i|i>0&&h.entity(i).is_some_and(|t|!t.kind(h).map(|k|k.id(h)).is_some_and(|k|is_kind(&k))));
    let target=st.control.update(h,e,m,l,level,p,false,by);let t=target.map(|t|t.entity());let q=t.and_then(|t|t.position(h));let next_uuid=t.and_then(|t|t.known_uuid(h));
    if next_uuid!=st.s.target{st.s.target=next_uuid;st.s.stared=t.is_some_and(|t|looking(h,e,t));st.s.stare_ticks=0;if !st.boss&&st.ranged==0{if let Some(q)=q{let q=[q[0]+(roll(&mut st.s.seed)%6)as f64-3.,q[1],q[2]+(roll(&mut st.s.seed)%6)as f64-3.];let _=teleport(h,e,level,q,false);}}}
    let p=e.position(h).unwrap_or(p);let d=q.map_or(f64::INFINITY,|q|dist(p,q));let visible=t.is_some_and(|t|l.has_line_of_sight(h,t)==Some(true));
    if st.ranged==1{
      if t.is_some()&&st.s.shoot<=2{st.s.shoot=15;}
      st.s.shoot=st.s.shoot.saturating_sub(1);
      if matches!(st.s.shoot,2|8){if let Some(t)=t{let _=shots.blast(h,level,e,t,st.s.shoot==2);let _=e.play_sound(h,"dungeons_mobs:entity.blastling.shoot",2.,1.);}}
    }else if st.ranged==2{
      let ensnared=t.is_some_and(|t|crate::ensnared::active(h,t));
      if ensnared&&d>5.&&roll(&mut st.s.seed)%10==0{if let Some(q)=q{let q=[q[0]+(roll(&mut st.s.seed)%6)as f64-3.,q[1],q[2]+(roll(&mut st.s.seed)%6)as f64-3.];let _=teleport(h,e,level,q,false);}}
      if t.is_some()&&!ensnared&&visible&&st.s.shoot==0&&roll(&mut st.s.seed)%10==0{st.s.shoot=80;let pitch=1./(0.8+frac(&mut st.s.seed)as f32*0.4);let _=e.play_sound(h,"dungeons_mobs:entity.snareling.prepare_shoot",2.,pitch);}
      st.s.shoot=st.s.shoot.saturating_sub(1);if st.s.shoot==15{if let Some(t)=t{let _=shots.glob(h,level,e,t,&mut st.s.seed);let _=e.play_sound(h,"dungeons_mobs:entity.snareling.shoot",2.,1.);}}
    }
    if st.boss{if st.s.teleport>0{st.s.teleport-=1;if st.s.teleport==15{let r=if q.is_some(){10}else{40};let q=q.unwrap_or(p);let q=[q[0]+(roll(&mut st.s.seed)%r)as f64-f64::from(r)/2.,q[1],q[2]+(roll(&mut st.s.seed)%r)as f64-f64::from(r)/2.];let _=teleport(h,e,level,q,true);}}else if roll(&mut st.s.seed)%(if t.is_some(){200}else{500})==0{st.s.teleport=50;}}
    if st.s.teleport>0{let _=m.stop(h);let _=e.set_velocity(h,[0.;3]);}else if st.ranged==1{if let Some(q)=q{let _=e.set_rotation(h,(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32,0.);if d<5.{st.control.avoid_position(h,e,m,level,p,q,1.);}else{st.control.navigate(h,m,level,p,target,false,false,Some(10.));}}else{st.control.navigate(h,m,level,p,None,false,false,None);}}else if st.ranged==2&&st.s.shoot>0{if let Some(q)=q{let _=e.set_rotation(h,(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32,0.);if d<3.{st.s.shoot=0;st.control.avoid_position(h,e,m,level,p,q,1.);}else{let _=m.stop(h);let _=e.set_velocity(h,[0.;3]);}}}
    else if let(Some(t),Some(q))=(t,q){
     if st.s.stared&&looking(h,e,t)&&d<4.{random_teleport(h,e,level,p,&mut st.s,st.boss);st.s.stare_ticks=0;}else if st.s.stared&&d>16.{st.s.stare_ticks+=1;if st.s.stare_ticks>=30{let n=dist(p,q);let toward=std::array::from_fn(|i|p[i]+(q[i]-p[i])/n*16.);let _=teleport(h,e,level,toward,st.boss);st.s.stare_ticks=0;}}
     let w=e.dimensions(h).map_or(0.6,|v|f64::from(v[0]));let other=t.dimensions(h).map_or(0.6,|v|f64::from(v[0]));let r=reach(st.boss,w,other);
     let _=e.set_rotation(h,(-(q[0]-p[0])).atan2(q[2]-p[2]).to_degrees()as f32,0.);st.s.run=10;
     if d*d<=r&&st.s.cooldown==0&&l.has_line_of_sight(h,t)==Some(true){st.s.cooldown=20;if st.s.attack==0{st.s.attack=30;st.s.age=0;}let _=e.play_sound(h,if st.boss{"dungeons_mobs:entity.endersent.attack"}else if st.ranged==2{"dungeons_mobs:entity.snareling.attack"}else{"dungeons_mobs:entity.watchling.attack"},1.,1.);let _=t.hurt(h,"minecraft:mob_attack",if st.boss{14.}else{7.},Some(e),Some(e));}
     else if d*d<=r*1.5{if st.s.cooldown==0{st.s.cooldown=20;}if st.s.attack==0{st.s.age=0;}st.s.attack=30;}
     else if d*d>r*1.5{st.s.cooldown=20;}
     st.control.navigate(h,m,level,p,target,false,false,Some((r.sqrt()-0.25).max(0.6)));
    }else{st.control.navigate(h,m,level,p,None,false,false,None);}
   }
   let(mode,age)=packet(st);if mode!=old||st.s.shoot>before.shoot||st.sync==0{crate::caster_visual::broadcast(h,e,mode,age);st.sync=10;}if before!=st.s{let _=SAVE.set(h.attachments(),holder,st.s);}if let Some(v)=self.states.lock().unwrap().get_mut(&id){*v=st;}
  }
 }
}
pub fn portal(h:&mut dyn ClientHost,id:u32,tick:u32){let Some(&key)=PORTAL.get()else{return;};let Some(e)=h.entity(id)else{return;};if !e.kind(h).map(|k|k.id(h)).is_some_and(|k|is_kind(&k)){return;}let(Some(p),Some([w,ht]))=(e.position(h),e.dimensions(h))else{return;};let mut seed=u64::from(id)^u64::from(tick).wrapping_mul(0x9e3779b9);for _ in 0..2{let x=(frac(&mut seed)-0.5)*f64::from(w);let y=frac(&mut seed)*f64::from(ht)-0.25;let z=(frac(&mut seed)-0.5)*f64::from(w);let v=[(frac(&mut seed)-0.5)*2.,-frac(&mut seed),(frac(&mut seed)-0.5)*2.];let _=h.add_particle(&ParticleOptions::simple(key),[p[0]+x,p[1]+y,p[2]+z],v);}}
#[cfg(test)]mod tests{use super::*;#[test]fn source_reach(){assert!((reach(false,0.6,0.6)-3.84).abs()<1e-9);assert_eq!(reach(true,0.8,0.6),16.6);}#[test]fn save(){let s=Saved{teleport:15,death:false,seed:19,target:Some(3),attack:2,age:18,..blank()};assert_eq!(decode(&encode(&s).unwrap()).unwrap(),s);}}
