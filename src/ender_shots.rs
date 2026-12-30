//! Blastling's pink accelerated orb and Snareling's ballistic slime glob.
//! Source overlap versus swept-impact damage differs for blastling; preserve
//! both paths, with saved owner, velocity, rotation and bounded lifetime.
use mod_api::*;use crate::visual_bridge::{self,Visual};use std::{collections::{HashMap},sync::{Mutex,OnceLock}};
pub const BLAST:&str="dungeons_mobs:blastling_bullet";pub const GLOB:&str="dungeons_mobs:snareling_glob";
static WITCH:OnceLock<ParticleKey>=OnceLock::new();static SLIME:OnceLock<ParticleKey>=OnceLock::new();static BUBBLE:OnceLock<ParticleKey>=OnceLock::new();
#[derive(Clone,Copy,Debug,PartialEq)]struct Saved{age:u16,vanish:u16,owner:Option<u128>,visual:Option<u128>,power:[f64;3],velocity:[f64;3],rotation:[f32;2]}
fn blank()->Saved{Saved{age:0,vanish:0,owner:None,visual:None,power:[0.;3],velocity:[0.;3],rotation:[0.;2]}}
fn encode(s:&Saved)->Result<Compound,AttachmentError>{let mut n=Compound::new();n.insert("Age".into(),Tag::Int(s.age.into()));n.insert("Vanish".into(),Tag::Int(s.vanish.into()));for(k,u)in[("Owner",s.owner),("Visual",s.visual)]{if let Some(u)=u{n.insert(k.into(),Tag::String(format!("{u:032x}").as_str().into()));}}for(k,v)in[("Power",s.power),("Velocity",s.velocity)]{n.insert(k.into(),Tag::List(v.iter().map(|x|Tag::Double(x.to_bits())).collect()));}n.insert("Rotation".into(),Tag::List(s.rotation.iter().map(|x|Tag::Float(x.to_bits())).collect()));Ok(n)}
fn decode(n:&Compound)->Result<Saved,AttachmentError>{let i=|k:&str,max:i32|match n.get(&k.into()){Some(Tag::Int(v))=>v.clamp(&0,&max).to_owned()as u16,_=>0};let uuid=|k:&str|match n.get(&k.into()){Some(Tag::String(v))=>v.to_string().ok().and_then(|s|u128::from_str_radix(&s,16).ok()),_=>None};let vec=|k:&str|match n.get(&k.into()){Some(Tag::List(v))if v.len()==3=>std::array::from_fn(|i|match v[i]{Tag::Double(x)=>{let f=f64::from_bits(x);if f.is_finite(){f.clamp(-32.,32.)}else{0.}},_=>0.}),_=>[0.;3]};let rotation=match n.get(&"Rotation".into()){Some(Tag::List(v))if v.len()==2=>std::array::from_fn(|i|match v[i]{Tag::Float(x)=>{let f=f32::from_bits(x);if f.is_finite(){f}else{0.}},_=>0.}),_=>[0.;2]};Ok(Saved{age:i("Age",1200),vanish:i("Vanish",40),owner:uuid("Owner"),visual:uuid("Visual"),power:vec("Power"),velocity:vec("Velocity"),rotation})}
static SAVE:AttachmentType<Saved>=AttachmentType{namespace:"dungeons_mobs",name:"ender_shot_state",default:blank,codec:Some(AttachmentCodec{encode,decode}),copy_on_death:false,sync:false};
#[derive(Default)]pub struct Shots{ids:Mutex<HashMap<u32,bool>>,visuals:Mutex<HashMap<u32,(EntityRef,[f64;3],[f32;2])>>,retire:Mutex<Vec<EntityRef>>}
pub fn register(r:&mut dyn Registrar){let _=WITCH.set(r.particle_key("minecraft:witch"));let _=SLIME.set(r.particle_key("minecraft:item_slime"));let _=BUBBLE.set(r.particle_key("minecraft:bubble"));r.declare_general_entity("blastling_bullet",GeneralEntityCategory::Misc,0.3,0.3,GeneralSavePolicy::Save,true,4,2,1,&[]).expect("Blastling bullet");r.declare_general_entity("snareling_glob",GeneralEntityCategory::Misc,0.6,0.6,GeneralSavePolicy::Save,true,4,2,1,&[]).expect("Snareling glob");}
fn dist(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn normalize(v:[f64;3])->Option<[f64;3]>{let d=dist(v,[0.;3]);(d.is_finite()&&d>1e-8).then(||v.map(|x|x/d))}
fn rotation(v:[f64;3])->[f32;2]{[(-v[0]).atan2(v[2]).to_degrees()as f32,(-v[1]).atan2(v[0].hypot(v[2])).to_degrees()as f32]}
fn valid(h:&dyn ServerHost,e:EntityRef,t:EntityRef,owner:Option<EntityRef>)->bool{t!=e&&Some(t)!=owner&&h.living(t).is_some()&&t.is_alive(h)==Some(true)&&!t.known_uuid(h).and_then(|u|h.player(u)).and_then(|p|p.game_mode(h)).is_some_and(|g|matches!(g,GameMode::Creative|GameMode::Spectator))}
fn ender(h:&dyn ServerHost,t:EntityRef)->bool{t.kind(h).map(|k|k.id(h)).is_some_and(|k|crate::enderling::is_kind(&k))}
fn undead(h:&dyn ServerHost,t:EntityRef)->bool{t.kind(h).map(|k|k.id(h)).is_some_and(|k|h.entity_type_in_tag(&k,"minecraft:undead"))}
fn frac(seed:&mut u64)->f64{*seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);f64::from((*seed>>32)as u32)/f64::from(u32::MAX)}
fn blast_velocity(v:[f64;3],p:[f64;3],water:bool)->[f64;3]{std::array::from_fn(|i|(v[i]+p[i])*if water{0.8}else{0.88})}
fn glob_velocity(v:[f64;3],water:bool)->[f64;3]{let mut v=v.map(|x|x*if water{0.8}else{0.99});v[1]-=0.03;v}
fn phase(s:Saved)->i32{if s.vanish>0{200+40-i32::from(s.vanish)}else{i32::from(s.age)}}
impl Shots{
 pub fn join(&self,id:u32,k:&str){if matches!(k,BLAST|GLOB){self.ids.lock().unwrap().insert(id,k==BLAST);}}
 pub fn leave(&self,id:u32,k:&str,r:LeaveReason){if matches!(k,BLAST|GLOB){self.ids.lock().unwrap().remove(&id);if let Some((v,_,_))=self.visuals.lock().unwrap().remove(&id){if r.should_destroy(){self.retire.lock().unwrap().push(v);}}}}
 pub fn clear(&self){self.ids.lock().unwrap().clear();self.visuals.lock().unwrap().clear();self.retire.lock().unwrap().clear();}
 pub fn tracking(&self,h:&mut dyn ServerHost,e:&PlayerStartTrackingEvent){if e.kind!="minecraft:item_display"{return;}let parent=self.visuals.lock().unwrap().iter().find_map(|(&i,(v,_,_))|(v.id()==e.entity).then_some(i));if let Some(id)=parent{if let Some(blast)=self.ids.lock().unwrap().get(&id).copied(){if let(Some(p),Ok(s))=(h.player(e.player),SAVE.get(h.attachments(),Holder::Entity(id))){visual_bridge::send_kind(h,p,e.entity,if blast{Visual::BlastBullet}else{Visual::SnareGlob},phase(s));}}}}
 pub fn blast(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,target:EntityRef,left:bool)->Option<EntityRef>{
  let p=owner.position(h)?;let a=f64::from(owner.body_yaw(h).or_else(||owner.rotation(h).map(|r|r[0]))?+if left{0.}else{135.}).to_radians();let origin=[p[0]+a.cos()*1.3,p[1]+1.75,p[2]+a.sin()*1.3];let q=target.position(h)?;let eye=target.eye_position(h)?;let dir=[q[0]-origin[0],q[1]+(eye[1]-q[1])*0.5-origin[1],q[2]-origin[2]];let power=normalize(dir)?.map(|x|x*0.1);self.spawn(h,l,owner,origin,true,power,[0.;3],rotation(power))
 }
 pub fn glob(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,target:EntityRef,seed:&mut u64)->Option<EntityRef>{let mut p=owner.eye_position(h)?;p[1]-=0.1;let q=target.eye_position(h)?;let dx=q[0]-p[0];let dz=q[2]-p[2];let dv=normalize([dx,q[1]-1.75-p[1]+dx.hypot(dz)*0.2,dz])?;let v=dv.map(|x|(x+(frac(seed)-frac(seed))*0.0172275*2.)*1.6);self.spawn(h,l,owner,p,false,[0.;3],v,rotation(v))}
 fn spawn(&self,h:&mut dyn ServerHost,l:LevelRef,owner:EntityRef,p:[f64;3],blast:bool,power:[f64;3],velocity:[f64;3],rotation:[f32;2])->Option<EntityRef>{let mut spec=EntitySpawn::new(SpawnBody::General);spec.rotation=Some(rotation);let e=l.spawn_entity(h,if blast{BLAST}else{GLOB},p,&spec)?;let s=Saved{owner:owner.known_uuid(h),power,velocity,rotation,..blank()};if SAVE.set(h.attachments(),Holder::Entity(e.id()),s).is_err(){let _=e.discard(h);return None;}let _=e.set_no_gravity(h,true);let _=e.set_no_physics(h,true);let _=e.set_invulnerable(h,true);Some(e)}
 fn glob_visual(h:&mut dyn ServerHost,l:LevelRef,p:[f64;3],u:u128)->Option<EntityRef>{let mut n=Compound::new();let mut item=Compound::new();item.insert("id".into(),Tag::String("minecraft:slime_ball".into()));item.insert("count".into(),Tag::Int(1));n.insert("item".into(),Tag::Compound(item));n.insert("billboard".into(),Tag::String("center".into()));n.insert("item_display".into(),Tag::String("ground".into()));n.insert("Tags".into(),Tag::List(vec![Tag::String(format!("dm_snare_glob_visual_{u:032x}").as_str().into())]));let dim=l.dimension().id(h)?;let id=h.summon(&dim,"minecraft:item_display",p,n)?;h.entity(id)}
 fn finish(&self,h:&mut dyn ServerHost,e:EntityRef){if let Some((v,_,_))=self.visuals.lock().unwrap().remove(&e.id()){let _=v.discard(h);}let _=e.discard(h);}
 fn impact(&self,h:&mut dyn ServerHost,l:LevelRef,e:EntityRef,p:[f64;3],target:Option<EntityRef>,owner:Option<EntityRef>,blast:bool){
  if let Some(t)=target{
   if blast{if owner.is_some()&&!ender(h,t){let _=t.hurt(h,"minecraft:mob_projectile",4.,Some(e),owner);}}
   else{if !ender(h,t){let _=t.hurt(h,"minecraft:thrown",3.,Some(e),owner);}crate::ensnared::apply(h,t);}
  }
  if let Some(&k)=if blast{WITCH.get()}else{SLIME.get()}{let n=if blast{20+e.id()%35}else{8};let _=l.send_particles(h,&ParticleOptions::simple(k),None,[p[0],p[1]+if blast{0.5}else{0.},p[2]],if blast{[1.,0.13,1.]}else{[0.;3]},0.,n as i32);}
  let _=e.play_sound(h,if blast{"dungeons_mobs:entity.blastling.bullet_land"}else{"dungeons_mobs:entity.snareling.glob_land"},if blast{1.}else{2.},1.);self.finish(h,e)
 }
 pub fn tick(&self,h:&mut dyn ServerHost){
  for v in std::mem::take(&mut*self.retire.lock().unwrap()){let _=v.discard(h);}
  let ids:Vec<_>=self.ids.lock().unwrap().iter().map(|(&i,&b)|(i,b)).collect();for(id,blast)in ids{let Some(e)=h.entity(id)else{continue;};let(Some(l),Some(p))=(e.level(h),e.position(h))else{continue;};if l.entity_ticking(h,p.map(|x|x.floor()as i32))==Some(false){continue;}let holder=Holder::Entity(id);let Ok(mut s)=SAVE.get(h.attachments(),holder)else{self.finish(h,e);continue;};let owner=s.owner.and_then(|u|l.entity_by_uuid(h,EntityUuid(u)));if owner.is_some_and(|o|o.is_alive(h)==Some(false))||s.age>=(if blast{240}else{1200}){self.finish(h,e);continue;}
   s.age+=1;let mut to=p;
   if blast&&s.age>=200&&s.vanish==0{s.vanish=40;}
   if s.vanish>0{s.vanish-=1;s.velocity=[0.;3];if s.vanish<=2{self.finish(h,e);continue;}}
   else{
    let r=if blast{0.15}else{0.3};
    if blast{let overlap=l.entities_in(h,[p[0]-r,p[1],p[2]-r],[p[0]+r,p[1]+r*2.,p[2]+r]).unwrap_or_default().into_iter().find(|&t|valid(h,e,t,owner)&&!undead(h,t));if let Some(t)=overlap{let _=t.hurt(h,if owner.is_some(){"minecraft:indirect_magic"}else{"minecraft:magic"},6.,Some(e),owner);let _=t.push(h,s.velocity.map(|x|x*2.));let _=e.play_sound(h,"dungeons_mobs:entity.necromancer.orb_impact",1.,1.);s.vanish=40;s.velocity=[0.;3];}}
    if s.vanish==0{let q=std::array::from_fn(|i|p[i]+s.velocity[i]);if p!=q{if !l.is_loaded(h,q.map(|x|x.floor()as i32)){self.finish(h,e);continue;}let block=match l.clip_typed(h,p,q,ClipBlock::Collider,ClipFluid::None,CollisionContext::Entity(e)){Ok(ClipOutcome::Hit(b))=>Some(b.location),Ok(ClipOutcome::Miss)=>None,_=>{self.finish(h,e);continue;}};
     let hit=l.ray_trace_entities(h,p,q,r,Some(e)).unwrap_or_default().into_iter().filter(|v|valid(h,e,v.entity,owner)&&block.is_none_or(|b|v.distance<=dist(p,b))).min_by(|a,b|a.distance.total_cmp(&b.distance));if let Some(v)=hit{self.impact(h,l,e,p,Some(v.entity),owner,blast);continue;}if let Some(b)=block{self.impact(h,l,e,b,None,owner,blast);continue;}to=q;}
     let wet=l.fluid_state(h,p.map(|x|x.floor()as i32)).is_some_and(|f|matches!(f.fluid.id(h).as_str(),"minecraft:water"|"minecraft:flowing_water"));
     if wet{if let Some(&k)=BUBBLE.get(){let _=l.send_particles(h,&ParticleOptions::simple(k),None,p,[0.;3],0.,4);}}
     s.velocity=if blast{blast_velocity(s.velocity,s.power,wet)}else{glob_velocity(s.velocity,wet)};if dist(s.velocity,[0.;3])>1e-8{s.rotation=rotation(s.velocity);}if to!=p{let _=e.teleport_to(h,to,Some(s.rotation));}
    }
   }
   let cache=self.visuals.lock().unwrap().get(&id).copied().filter(|(v,_,_)|matches!(h.entity_residency(*v),EntityResidency::InPlace));let old=cache.map(|(v,_,_)|v).or_else(||s.visual.and_then(|u|l.entity_by_uuid(h,EntityUuid(u))));
   if let Some(v)=old.or_else(||e.known_uuid(h).and_then(|u|visual_bridge::spawn_kind(h,l,to,if blast{Visual::BlastBullet}else{Visual::SnareGlob},u))){if cache.is_none_or(|(_,p,r)|p!=to||r!=s.rotation){let _=v.teleport_to(h,to,Some(s.rotation));}s.visual=v.known_uuid(h);self.visuals.lock().unwrap().insert(id,(v,to,s.rotation));if cache.is_none()||s.age%10==0||s.vanish==40{visual_bridge::broadcast_kind(h,v,if blast{Visual::BlastBullet}else{Visual::SnareGlob},phase(s));}}
   let _=SAVE.set(h.attachments(),holder,s);
  }
 }
}
#[cfg(test)]mod tests{use super::*;#[test]fn movement(){let p=[0.,0.,0.1];assert!((blast_velocity([0.;3],p,false)[2]-0.088).abs()<1e-12);assert!((blast_velocity([0.;3],p,true)[2]-0.08).abs()<1e-12);assert_eq!(glob_velocity([0.,0.,1.],false),[0.,-0.03,0.99]);}#[test]fn state(){let s=Saved{age:190,vanish:30,owner:Some(5),visual:Some(6),power:[1.,0.,0.],velocity:[0.;3],rotation:[23.,-12.]};assert_eq!(decode(&encode(&s).unwrap()).unwrap(),s);}}
