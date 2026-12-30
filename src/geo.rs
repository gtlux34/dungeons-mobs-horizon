//! Bounded GeckoLib 3 / Bedrock 1.12 geometry reader.
//! Reads externally supplied geometry from the pinned upstream resource JAR.
//! No game artwork is embedded here. Baking and pose evaluation are separate.
use serde::Deserialize;
use std::collections::{BTreeMap,HashMap,HashSet};

const MAX_BYTES:usize=4*1024*1024;
const MAX_BONES:usize=255; // One extra root in a single Horizon kept model (256 budget).
const MAX_CUBES:usize=8192/6;
type V3=[f32;3];
type V2=[f32;2];

#[derive(Debug,Deserialize)]
struct Document{#[serde(rename="minecraft:geometry")]geometry:Vec<Geometry>}
#[derive(Debug,Deserialize)]
pub struct Geometry{
    pub description:Description,
    pub bones:Vec<Bone>,
}
#[derive(Debug,Deserialize)]
pub struct Description{
    pub identifier:String,
    pub texture_width:u32,
    pub texture_height:u32,
}
#[derive(Debug,Deserialize)]
pub struct Bone{
    pub name:String,
    pub parent:Option<String>,
    #[serde(default)]pub pivot:V3,
    #[serde(default)]pub rotation:V3,
    #[serde(default)]pub mirror:bool,
    #[serde(default)]pub cubes:Vec<Cube>,
}
#[derive(Debug,Deserialize)]
pub struct Cube{
    pub origin:V3,
    pub size:V3,
    pub uv:Uv,
    pub pivot:Option<V3>,
    #[serde(default)]pub rotation:V3,
    #[serde(default)]pub inflate:f32,
    pub mirror:Option<bool>,
}
#[derive(Debug,Deserialize)]
#[serde(untagged)]
pub enum Uv{Box(V2),Faces(BTreeMap<String,FaceUv>)}
#[derive(Debug,Deserialize)]
pub struct FaceUv{pub uv:V2,pub uv_size:Option<V2>}
pub struct Rig{pub geometry:Geometry,pub parents:Vec<Option<usize>>,pub order:Vec<usize>,pub cubes:usize}

fn finite(values:&[f32])->bool{values.iter().all(|v|v.is_finite()&&v.abs()<=32768.)}
pub fn read(bytes:&[u8])->Result<Rig,String>{
    if bytes.len()>MAX_BYTES{return Err("geometry exceeds input budget".into());}
    let mut doc:Document=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    if doc.geometry.len()!=1{return Err("expected exactly one geometry; explicit selection needed".into());}
    let g=doc.geometry.remove(0);
    if g.bones.is_empty()||g.bones.len()>MAX_BONES{return Err(format!("bone count {} exceeds supported retained-model limit",g.bones.len()));}
    if !(1..=4096).contains(&g.description.texture_width)||!(1..=4096).contains(&g.description.texture_height){return Err("texture dimensions out of bounds".into());}
    let mut indices=HashMap::with_capacity(g.bones.len());
    let mut cubes=0usize;
    for(i,b)in g.bones.iter().enumerate(){
        if b.name.is_empty()||b.name.len()>128||indices.insert(b.name.as_str(),i).is_some(){return Err(format!("invalid/duplicate bone {}",b.name));}
        if !finite(&b.pivot)||!finite(&b.rotation){return Err(format!("invalid transform {}",b.name));}
        cubes=cubes.checked_add(b.cubes.len()).ok_or("cube count overflow")?;
        if cubes>MAX_CUBES{return Err("cube count exceeds retained polygon budget".into());}
        for c in &b.cubes{
            if !finite(&c.origin)||!finite(&c.size)||c.size.iter().any(|v|*v<0.)||!finite(&c.rotation)||!finite(&[c.inflate])||c.pivot.is_some_and(|p|!finite(&p)){return Err(format!("invalid cube in {}",b.name));}
            match &c.uv{
                Uv::Box(v)=>if !finite(v){return Err("box UV out of bounds".into());},
                Uv::Faces(faces)=>{
                    if faces.len()>6{return Err("too many cube faces".into());}
                    for(face,v)in faces{
                        if !matches!(face.as_str(),"north"|"south"|"east"|"west"|"up"|"down")||!finite(&v.uv)||v.uv_size.is_some_and(|s|!finite(&s)){return Err(format!("invalid face UV: {face}"));}
                    }
                }
            }
        }
    }
    let mut parents=Vec::with_capacity(g.bones.len());
    for b in &g.bones{
        parents.push(match &b.parent{None=>None,Some(n)=>Some(*indices.get(n.as_str()).ok_or_else(||format!("unknown parent {n} for {}",b.name))?)})
    }
    // Iterative, stable parent-first traversal; handles arbitrarily ordered children and rejects cycles.
    let mut order=Vec::with_capacity(g.bones.len());let mut seen=HashSet::new();
    while order.len()<g.bones.len(){
        let before=order.len();
        for(i,p)in parents.iter().enumerate(){if !seen.contains(&i)&&p.is_none_or(|p|seen.contains(&p)){seen.insert(i);order.push(i);}}
        if order.len()==before{return Err("cyclic bone hierarchy".into());}
    }
    Ok(Rig{geometry:g,parents,order,cubes})
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn accepts_out_of_order_parent_and_face_uv(){
  let txt=br#"{"minecraft:geometry":[{"description":{"identifier":"geometry.test","texture_width":64,"texture_height":64},"bones":[{"name":"child","parent":"root","pivot":[0,3,0],"cubes":[{"origin":[0,0,0],"size":[2,2,2],"uv":{"north":{"uv":[0,0],"uv_size":[2,2]},"up":{"uv":[4,4],"uv_size":[-2,-2]}}}]},{"name":"root"}]}]}"#;
  let g=read(txt).unwrap();assert_eq!(g.order,vec![1,0]);assert_eq!(g.parents,vec![Some(1),None]);assert_eq!(g.cubes,1);
 }
 #[test]fn rejects_cycles_missing_parents_and_bad_sizes(){
  for bones in [r#"[{"name":"a","parent":"b"},{"name":"b","parent":"a"}]"#,r#"[{"name":"a","parent":"missing"}]"#,r#"[{"name":"a"},{"name":"a"}]"#,r#"[{"name":"a","cubes":[{"origin":[0,0,0],"size":[-1,1,1],"uv":[0,0]}]}]"#]{
   let txt=format!(r#"{{"minecraft:geometry":[{{"description":{{"identifier":"geometry.x","texture_width":16,"texture_height":16}},"bones":{bones}}}]}}"#);
   assert!(read(txt.as_bytes()).is_err());
  }
 }
 #[test]fn all_local_original_geometry_files(){
  let root=crate::reference_path("geo");
  if !root.is_dir(){return;} // Original resources are not part of public source; mandatory synthetic tests run everywhere.
  let mut count=0;
  for f in std::fs::read_dir(root).unwrap(){let f=f.unwrap();if f.path().extension().and_then(|x|x.to_str())!=Some("json"){continue;}
    let rig=read(&std::fs::read(f.path()).unwrap()).unwrap_or_else(|e|panic!("{}: {e}",f.path().display()));
    println!("{}: {} bones, {} cubes",f.file_name().to_string_lossy(),rig.geometry.bones.len(),rig.cubes);count+=1;
  }
  assert_eq!(count,35);
 }
}
