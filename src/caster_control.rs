//! Caster-owned target selection and navigation. Native zombie goals are disabled.
//! Query only after a target is lost and at staggered intervals. No player-side authority.
use mod_api::*;
const MANAGED:&str="dm_caster_own_ai";
#[derive(Clone,Copy,Default)]pub struct Control{initialized:bool,search:u8,path:u8,unseen:u16,seed:u64,retaliator:u32,moving:bool,follow:f64,profile:u8}
fn dist(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn valid(h:&dyn ServerHost,e:EntityRef,t:EntityRef,p:[f64;3],range:f64)->bool{
 if t.kind(h).map(|k|k.id(h)).as_deref()==Some("minecraft:player"){if t.known_uuid(h).and_then(|u|h.player(u)).and_then(|p|p.game_mode(h)).is_some_and(|g|matches!(g,GameMode::Creative|GameMode::Spectator)){return false;}}
 e!=t&&t.is_alive(h)==Some(true)&&t.permanently_invulnerable(h)!=Some(true)&&h.living(t).is_some()&&
 t.position(h).is_some_and(|q|dist(p,q)<=range)&&h.entity_is_allied_to(e,t)!=Some(true)
}
fn target_kind(h:&dyn ServerHost,t:EntityRef,golem:bool,profile:u8,day:bool)->bool{
 let Some(k)=t.kind(h).map(|x|x.id(h))else{return false;};
 if profile==10{return k=="minecraft:player";}if profile==13{return k=="minecraft:player"&&!crate::fungus::wearing_gold(h,t)||matches!(k.as_str(),"minecraft:wither_skeleton"|"minecraft:wither");}if profile==14{return false;}if matches!(profile,11|12){return matches!(k.as_str(),"minecraft:player"|"minecraft:iron_golem");}match k.as_str(){"minecraft:player"=>profile!=2||!day||t.is_in_water(h)==Some(true),"minecraft:iron_golem"=>true,"minecraft:villager"|"minecraft:wandering_trader"=>golem||profile==2||profile>=4,"minecraft:wolf"=>profile==1,
  "minecraft:turtle"=>!golem&&profile<3&&h.living(t).is_some_and(|l|l.baby(h)==Some(true))&&t.is_in_water(h)!=Some(true),_=>false}
}
fn allied_raider(h:&dyn ServerHost,t:EntityRef)->bool{t.kind(h).map(|x|x.id(h)).is_some_and(|k|h.entity_type_in_tag(&k,"minecraft:raiders")||matches!(k.as_str(),"minecraft:vindicator"|"minecraft:pillager"|"minecraft:evoker"|"minecraft:illusioner"|"minecraft:ravager"|"minecraft:witch"|"dungeons_mobs:mountaineer"|"dungeons_mobs:royal_guard"|"dungeons_mobs:iceologer"|"dungeons_mobs:mage"|"dungeons_mobs:mage_clone"|"dungeons_mobs:illusioner"|"dungeons_mobs:illusioner_clone"|"dungeons_mobs:geomancer"|"dungeons_mobs:windcaller"|"dungeons_mobs:squall_golem"))}
fn allied_undead(h:&dyn ServerHost,t:EntityRef)->bool{
 let Some(k)=t.kind(h).map(|x|x.id(h))else{return false;};
 h.entity_type_in_tag(&k,"minecraft:undead")||matches!(k.as_str(),"minecraft:zombie"|"minecraft:husk"|"minecraft:drowned"|"minecraft:skeleton"|"minecraft:stray"|"minecraft:zombie_villager"|"dungeons_mobs:wraith"|"dungeons_mobs:jungle_zombie"|"dungeons_mobs:frozen_zombie")
}
fn closest(h:&dyn ServerHost,e:EntityRef,l:LivingRef,p:[f64;3],range:f64,golem:bool,profile:u8,day:bool,items:impl IntoIterator<Item=EntityRef>)->Option<LivingRef>{
 let mut selected:Option<(f64,LivingRef)>=None;
 for t in items{if !valid(h,e,t,p,range)||!target_kind(h,t,golem,profile,day){continue;}let Some(q)=t.position(h)else{continue;};if profile==11&&t.kind(h).map(|k|k.id(h)).as_deref()==Some("minecraft:player")&&(q[1]-p[1]).abs()>4.{continue;}let d=dist(q,p);if selected.is_some_and(|(old,_)|d>=old)||l.has_line_of_sight(h,t)!=Some(true){continue;}if let Some(l)=h.living(t){selected=Some((d,l));}}
 selected.map(|(_,l)|l)
}
impl Control{
 pub fn initialize(&mut self,h:&mut dyn ServerHost,e:EntityRef,m:MobRef)->bool{
  if self.initialized{return true;}
  let managed=e.tags(h).unwrap_or_default().iter().any(|t|t==MANAGED);
  if m.no_ai(h)==Some(true)&&!managed{return false;}
  if !m.set_no_ai(h,true){return false;}if !m.set_navigation_ticks(h,true){if !managed{let _=m.set_no_ai(h,false);}return false;}
  if !managed&&!e.add_tag(h,MANAGED){let _=m.set_no_ai(h,false);return false;}
  let _=m.set_target(h,None);let _=m.stop(h);self.initialized=true;self.follow=25.;self.profile=match e.kind(h).map(|k|k.id(h)).as_deref(){Some("dungeons_mobs:mossy_skeleton"|"dungeons_mobs:skeleton_vanguard")=>1,Some("dungeons_mobs:sunken_skeleton")=>2,Some("dungeons_mobs:necromancer")=>3,Some("dungeons_mobs:drowned_necromancer")=>9,Some("dungeons_mobs:mountaineer"|"dungeons_mobs:royal_guard"|"dungeons_mobs:iceologer")=>4,Some("dungeons_mobs:geomancer")=>5,Some("dungeons_mobs:windcaller")=>6,Some("dungeons_mobs:mage"|"dungeons_mobs:mage_clone")=>7,Some("dungeons_mobs:illusioner"|"dungeons_mobs:illusioner_clone")=>8,Some("dungeons_mobs:icy_creeper"|"dungeons_mobs:watchling"|"dungeons_mobs:endersent"|"dungeons_mobs:blastling"|"dungeons_mobs:snareling"|"dungeons_mobs:wildfire")=>10,Some("dungeons_mobs:fungus_thrower")=>13,Some("dungeons_mobs:zombified_fungus_thrower")=>14,Some("dungeons_mobs:squall_golem")=>4,Some("dungeons_mobs:redstone_cube"|"dungeons_mobs:conjured_slime"|"dungeons_mobs:conjured_slime_medium"|"dungeons_mobs:conjured_slime_large"|"dungeons_mobs:conjured_slime_giant")=>11,Some("dungeons_mobs:leapleaf"|"dungeons_mobs:whisperer"|"dungeons_mobs:wavewhisperer")=>12,_=>0};self.search=(e.id()%5)as u8;self.seed=e.id()as u64+0x9e3779b9;true
 }
 fn rand(&mut self)->u32{self.seed=self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);(self.seed>>32)as u32}
 pub fn update(&mut self,h:&mut dyn ServerHost,e:EntityRef,m:MobRef,l:LivingRef,level:LevelRef,p:[f64;3],golem:bool,attacker:Option<u32>)->Option<LivingRef>{
  self.search=self.search.saturating_sub(1);if self.search==0{self.follow=l.attribute_value(h,"minecraft:follow_range").filter(|v|v.is_finite()).unwrap_or(25.).clamp(1.,128.);}let range=self.follow;let profile=self.profile;let day=profile==2&&level.day_time(h).unwrap_or(18000).rem_euclid(24000)<12542;
  let old=m.target(h);let mut target=old.filter(|t|valid(h,e,t.entity(),p,range)&&(target_kind(h,t.entity(),golem,profile,day)||t.entity().id()==self.retaliator)&&(profile!=11||t.entity().kind(h).map(|k|k.id(h)).as_deref()!=Some("minecraft:player")||t.entity().position(h).is_some_and(|q|(q[1]-p[1]).abs()<=4.)));
  if let Some(t)=attacker.and_then(|id|h.entity(id)).filter(|&t|valid(h,e,t,p,range)&&(golem||(profile!=0&&profile!=9)||!allied_undead(h,t))&&(profile<4||profile>=9||!allied_raider(h,t))){target=h.living(t);self.unseen=0;self.retaliator=t.id();}
  if self.search==0{
   self.search=10;
   if let Some(t)=target{
    if l.has_line_of_sight(h,t.entity())==Some(true){self.unseen=0;}else{self.unseen=self.unseen.saturating_add(10);if self.unseen>if golem{60}else if profile>=5{600}else{300}{target=None;}}
   }
   if target.is_none(){
    self.unseen=0;self.retaliator=0;
    target=closest(h,e,l,p,range,golem,profile,day,level.online_players(h).unwrap_or_default().into_iter().map(|p|p.entity()));
    if target.is_none(){let v=level.entities_in(h,p.map(|v|v-range),p.map(|v|v+range)).unwrap_or_default();target=closest(h,e,l,p,range,golem,profile,day,v);}
   }
  }
  if target.map(|l|l.entity())!=old.map(|l|l.entity()){if m.set_target(h,target){let _=m.set_aggressive(h,target.is_some());self.path=0;if target.is_none(){let _=m.stop(h);self.moving=false;}}else{return old.filter(|t|valid(h,e,t.entity(),p,range)&&target_kind(h,t.entity(),golem,profile,day));}}
  target
 }
 /// Necromancer keeps its distance instead of fighting at melee range.
 /// Reuse the existing path deadline; bounded candidate cells in loaded chunks.
 pub fn necromancer_navigate(&mut self,h:&mut dyn ServerHost,e:EntityRef,m:MobRef,level:LevelRef,p:[f64;3],target:Option<LivingRef>,active:bool){self.ranged_evade(h,e,m,level,p,target,active,5.,1.6);}
 pub fn avoid_position(&mut self,h:&mut dyn ServerHost,e:EntityRef,m:MobRef,level:LevelRef,p:[f64;3],q:[f64;3],speed:f64){
    self.path=self.path.saturating_sub(1);if self.path>0{return;}self.path=5+(self.rand()%5)as u8;
    let dx=p[0]-q[0];let dz=p[2]-q[2];let n=dx.hypot(dz);
    let angle=if n>0.001{dz.atan2(dx)}else{f64::from(self.rand()%360).to_radians()};
    if let Some([w,ht])=e.dimensions(h){
     for offset in [0.,0.6,-0.6,1.2,-1.2]{let a=angle+offset;let x=p[0]+a.cos()*6.;let z=p[2]+a.sin()*6.;let b=[x.floor()as i32,p[1].floor()as i32,z.floor()as i32];
      if !level.is_loaded(h,b)||level.block_face_sturdy(h,[b[0],b[1]-1,b[2]],BlockFace::Up,SupportType::Full)!=Some(true){continue;}
      let half=f64::from(w)/2.;let box_=[x-half,p[1],z-half,x+half,p[1]+f64::from(ht),z+half];
      if level.no_collision(h,Some(e),box_)==Some(true)&&m.move_to(h,[x,p[1],z],speed){self.moving=true;return;}
     }
    }
    if self.moving{let _=m.stop(h);self.moving=false;}
 }
 pub fn ranged_evade(&mut self,h:&mut dyn ServerHost,e:EntityRef,m:MobRef,level:LevelRef,p:[f64;3],target:Option<LivingRef>,active:bool,avoid:f64,speed:f64){
  if active{self.moving=false;return;}
  if let Some(q)=target.and_then(|t|t.entity().position(h)){
   let distance=dist(p,q);
   if distance<avoid{
    self.avoid_position(h,e,m,level,p,q,speed);return;
   }
  }
  let goal=if self.profile==5{15.}else if self.profile==6{6.}else if self.profile==7{14.}else{10.};self.navigate(h,m,level,p,target,false,false,Some(goal));
 }
 pub fn navigate(&mut self,h:&mut dyn ServerHost,m:MobRef,level:LevelRef,p:[f64;3],target:Option<LivingRef>,golem:bool,active:bool,range:Option<f64>){
  if active{self.moving=false;return;}
  self.path=self.path.saturating_sub(1);
  if let Some(q)=target.and_then(|t|t.entity().position(h)){
    let distance=dist(q,p);let goal=range.unwrap_or(if golem{2.5}else{8.});if distance<=goal{if self.moving{let _=m.stop(h);self.moving=false;}return;}
    if self.path==0{self.path=4+(self.rand()%7)as u8;self.moving=m.move_to(h,q,if range.is_some(){1.0}else if golem{1.3}else{1.2});}
  }else if self.path==0&&self.rand()%120==0{
    // Bounded local wandering only in already-loaded chunks.
    let x=p[0]+(self.rand()%17)as f64-8.;let z=p[2]+(self.rand()%17)as f64-8.;let y=p[1].floor()as i32;
    let b=[x.floor()as i32,y,z.floor()as i32];if level.is_loaded(h,b)&&level.block_face_sturdy(h,[b[0],b[1]-1,b[2]],BlockFace::Up,SupportType::Full)==Some(true)&&level.fluid_state(h,b).is_none_or(|f|f.is_empty())&&level.has_collisions(h,[x-0.3,p[1],z-0.3,x+0.3,p[1]+2.,z+0.3])==Some(false){let _=m.move_to(h,[x,p[1],z],if golem{0.8}else{1.});self.path=80;}
  }
 }
}










