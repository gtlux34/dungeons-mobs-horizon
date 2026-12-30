//! Source vine family. Stationary root bodies and length-specific extended
//! native hitboxes avoid per-segment entities and preserve melee reach.
use mod_api::*;
use crate::{area_damage::{Areas,Spec},poison_quill::Quills};
use std::{collections::HashMap,sync::Mutex};
pub const KIND:&str="dungeons_mobs:quick_growing_vine";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Flavor{Quick,Poison,Kelp,Anemone}
pub const FLAVORS:[Flavor;4]=[Flavor::Quick,Flavor::Poison,Flavor::Kelp,Flavor::Anemone];
impl Flavor{
 pub fn kind(self)->&'static str{match self{Self::Quick=>KIND,Self::Poison=>"dungeons_mobs:poison_quill_vine",Self::Kelp=>"dungeons_mobs:quick_growing_kelp",Self::Anemone=>"dungeons_mobs:poison_anemone"}}
 pub fn from_kind(k:&str)->Option<Self>{FLAVORS.into_iter().find(|&f|k==f.kind()||f.native_length(k)>0)}
 pub fn native_length(self,k:&str)->u8{k.strip_prefix(self.kind()).and_then(|v|v.strip_prefix("_out_")).and_then(|v|v.parse::<u8>().ok()).filter(|n|(1..=26).contains(n)).unwrap_or(0)}
 pub fn extended(self,n:u8)->String{format!("{}_out_{}",self.kind(),n.clamp(1,26))}
 pub fn poison(self)->bool{matches!(self,Self::Poison|Self::Anemone)}
 pub fn kelp(self)->bool{matches!(self,Self::Kelp|Self::Anemone)}
 fn burst(self)->u16{if self.poison(){20}else{10}}
 fn retract(self)->u16{if self.poison(){15}else{10}}
 fn hp(self)->f32{if self.poison(){25.}else{15.}}
 fn range(self)->f64{if self.poison(){7.5}else{5.}}
 fn height(self,n:u8)->f64{f64::from(n)*1.375+if self.poison(){1.625}else{0.}}
 fn wrong_chance(self)->u32{match self{Self::Quick=>50,Self::Poison=>100,Self::Kelp=>30,Self::Anemone=>75}}
 fn random_length(self,seed:&mut u64)->u8{if self.kelp(){4+(roll(seed)%9)as u8}else{2+(roll(seed)%3)as u8}}
 fn sound(self,s:&str)->String{format!("dungeons_mobs:entity.{}.{}",self.kind().split(':').nth(1).unwrap(),s)}
}
pub fn is_kind(k:&str)->bool{Flavor::from_kind(k).is_some()}
pub fn native_length(k:&str)->u8{Flavor::from_kind(k).map_or(0,|f|f.native_length(k))}
pub fn extended_kind(n:u8)->String{Flavor::Quick.extended(n)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Settings{pub length:u8,pub stay:u16,pub vanish:bool,pub always:bool,pub retract:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Saved{settings:Settings,stage:u8,age:u16,life:u32,out:bool,seed:u64,open:bool,delay:u16,shoot:u16,target:Option<u128>}
fn blank()->Saved{Saved{settings:Settings{length:0,stay:0,vanish:false,always:false,retract:true},stage:0,age:0,life:0,out:false,seed:0,open:false,delay:0,shoot:0,target:None}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{
 let mut n=Compound::new();for(k,v)in[("Length",i32::from(s.settings.length)),("Stay",i32::from(s.settings.stay)),("Stage",i32::from(s.stage)),("Age",i32::from(s.age)),("Life",s.life.min(i32::MAX as u32)as i32),("Delay",i32::from(s.delay)),("Shoot",i32::from(s.shoot))]{n.insert(k.into(),Tag::Int(v));}
 for(k,v)in[("Vanishes",s.settings.vanish),("AlwaysOut",s.settings.always),("ShouldRetract",s.settings.retract),("Out",s.out),("Open",s.open)]{n.insert(k.into(),Tag::Byte(i8::from(v)));}
 n.insert("Seed".into(),Tag::Long(s.seed as i64));if let Some(u)=s.target{n.insert("Target".into(),Tag::String(format!("{u:032x}").as_str().into()));}Ok(n)
}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{
 let i=|k:&str|match n.get(&k.into()){Some(Tag::Int(v))=>*v,_=>0};let b=|k:&str|matches!(n.get(&k.into()),Some(Tag::Byte(1)));
 let target=match n.get(&"Target".into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};
 Ok(Saved{settings:Settings{length:i("Length").clamp(0,26)as u8,stay:i("Stay").clamp(0,65535)as u16,vanish:b("Vanishes"),always:b("AlwaysOut"),retract:b("ShouldRetract")},stage:i("Stage").clamp(0,3)as u8,age:i("Age").clamp(0,100)as u16,life:i("Life").max(0)as u32,out:b("Out"),seed:match n.get(&"Seed".into()){Some(Tag::Long(v))=>*v as u64,_=>0},open:b("Open"),delay:i("Delay").clamp(0,100)as u16,shoot:i("Shoot").clamp(0,18)as u16,target})
}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"quick_vine_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Clone,Copy)]struct State{s:Saved,flavor:Flavor,restore:bool,initialized:bool,sync:u8,retaliate:u32}
#[derive(Default)]pub struct Vines{states:Mutex<HashMap<u32,State>>}
fn roll(seed:&mut u64)->u32{*seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*seed>>32)as u32}
fn packet(s:State)->(u8,i32,u8){let stage=if s.s.shoot>0&&s.s.stage==2{2}else{u8::from(s.s.open)};let age=if stage==2{18-s.s.shoot}else{s.s.age};(128|(s.s.settings.length.clamp(1,26)<<2)|s.s.stage,i32::from(age.min(100)),stage)}
fn valid(h:&dyn ServerHost,e:EntityRef,t:EntityRef)->bool{t!=e&&h.living(t).is_some()&&t.is_alive(h)==Some(true)&&!crate::area_damage::plant(h,t)&&!t.known_uuid(h).and_then(|u|h.player(u)).and_then(|p|p.game_mode(h)).is_some_and(|g|matches!(g,GameMode::Creative|GameMode::Spectator))}
fn distance(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn nearby(h:&dyn ServerHost,e:EntityRef,level:LevelRef,p:[f64;3],s:Saved,f:Flavor)->bool{
 let half=if s.out{0.75}else{0.5};let y=if s.out{f.height(s.settings.length)}else{0.1};let d=f.range();
 level.entities_in(h,[p[0]-half-d,p[1]-d,p[2]-half-d],[p[0]+half+d,p[1]+y+d,p[2]+half+d]).unwrap_or_default().into_iter().any(|t|valid(h,e,t))
}
fn eye(p:[f64;3],s:Saved,f:Flavor)->[f64;3]{[p[0],p[1]+f.height(s.settings.length)-0.75,p[2]]}
fn target_mid(h:&dyn ServerHost,t:EntityRef)->Option<[f64;3]>{let p=t.position(h)?;let b=t.bounding_box(h)?;Some([p[0],b[0][1]+(b[1][1]-b[0][1])*0.6,p[2]])}
fn sight(h:&dyn ServerHost,level:LevelRef,e:EntityRef,p:[f64;3],t:EntityRef)->bool{target_mid(h,t).is_some_and(|q|matches!(level.clip_typed(h,p,q,ClipBlock::Collider,ClipFluid::None,CollisionContext::Entity(e)),Ok(ClipOutcome::Miss)))}
fn send(h:&mut dyn ServerHost,p:PlayerRef,id:u32,s:State){let(m,a,stage)=packet(s);if s.flavor.poison(){crate::caster_visual::vine_send(h,p,id,m,a,stage);}else{crate::caster_visual::send(h,p,id,m,a);}}
fn sync(h:&mut dyn ServerHost,e:EntityRef,s:State){if let Some(ps)=e.trackers(h){for p in ps{send(h,p,e.id(),s);}}}
impl Vines{
 pub fn join(&self,id:u32,k:&str,loaded:bool){if let Some(f)=Flavor::from_kind(k){let mut s=Saved{seed:u64::from(id)+0x7429,..blank()};s.settings.retract=!f.poison();self.states.lock().unwrap().insert(id,State{s,flavor:f,restore:loaded,initialized:false,sync:0,retaliate:0});}}
 pub fn leave(&self,id:u32,k:&str){if is_kind(k){self.states.lock().unwrap().remove(&id);}}
 pub fn clear(&self){self.states.lock().unwrap().clear();}
 pub fn managed(&self,id:u32)->bool{self.states.lock().unwrap().contains_key(&id)}
 pub fn hurt(&self,id:u32,attacker:u32){if let Some(s)=self.states.lock().unwrap().get_mut(&id){if s.flavor.poison(){s.retaliate=attacker;}}}
 pub fn blocked(&self,ev:&LivingIncomingDamageEvent)->bool{if !is_kind(ev.kind)||ev.source.damage_type=="minecraft:out_of_world"{return false;}if matches!(ev.source.damage_type,"minecraft:fall"|"minecraft:in_wall"){return true;}self.states.lock().unwrap().get(&(ev.entity as u32)).is_none_or(|s|!s.s.out)}
 pub fn track(&self,h:&mut dyn ServerHost,ev:&PlayerStartTrackingEvent){if !is_kind(ev.kind){return;}let s=self.states.lock().unwrap().get(&ev.entity).copied();if let(Some(s),Some(p))=(s,h.player(ev.player)){send(h,p,ev.entity,s);}}
 pub fn set_initial_target(&self,h:&mut dyn ServerHost,e:EntityRef,t:EntityRef){let id=e.id();let u=t.known_uuid(h);let saved={let mut states=self.states.lock().unwrap();states.get_mut(&id).map(|v|{v.s.target=u;v.s})};if let Some(s)=saved{let _=SAVE.set(h.attachments(),Holder::Entity(id),s);}}
 pub fn spawn(&self,h:&mut dyn ServerHost,l:LevelRef,p:[f64;3],settings:Settings)->Option<EntityRef>{self.spawn_flavor(h,l,p,Flavor::Quick,settings)}
 pub fn spawn_flavor(&self,h:&mut dyn ServerHost,l:LevelRef,p:[f64;3],f:Flavor,settings:Settings)->Option<EntityRef>{let e=l.spawn_entity(h,f.kind(),p,&EntitySpawn::new(SpawnBody::Living{reason:SpawnReason::MobSummoned}))?;let saved=Saved{settings,seed:u64::from(e.id())+0x7429,..blank()};if SAVE.set(h.attachments(),Holder::Entity(e.id()),saved).is_err(){let _=e.discard(h);return None;}if let Some(v)=self.states.lock().unwrap().get_mut(&e.id()){v.s=saved;v.restore=false;}Some(e)}
 fn swap(&self,h:&mut dyn ServerHost,e:EntityRef,m:MobRef,l:LivingRef,level:LevelRef,p:[f64;3],st:State)->bool{
  let s=st.s;let f=st.flavor;let kind=if s.out{f.extended(s.settings.length)}else{f.kind().into()};let mut spawn=EntitySpawn::new(SpawnBody::Living{reason:SpawnReason::Conversion});spawn.rotation=e.rotation(h);
  let Some(next)=level.spawn_entity(h,&kind,p,&spawn)else{return false;};let(Some(nm),Some(nl))=(h.mob(next),h.living(next))else{let _=next.discard(h);return false;};
  for t in e.tags(h).unwrap_or_default(){let _=next.add_tag(h,&t);}if m.persistence_required(h)==Some(true){let _=nm.set_persistence_required(h);}if let Ok(Some(name))=e.custom_name(h){let _=next.set_custom_name(h,Some(name));}
  let health=l.health(h).unwrap_or(f.hp());let _=nl.set_health(h,health);let _=nm.set_no_ai(h,true);if let Some(rot)=e.rotation(h){let _=next.set_body_yaw(h,rot[0]);let _=next.set_head_yaw(h,rot[0]);}let _=next.set_no_physics(h,true);let _=next.set_no_gravity(h,true);
  if SAVE.set(h.attachments(),Holder::Entity(next.id()),s).is_err(){let _=next.discard(h);return false;}if let Some(v)=self.states.lock().unwrap().get_mut(&next.id()){v.s=s;v.restore=false;v.initialized=true;v.sync=0;v.retaliate=st.retaliate;}let _=e.discard(h);true
 }
 fn pulse(areas:&Areas,h:&mut dyn ServerHost,e:EntityRef,level:LevelRef,p:[f64;3],burst:bool,length:u8,f:Flavor){
  let extra=match f{Flavor::Quick=>5,Flavor::Poison=>10,Flavor::Kelp=>0,Flavor::Anemone=>5};
  let _=areas.spawn(h,level,e,p,Spec::basic(if f.poison(){5.}else{2.5},if f.poison(){1.5}else{1.25},0.25,0.25,extra,0.75,0.25,0,if f.kelp(){2}else{1}),None);
  let sound=f.sound(if burst||f.poison(){"burst"}else{"burst_down"});let _=e.play_sound(h,&sound,1.+f32::from(length)*0.5,1.);
 }
 fn attack(&self,h:&mut dyn ServerHost,e:EntityRef,l:LevelRef,p:[f64;3],st:&mut State,quills:&Quills){
  let f=st.flavor;let s=&mut st.s;let center=eye(p,*s,f);s.delay=s.delay.saturating_sub(1);
  if st.retaliate>0{if let Some(t)=h.entity(st.retaliate).filter(|&t|valid(h,e,t)){s.target=t.known_uuid(h);}st.retaliate=0;}
  let mut target=s.target.and_then(|u|l.entity_by_uuid(h,EntityUuid(u))).filter(|&t|valid(h,e,t)&&t.position(h).is_some_and(|q|distance(center,q)<=25.));
  if target.is_none()&&s.life%5==e.id()%5{
   target=l.entities_in(h,center.map(|v|v-25.),center.map(|v|v+25.)).unwrap_or_default().into_iter().filter(|&t|valid(h,e,t)&&t.kind(h).map(|k|k.id(h)).is_some_and(|k|matches!(k.as_str(),"minecraft:player"|"minecraft:iron_golem"))&&t.position(h).is_some_and(|q|distance(center,q)<=25.)&&sight(h,l,e,center,t)).min_by(|a,b|distance(center,a.position(h).unwrap_or(center)).total_cmp(&distance(center,b.position(h).unwrap_or(center))));
   s.target=target.and_then(|t|t.known_uuid(h));
  }
  let Some(t)=target else{if s.open&&s.delay==0{ s.open=false;s.delay=40;s.shoot=0;let _=e.play_sound(h,&f.sound("close"),1.,1.);}return;};
  let Some(q)=t.position(h)else{return;};let d=distance(center,q);
  if let Some(mid)=target_mid(h,t){let dx=mid[0]-center[0];let dy=mid[1]-center[1];let dz=mid[2]-center[2];let yaw=(-dx).atan2(dz).to_degrees()as f32;let pitch=(-dy).atan2(dx.hypot(dz)).to_degrees()as f32;let body=e.rotation(h).map_or(0.,|r|r[0]);let _=e.set_rotation(h,body,pitch);let _=e.set_head_yaw(h,yaw);let _=e.set_body_yaw(h,body);
   if s.delay==0&&!s.open&&d<=15.{s.open=true;s.delay=10;let open=if f==Flavor::Anemone{Flavor::Poison.sound("open")}else{f.sound("open")};let _=e.play_sound(h,&open,1.,1.);}
   if s.delay==0&&s.open&&d>17.5{s.open=false;s.delay=40;s.shoot=0;let _=e.play_sound(h,&f.sound("close"),1.,1.);}
   if s.shoot>0{s.shoot-=1;if s.shoot==8&&s.open{let a=f64::from(yaw).to_radians();let start=[center[0]-a.sin(),center[1],center[2]+a.cos()];let _=quills.spawn(h,l,e,start,mid,f.kelp());let _=e.play_sound(h,&f.sound("shoot"),1.25,1.);}}
   else if s.open&&s.delay==0&&d<=12.5&&sight(h,l,e,center,t){s.shoot=18;}
  }
 }
 pub fn tick(&self,h:&mut dyn ServerHost,areas:&Areas,quills:&Quills){
  let states:Vec<_>=self.states.lock().unwrap().iter().map(|(&id,&s)|(id,s)).collect();
  for(id,mut st)in states{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(m),Some(level),Some(p))=(h.living(e),h.mob(e),e.level(h),e.position(h))else{continue;};
   let holder=Holder::Entity(id);let f=st.flavor;if st.restore{if let Ok(s)=SAVE.get(h.attachments(),holder){if s.seed!=0{st.s=s;}}st.restore=false;}if e.is_alive(h)!=Some(true){continue;}
   let native=e.kind(h).map(|k|f.native_length(&k.id(h))).unwrap_or(0);let before=st.s;let old=packet(st);st.sync=st.sync.saturating_sub(1);
   if st.s.settings.length==0{st.s.settings.length=if native>0{native}else{f.random_length(&mut st.s.seed)};if native>0{st.s.out=true;st.s.stage=2;}}
   if !st.initialized{let _=m.set_no_ai(h,true);if let Some(rot)=e.rotation(h){let _=e.set_body_yaw(h,rot[0]);let _=e.set_head_yaw(h,rot[0]);}let _=e.set_no_physics(h,true);let _=e.set_no_gravity(h,true);let _=m.stop(h);st.initialized=true;}
   st.s.life=st.s.life.saturating_add(1);let wet=e.is_in_water(h)==Some(true)||level.fluid_state(h,p.map(|x|x.floor()as i32)).is_some_and(|f|matches!(f.fluid.id(h).as_str(),"minecraft:water"|"minecraft:flowing_water"));
   if wet{let _=e.set_air_supply(h,300);}if wet!=f.kelp()&&st.s.out&&roll(&mut st.s.seed)%f.wrong_chance()==0{let _=e.hurt(h,"minecraft:out_of_world",1000.,None,None);continue;}if e.velocity(h).is_some_and(|v|v.iter().any(|x|x.abs()>1e-4)){let _=e.set_velocity(h,[0.;3]);}
   let expiry=st.s.settings.vanish&&st.s.life>u32::from(st.s.settings.stay);
   if expiry&&st.s.stage!=3{st.s.stage=3;st.s.age=0;st.s.open=false;st.s.shoot=0;Self::pulse(areas,h,e,level,p,false,st.s.settings.length,f);}
   else{match st.s.stage{
    0=>{if st.s.settings.always||nearby(h,e,level,p,st.s,f){st.s.stage=1;st.s.age=0;st.s.delay=10;Self::pulse(areas,h,e,level,p,true,st.s.settings.length,f);}},
    1=>{st.s.age+=1;if st.s.age>=f.burst()-1{st.s.out=true;}if st.s.age>=f.burst(){st.s.stage=2;st.s.age=0;st.s.delay=0;}},
    2=>{if !st.s.settings.always&&st.s.settings.retract&&!nearby(h,e,level,p,st.s,f){st.s.stage=3;st.s.age=0;st.s.open=false;st.s.shoot=0;Self::pulse(areas,h,e,level,p,false,st.s.settings.length,f);}else if f.poison(){self.attack(h,e,level,p,&mut st,quills);}},
    3=>{st.s.age+=1;if st.s.age>=f.retract()-1{st.s.out=false;if expiry{let _=e.discard(h);continue;}}if st.s.age>=f.retract(){st.s.stage=0;st.s.age=0;}},_=>{}
   }}
   let want=if st.s.out{st.s.settings.length}else{0};if want!=native&&self.swap(h,e,m,l,level,p,st){continue;}
   let new=packet(st);if new.0!=old.0||new.2!=old.2||st.sync==0{sync(h,e,st);st.sync=10;}if before!=st.s{let _=SAVE.set(h.attachments(),holder,st.s);}if let Some(v)=self.states.lock().unwrap().get_mut(&id){*v=st;}
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn settings(){let s=Saved{settings:Settings{length:26,stay:110,vanish:true,always:true,retract:false},age:9,stage:3,out:false,seed:7,life:119,..blank()};assert_eq!(s,decode(&encode(&s).unwrap()).unwrap());assert_eq!(native_length(&extended_kind(26)),26);assert!(is_kind(KIND));assert_eq!(packet(State{s,flavor:Flavor::Quick,restore:false,initialized:true,sync:0,retaliate:0}),(235,9,0));}#[test]fn flavors(){for f in FLAVORS{assert_eq!(Flavor::from_kind(&f.extended(26)),Some(f));assert_eq!(f.native_length(&f.extended(26)),26);assert_eq!(f.native_length(f.kind()),0);}assert_eq!(Flavor::Poison.height(4),7.125);assert_eq!(Flavor::Quick.height(4),5.5);}}
