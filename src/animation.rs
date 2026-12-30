//! Bounded reader for externally supplied GeckoLib 3 animations.
//! Expressions are compiled once to a small stack program, never interpreted as code.
use serde_json::Value;
use std::collections::HashMap;
type V=[f32;3];
#[derive(Clone,Copy,Debug,Default)]
pub struct Query{pub anim_time:f32,pub life_time:f32,pub ground_speed:f32,pub vine_length:f32,pub travel_phase:Option<f32>}
#[derive(Clone,Copy,Debug)]
enum Instr{Num(f32),Q(u8),Add,Sub,Mul,Div,Neg,Cos,Clamp,TravelProduct(u8,f32)}
#[derive(Clone,Debug)]
enum Expr{Constant(f32),Program(Vec<Instr>)}
impl Expr{
 fn compile(v:&Value)->Result<Self,String>{
  if let Some(n)=v.as_f64(){let n=n as f32;if !n.is_finite(){return Err("nonfinite constant".into());}return Ok(Self::Constant(n));}
  let s=v.as_str().ok_or("expected numeric expression")?;
  // Upstream exporter left lone minus signs in Squall Golem and Vindicator clips.
  // Neutral zero is an explicit provisional repair; document original malformed assets.
  if s=="-"{return Ok(Self::Constant(0.));}
  if s.len()>2048{return Err("expression size".into());}
  if let Ok(n)=s.parse::<f32>(){if n.is_finite(){return Ok(Self::Constant(n));}}
  let mut p=Parser{s:s.as_bytes(),i:0,out:Vec::new(),depth:0};p.expr()?;p.ws();
  if p.i!=p.s.len()||p.out.len()>256{return Err(format!("invalid expression {s}"));}
  Ok(Self::Program(stabilize_travel_products(p.out)))
 }
 fn get(&self,q:Query)->f32{
  let Self::Program(ops)=self else{let Self::Constant(n)=self else{unreachable!()};return *n};
  let qs=[q.anim_time,q.life_time,q.ground_speed,q.vine_length];let mut stack=[0f32;256];let mut n=0;
  for op in ops{match *op{
   Instr::Num(v)=>{stack[n]=v;n+=1},Instr::Q(i)=>{stack[n]=qs[i as usize];n+=1},
   Instr::TravelProduct(i,k)=>{stack[n]=q.travel_phase.unwrap_or(qs[i as usize]*q.ground_speed)*k;n+=1},
   Instr::Neg=>stack[n-1]=-stack[n-1],Instr::Cos=>stack[n-1]=stack[n-1].to_radians().cos(),
   Instr::Clamp=>{let hi=stack[n-1];let lo=stack[n-2];stack[n-3]=stack[n-3].max(lo).min(hi);n-=2},
   op=>{let b=stack[n-1];let a=stack[n-2];stack[n-2]=match op{Instr::Add=>a+b,Instr::Sub=>a-b,Instr::Mul=>a*b,Instr::Div=>if b==0.{0.}else{a/b},_=>unreachable!()};n-=1}
  }}
  let v=stack[0];if v.is_finite(){v}else{0.}
 }
}
struct Parser<'a>{s:&'a[u8],i:usize,out:Vec<Instr>,depth:u8}
impl Parser<'_>{
 fn ws(&mut self){while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace){self.i+=1}}
 fn eat(&mut self,c:u8)->bool{self.ws();if self.s.get(self.i)==Some(&c){self.i+=1;true}else{false}}
 fn need(&mut self,c:u8)->Result<(),String>{if self.eat(c){Ok(())}else{Err(format!("expected {}",c as char))}}
 fn expr(&mut self)->Result<(),String>{self.term()?;loop{if self.eat(b'+'){self.term()?;self.out.push(Instr::Add)}else if self.eat(b'-'){self.term()?;self.out.push(Instr::Sub)}else{break}}Ok(())}
 fn term(&mut self)->Result<(),String>{self.atom()?;loop{if self.eat(b'*'){self.atom()?;self.out.push(Instr::Mul)}else if self.eat(b'/'){self.atom()?;self.out.push(Instr::Div)}else{break}}Ok(())}
 fn atom(&mut self)->Result<(),String>{
  self.depth+=1;if self.depth>32{return Err("expression nesting limit".into());}
  let r=self.atom_inner();self.depth-=1;r
 }
 fn atom_inner(&mut self)->Result<(),String>{
  if self.eat(b'-'){self.atom()?;self.out.push(Instr::Neg);return Ok(())}
  if self.eat(b'+'){return self.atom()}
  if self.eat(b'('){self.expr()?;return self.need(b')')}
  self.ws();let start=self.i;
  if self.s.get(self.i).is_some_and(|b|b.is_ascii_digit()||*b==b'.'){
   while self.s.get(self.i).is_some_and(|b|b.is_ascii_digit()||*b==b'.'){self.i+=1}
   let n=std::str::from_utf8(&self.s[start..self.i]).map_err(|_|"utf8")?.parse::<f32>().map_err(|_|"number")?;
   if !n.is_finite(){return Err("nonfinite literal".into());}self.out.push(Instr::Num(n));return Ok(())
  }
  while self.s.get(self.i).is_some_and(|b|b.is_ascii_alphanumeric()||*b==b'.'||*b==b'_'){self.i+=1}
  let id=std::str::from_utf8(&self.s[start..self.i]).map_err(|_|"utf8")?.to_ascii_lowercase();
  match id.as_str(){
   "query.anim_time"=>self.out.push(Instr::Q(0)),"query.life_time"=>self.out.push(Instr::Q(1)),
   "query.ground_speed"=>self.out.push(Instr::Q(2)),"query.vine_length"=>self.out.push(Instr::Q(3)),
   "math.cos"=>{self.need(b'(')?;self.expr()?;self.need(b')')?;self.out.push(Instr::Cos)},
   "math.clamp"=>{self.need(b'(')?;self.expr()?;self.need(b',')?;self.expr()?;self.need(b',')?;self.expr()?;self.need(b')')?;self.out.push(Instr::Clamp)},
   _=>return Err(format!("unknown expression token {id}"))
  }Ok(())
 }
}
#[derive(Clone,Debug)]
struct VecExpr([Expr;3]);
impl VecExpr{
 fn read(v:&Value)->Result<Self,String>{let v=v.get("vector").unwrap_or(v);if let Some(a)=v.as_array(){if a.len()!=3{return Err("expected vector3".into());}Ok(Self([Expr::compile(&a[0])?,Expr::compile(&a[1])?,Expr::compile(&a[2])?]))}else{let n=Expr::compile(v)?;Ok(Self([n.clone(),n.clone(),n]))}}
 fn eval(&self,q:Query)->V{self.0.each_ref().map(|x|x.get(q))}
}
#[derive(Clone,Copy,Debug,PartialEq)]
enum Ease{Linear,Step,SineIn,SineOut,SineBoth,QuadIn,QuadBoth,CubicOut,CubicBoth,QuartBoth,ExpoBoth,BackIn,BackOut,BackBoth}
impl Ease{
 fn read(v:&Value)->Result<Self,String>{Ok(match v.get("easing").and_then(Value::as_str).unwrap_or("linear"){
 "linear"=>Self::Linear,"step"=>Self::Step,"easeInSine"=>Self::SineIn,"easeOutSine"=>Self::SineOut,"easeInOutSine"=>Self::SineBoth,
 "easeInQuad"=>Self::QuadIn,"easeInOutQuad"=>Self::QuadBoth,"easeOutCubic"=>Self::CubicOut,"easeInOutCubic"=>Self::CubicBoth,"easeInOutQuart"=>Self::QuartBoth,"easeInOutExpo"=>Self::ExpoBoth,
 "easeInBack"=>Self::BackIn,"easeOutBack"=>Self::BackOut,"easeInOutBack"=>Self::BackBoth,
 other=>return Err(format!("unknown easing {other}"))})}
 fn at(self,x:f32,arg:Option<f32>)->f32{use std::f32::consts::PI;
 let c=arg.unwrap_or(1.70158);
 let both=|p:i32|if x<0.5{(2.*x).powi(p)*0.5}else{1.-(2.*(1.-x)).powi(p)*0.5};
 match self{Self::Linear=>x,Self::Step=>if x>=1.{1.}else{let steps=arg.unwrap_or(1.).max(1.);(x*steps).floor()/steps},Self::SineIn=>1.-(x*PI/2.).cos(),Self::SineOut=>(x*PI/2.).sin(),Self::SineBoth=>(1.-(PI*x).cos())/2.,
 Self::QuadIn=>x*x,Self::QuadBoth=>both(2),Self::CubicOut=>1.-(1.-x).powi(3),Self::CubicBoth=>both(3),Self::QuartBoth=>both(4),
 Self::ExpoBoth=>if x<=0.||x>=1.{x}else if x<0.5{2f32.powf(20.*x-10.)/2.}else{(2.-2f32.powf(-20.*x+10.))/2.},
 Self::BackIn=>(c+1.)*x*x*x-c*x*x,Self::BackOut=>1.+(c+1.)*(x-1.).powi(3)+c*(x-1.).powi(2),
 Self::BackBoth=>{let c=c*1.525;if x<0.5{(2.*x).powi(2)*((c+1.)*2.*x-c)/2.}else{((2.*x-2.).powi(2)*((c+1.)*(2.*x-2.)+c)+2.)/2.}}
 }}
}
#[derive(Clone,Debug)]
struct Frame{t:f32,pre:VecExpr,post:VecExpr,easing:Ease,arg:Option<f32>,catmull:bool}
#[derive(Clone,Debug)]
struct Channel{frames:Vec<Frame>}
impl Channel{
 fn read(v:&Value)->Result<Self,String>{
  let mut frames=Vec::new();
  if v.is_array()||v.is_number()||v.is_string()||v.get("vector").is_some(){let val=VecExpr::read(v)?;frames.push(Frame{t:0.,pre:val.clone(),post:val,easing:Ease::Linear,arg:None,catmull:false});}
  else{let o=v.as_object().ok_or("channel must be object")?;
   for(k,f)in o{
    // Evoker 4.0.8 contains an incorrectly nested identity scale. It cannot alter rotation.
    if k=="scale"&&f.get("vector").and_then(Value::as_array).is_some_and(|v|v.len()==3&&v.iter().all(|n|n.as_f64()==Some(1.))){continue;}
    let t=k.parse::<f32>().map_err(|_|format!("invalid keyframe {k}"))?;if !t.is_finite()||t<0.||t>3600.{return Err("invalid key time".into());}
    let post=VecExpr::read(f.get("post").or_else(||f.get("pre")).unwrap_or(f))?;
    let pre=if let Some(v)=f.get("pre"){VecExpr::read(v)?}else{post.clone()};
    let catmull=match f.get("lerp_mode").and_then(Value::as_str){None|Some("linear")=>false,Some("catmullrom")=>true,Some(x)=>return Err(format!("unsupported interpolation {x}"))};
    let arg=f.get("easingArgs").and_then(Value::as_array).and_then(|x|x.first()).and_then(Value::as_f64).map(|x|x as f32);
    frames.push(Frame{t,pre,post,easing:Ease::read(f)?,arg,catmull});
   }
  }
  if frames.is_empty()||frames.len()>4096{return Err("invalid keyframe count".into());}
  frames.sort_by(|a,b|a.t.total_cmp(&b.t));if frames.windows(2).any(|w|w[0].t==w[1].t){return Err("duplicate keyframe".into());}Ok(Self{frames})
 }
 fn duration(&self)->f32{self.frames.last().unwrap().t}
 fn sample(&self,t:f32,q:Query)->V{
  let a=&self.frames;let i=a.partition_point(|f|f.t<=t);
  if i==0{return a[0].pre.eval(q);}if i==a.len(){return a[i-1].post.eval(q);}
  let left=&a[i-1];let right=&a[i];let p=left.post.eval(q);let r=right.pre.eval(q);let u=(t-left.t)/(right.t-left.t);
  if right.catmull{let p0=a[i.saturating_sub(2)].post.eval(q);let p3=a[(i+1).min(a.len()-1)].pre.eval(q);return std::array::from_fn(|j|0.5*((2.*p[j])+(-p0[j]+r[j])*u+(2.*p0[j]-5.*p[j]+4.*r[j]-p3[j])*u*u+(-p0[j]+3.*p[j]-3.*r[j]+p3[j])*u*u*u));}
  let u=right.easing.at(u,right.arg);std::array::from_fn(|j|p[j]+(r[j]-p[j])*u)
 }
}
#[derive(Default,Clone,Debug)]
struct Track{rotation:Option<Channel>,position:Option<Channel>,scale:Option<Channel>}
#[derive(Clone,Copy,Debug)]
pub struct Pose{pub rotation:V,pub position:V,pub scale:V}
impl Default for Pose{fn default()->Self{Self{rotation:[0.;3],position:[0.;3],scale:[1.;3]}}}
#[derive(Debug)]
pub struct Clip{pub length:f32,pub looping:bool,tracks:HashMap<String,Track>}
impl Clip{
 pub fn has_track(&self,name:&str)->bool{self.tracks.contains_key(name)}
 pub fn time(&self,t:f32)->f32{if self.length<=0.{return t.max(0.);}if self.looping{t.max(0.).rem_euclid(self.length)}else{t.clamp(0.,self.length)}}
 pub fn bone(&self,name:&str,t:f32,mut q:Query)->Pose{
  let Some(track)=self.tracks.get(name)else{return Pose::default();};let t=self.time(t);q.anim_time=t;
  Pose{rotation:track.rotation.as_ref().map_or([0.;3],|c|c.sample(t,q)),position:track.position.as_ref().map_or([0.;3],|c|c.sample(t,q)),scale:track.scale.as_ref().map_or([1.;3],|c|c.sample(t,q))}
 }
}
pub fn read(bytes:&[u8])->Result<HashMap<String,Clip>,String>{
 if bytes.len()>8*1024*1024{return Err("animation input size".into());}
 let d:Value=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
 let clips=d.get("animations").and_then(Value::as_object).ok_or("missing animations")?;
 if clips.len()>256{return Err("too many clips".into());}
 let mut out=HashMap::new();for(name,clip)in clips{
  let looping=match clip.get("loop"){Some(Value::Bool(b))=>*b,Some(Value::String(s)) if s=="hold_on_last_frame"=>false,None=>false,_=>return Err("invalid loop type".into())};
  let mut length=clip.get("animation_length").and_then(Value::as_f64).unwrap_or(0.)as f32;
  if !length.is_finite()||!(0.0..=3600.0).contains(&length){return Err("invalid clip length".into());}
  let mut tracks=HashMap::new();
  if let Some(bones)=clip.get("bones").and_then(Value::as_object){if bones.len()>255{return Err("too many tracks".into());}for(bone,obj)in bones{
   let mut track=Track::default();let obj=obj.as_object().ok_or("bone track object")?;
   for(kind,data)in obj{let ch=Channel::read(data).map_err(|e|format!("{name}/{bone}/{kind}: {e}"))?;length=length.max(ch.duration());match kind.as_str(){"rotation"=>track.rotation=Some(ch),"position"=>track.position=Some(ch),"scale"=>track.scale=Some(ch),_=>return Err(format!("unsupported channel {kind}"))}}
   tracks.insert(bone.clone(),track);
  }}out.insert(name.clone(),Clip{length,looping,tracks});
 }Ok(out)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn numeric_and_molang(){let v=Value::String("-Math.clamp(Math.cos(query.anim_time * 150) * (1 * 3), -360, 0.25)".into());let p=Expr::compile(&v).unwrap();assert!((p.get(Query{anim_time:0.,..Default::default()})+0.25).abs()<1e-6);assert!((p.get(Query{anim_time:1.2,..Default::default()})-3.).abs()<1e-5);}
 #[test]fn keyframes_and_boundary(){let d=br#"{"animations":{"test":{"loop":true,"animation_length":2,"bones":{"a":{"rotation":{"0":{"vector":[0,0,0]},"2":{"vector":[10,20,30],"easing":"easeInOutSine"}}}}}}}"#;let a=read(d).unwrap();let c=&a["test"];let v=c.bone("a",1.,Query::default()).rotation;assert!((v[0]-5.).abs()<1e-5);assert_eq!(c.bone("a",2.,Query::default()).rotation,[0.;3]);}
 #[test]fn all_source_animations_report(){let root=crate::reference_path("animations");if !root.is_dir(){return;}let(mut passed,mut failed)=(0,Vec::new());for f in std::fs::read_dir(root).unwrap(){let f=f.unwrap();if f.path().extension().and_then(|e|e.to_str())!=Some("json"){continue;}match read(&std::fs::read(f.path()).unwrap()){Ok(a)=>{assert!(!a.is_empty());passed+=1},Err(e)=>failed.push(format!("{}: {e}",f.file_name().to_string_lossy()))}}println!("{passed} parsed; failures: {failed:?}");assert!(failed.is_empty());assert_eq!(passed,38);}
}
#[cfg(test)]mod rigid_contract_tests{use super::*;#[test]fn rigid_renderers_have_only_unit_scale_in_their_clips(){for file in ["drowned_necromancer","redstone_golem","geomancer","iceologer","necromancer","royal_guard","skeleton_vanguard","windcaller","wraith"]{let path=crate::reference_path(&format!("animations/{file}.animation.json"));if !path.is_file(){continue;}let bytes=std::fs::read(&path).unwrap_or_else(|e|panic!("{}: {e}",path.display()));for(name,clip)in read(&bytes).unwrap(){if file=="wraith"&&name=="wraith_teleport"{continue;}for bone in clip.tracks.keys(){for step in 0..=120{let t=clip.length*step as f32/120.;let q=Query{life_time:t,ground_speed:0.3,..Default::default()};let p=clip.bone(bone,t,q);assert!(p.scale.iter().all(|v|(*v-1.).abs()<1e-5),"{file}/{name}/{bone} t={t} scale={:?}",p.scale);}}}}}}
// Source locomotion expressions multiply an ever-growing clock by instantaneous
// velocity. Acceleration then resets the entire phase in one frame. Recognize
// only that exact RPN product, retaining the original amplitude, offset,
// speed factors, math and unrelated clocks. A source-only query can omit phase.
fn stabilize_travel_products(ops:Vec<Instr>)->Vec<Instr>{
 let mut out=Vec::with_capacity(ops.len());let mut i=0;
 while i<ops.len(){
  if let Some([Instr::Q(clock @ (0|1)),Instr::Q(2),Instr::Num(k),Instr::Mul,Instr::Mul])=ops.get(i..i+5){
   out.push(Instr::TravelProduct(*clock,*k));i+=5;
  }else{out.push(ops[i]);i+=1;}
 }
 out
}
#[cfg(test)]mod travel_tests{
 use super::*;
 #[test]fn equal_constant_velocity_and_continuity_when_speed_changes(){
  let expr=Expr::compile(&Value::String("Math.cos(query.life_time * (query.ground_speed * 300)) * 25".into())).unwrap();
  let mut q=Query{life_time:80.,ground_speed:0.2,..Default::default()};
  let reference=expr.get(q);q.travel_phase=Some(16.);assert!((expr.get(q)-reference).abs()<0.0001);
  q.ground_speed=0.0625;q.life_time+=0.05;q.travel_phase=Some(16.+0.0625*0.05);
  let stable=expr.get(q);assert!((stable-reference).abs()<0.4);
  q.travel_phase=None;assert!((expr.get(q)-reference).abs()>5.);
 }
 #[test]fn independent_clocks_and_amplitude_are_not_rewritten(){
  let expr=Expr::compile(&Value::String("query.ground_speed * 10 + Math.cos(query.anim_time * 150)".into())).unwrap();
  let q=Query{anim_time:1.,ground_speed:0.2,travel_phase:Some(19.),..Default::default()};
  let mut p=q;p.travel_phase=None;assert_eq!(expr.get(q),expr.get(p));
 }
}