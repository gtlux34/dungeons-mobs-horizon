//! Bake externally supplied GeckoLib geometry once, preserving face count and UVs.
//! Coordinate/UV conventions are adapted from MIT GeckoLib 3 GeoBuilder/GeoCube/GeoQuad
//! (Forge 1.19, commit 6b17247dc9d6ae701e54e2145e309af8ffb4f6b1); license in NOTICE.
use crate::geo::{Rig,Cube,Uv};
use mod_api::*;
type V=[f32;3];
type M=[V;3];
fn add(a:V,b:V)->V{std::array::from_fn(|i|a[i]+b[i])}
fn sub(a:V,b:V)->V{std::array::from_fn(|i|a[i]-b[i])}
fn gx(v:V)->V{[-v[0],v[1],v[2]]}
fn gr(v:V)->V{[-v[0].to_radians(),-v[1].to_radians(),v[2].to_radians()]}
fn rot(r:V)->M{
    let (sx,cx)=r[0].sin_cos();let(sy,cy)=r[1].sin_cos();let(sz,cz)=r[2].sin_cos();
    [[cz*cy,sz*cy,-sy],[cz*sy*sx-sz*cx,sz*sy*sx+cz*cx,cy*sx],[cz*sy*cx+sz*sx,sz*sy*cx-cz*sx,cy*cx]]
}
fn matvec(m:M,v:V)->V{std::array::from_fn(|i|m[0][i]*v[0]+m[1][i]*v[1]+m[2][i]*v[2])}
fn mul(a:M,b:M)->M{b.map(|v|matvec(a,v))}
fn euler(m:M)->V{let[a,b,c]=m;let cy=a[0].hypot(a[1]);let(x,z)=if cy>1e-6{(b[2].atan2(c[2]),a[1].atan2(a[0]))}else{((-c[1]).atan2(b[1]),0.)};[x,(-a[2]).atan2(cy),z]}
#[derive(Clone,Copy)]struct World{p:V,r:M}
impl World{
    const fn identity()->Self{Self{p:[0.;3],r:[[1.,0.,0.],[0.,1.,0.],[0.,0.,1.]]}}
    fn child(self,offset:V,rotation:V)->Self{Self{p:add(self.p,matvec(self.r,offset)),r:mul(self.r,rot(rotation))}}
    fn pose(self)->PartPose{let a=euler(self.r);PartPose::offset_and_rotation(self.p[0],self.p[1],self.p[2],a[0],a[1],a[2])}
}
/// Attach secondary armor meshes to an already evaluated body bone, retaining the
/// difference between their original pivots rather than collapsing all child pivots.
pub fn attached_pose(parent:PartPose,offset:[f32;3],rotation:[f32;3])->PartPose{
 World{p:[parent.x,parent.y,parent.z],r:rot([parent.x_rot,parent.y_rot,parent.z_rot])}.child(offset,rotation).pose()
}
// Order and UV regions follow GeckoLib 3's cube conversion. Raw Bedrock x is reflected,
// y stays up and z is unchanged. Cube rotations are baked around their own absolute pivots.
fn cube_faces(c:&Cube,bone_pivot:V,bone_mirror:bool,w:u32,h:u32)->Vec<ModelPolygon>{
    let o=[-c.origin[0]-c.size[0],c.origin[1],c.origin[2]];
    let inflate=c.inflate;
    let lo=o.map(|n|n-inflate);let hi=std::array::from_fn::<_,3,_>(|i|o[i]+c.size[i]+inflate);
    let p=[[lo[0],lo[1],lo[2]],[lo[0],lo[1],hi[2]],[lo[0],hi[1],lo[2]],[lo[0],hi[1],hi[2]],
           [hi[0],lo[1],lo[2]],[hi[0],lo[1],hi[2]],[hi[0],hi[1],lo[2]],[hi[0],hi[1],hi[2]]];
    let cube_pivot=gx(c.pivot.unwrap_or([0.;3]));let r=rot(gr(c.rotation));
    let p=p.map(|v|sub(add(cube_pivot,matvec(r,sub(v,cube_pivot))),bone_pivot));
    let mirror=c.mirror.unwrap_or(false);
    let swap=mirror||bone_mirror;
    let mut faces=[[3,2,0,1],[6,7,5,4],[2,6,4,0],[7,3,1,5],[3,7,6,2],[0,4,5,1]];
    if swap{faces.swap(0,1);if matches!(c.uv,Uv::Faces(_)){faces.swap(4,5);}}
    let names=["west","east","north","south","up","down"];
    let normals=[[-1.,0.,0.],[1.,0.,0.],[0.,0.,-1.],[0.,0.,1.],[0.,1.,0.],[0.,-1.,0.]];
    let [x,y,z]=c.size.map(f32::floor);
    let mut polys=Vec::with_capacity(6);
    for i in 0..6{
        let rect=match &c.uv{
            Uv::Box([u,v])=>Some(match i{
              0=>([u+z+x,v+z],[z,y]),1=>([*u,v+z],[z,y]),2=>([u+z,v+z],[x,y]),3=>([u+z+x+z,v+z],[x,y]),4=>([u+z,*v],[x,z]),_=>([u+z+x,v+z],[x,-z])}),
            Uv::Faces(map)=>map.get(names[i]).and_then(|f|f.uv_size.map(|size|(f.uv,size))),
        };
        let Some(([u,v],[du,dv]))=rect else{continue;};
        let (u0,u1)=(u/w as f32,(u+du)/w as f32);let(v0,v1)=(v/h as f32,(v+dv)/h as f32);
        let uv=if mirror{[[u0,v0],[u1,v0],[u1,v1],[u0,v1]]}else{[[u1,v0],[u0,v0],[u0,v1],[u1,v1]]};
        let vertices=std::array::from_fn(|j|ModelVertex::new(p[faces[i][j]],uv[j][0],uv[j][1]));
        let mut normal=normals[i];if mirror{normal[0]*=-1.;}
        polys.push(ModelPolygon::new(vertices,matvec(r,normal)));
    }
    polys
}
pub struct BakedRig{pub flat:ModelPart,pub face_count:usize,pub names:Vec<String>}
/// A rest-pose bake for any of the original geometry files. Every bone (even empty parent joints)
/// gets a stable index; child part poses are absolute because the retained model is shallow.
pub fn bake(rig:&Rig)->BakedRig{
    let g=&rig.geometry;let mut world=vec![World::identity();g.bones.len()];
    let pivots:Vec<_>=g.bones.iter().map(|b|gx(b.pivot)).collect();
    for &i in &rig.order{
        let b=&g.bones[i];let (parent,offset)=match rig.parents[i]{Some(p)=>(world[p],sub(pivots[i],pivots[p])),None=>(World::identity(),pivots[i])};
        world[i]=parent.child(offset,gr(b.rotation));
    }
    let mut faces=0;
    let parts=g.bones.iter().enumerate().map(|(i,b)|{
        let polys=b.cubes.iter().flat_map(|c|cube_faces(c,pivots[i],b.mirror,g.description.texture_width,g.description.texture_height)).collect::<Vec<_>>();
        faces+=polys.len();(b.name.clone(),ModelPart::new(polys,vec![],world[i].pose()))
    }).collect();
    BakedRig{flat:ModelPart::new(vec![],parts,PartPose::ZERO),face_count:faces,names:g.bones.iter().map(|b|b.name.clone()).collect()}
}
/// Evaluate a rigid animation against the original hierarchy, then flatten into absolute
/// retained poses. Non-unit scale needs an exact matrix path; do not silently discard it.
pub fn rigid_poses(rig:&Rig,clip:&crate::animation::Clip,t:f32,q:crate::animation::Query,head:Option<(&str,[f32;2])>,out:&mut[PartPose])->bool{
    rigid_sampled_poses(rig,head,out,|_,name|clip.bone(name,t,q))
}
/// Compose each sampled local animation pose through the original hierarchy.
pub fn rigid_sampled_poses(rig:&Rig,head:Option<(&str,[f32;2])>,out:&mut[PartPose],sample:impl FnMut(usize,&str)->crate::animation::Pose)->bool{
    rigid_sampled_subset(rig,head,None,out,&rig.order,sample)
}
// The precomputed subset contains visible anchors and all their ancestors
// in the original hierarchy order. Unused static thorns and hidden segments
// need no per-frame animation or matrix evaluation.
pub fn rigid_sampled_subset(rig:&Rig,head:Option<(&str,[f32;2])>,rotator:Option<(&str,[f32;2])>,out:&mut[PartPose],order:&[usize],mut sample:impl FnMut(usize,&str)->crate::animation::Pose)->bool{
    let g=&rig.geometry;if out.len()!=g.bones.len(){return false;}
    let mut world=[World::identity();255];
    for &i in order{
        let b=&g.bones[i];let anim=sample(i,&b.name);
        if anim.scale.iter().any(|s|(*s-1.).abs()>1e-5){return false;}
        let pivot=gx(b.pivot);
        let(parent,offset)=match rig.parents[i]{Some(p)=>(world[p],sub(pivot,gx(g.bones[p].pivot))),None=>(World::identity(),pivot)};
        let mut a=add(gr(b.rotation),gr(anim.rotation));
        for (name,r) in [head,rotator].into_iter().flatten(){if b.name==name{a[0]+=r[0];a[1]+=r[1];}}
        world[i]=parent.child(add(offset,gx(anim.position)),a);out[i]=world[i].pose();
    }true
}
/// Rigid pose evaluation with a uniform animation scale at the sole root.
/// The caller applies that scale around the animated root pivot to the body
/// and attached armor together, so vanish/appear never drop individual bones.
pub fn uniform_root_poses(rig:&Rig,clip:&crate::animation::Clip,t:f32,q:crate::animation::Query,head:Option<(&str,[f32;2])>,out:&mut[PartPose])->Option<(usize,f32)>{
 let g=&rig.geometry;if out.len()!=g.bones.len(){return None;}let mut world=[World::identity();255];let mut root=None;
 for &i in &rig.order{let b=&g.bones[i];let anim=clip.bone(&b.name,t,q);if rig.parents[i].is_none(){if root.is_some()||anim.scale.iter().any(|s|(*s-anim.scale[0]).abs()>1e-5){return None;}root=Some((i,anim.scale[0]));}else if anim.scale.iter().any(|s|(*s-1.).abs()>1e-5){return None;}
 let pivot=gx(b.pivot);let(parent,offset)=match rig.parents[i]{Some(p)=>(world[p],sub(pivot,gx(g.bones[p].pivot))),None=>(World::identity(),pivot)};
 let mut a=add(gr(b.rotation),gr(anim.rotation));if let Some((name,r))=head{if b.name==name{a[0]+=r[0];a[1]+=r[1];}}
 world[i]=parent.child(add(offset,gx(anim.position)),a);out[i]=world[i].pose();
 }root
}
/// Flatten positive uniform subtree scales exactly. The Illusioner's arm
/// visibility animation uses zero and interpolated uniform scales. Root scale
/// is represented outside the model, so attachments retain the same transform.
pub fn uniform_root_visibility_poses(rig:&Rig,clip:&crate::animation::Clip,t:f32,q:crate::animation::Query,head:Option<(&str,[f32;2])>,out:&mut[PartPose],hidden:&mut[bool])->Option<(usize,f32)>{
 uniform_root_visibility_sampled_poses(rig,head,out,hidden,|_,name|clip.bone(name,t,q))
}
pub fn uniform_root_visibility_sampled_poses(rig:&Rig,head:Option<(&str,[f32;2])>,out:&mut[PartPose],hidden:&mut[bool],mut sample:impl FnMut(usize,&str)->crate::animation::Pose)->Option<(usize,f32)>{
 let g=&rig.geometry;if out.len()!=g.bones.len()||hidden.len()!=out.len(){return None;}let mut world=[World::identity();255];let mut scales=[1.;255];let mut root=None;
 for &i in &rig.order{let b=&g.bones[i];let anim=sample(i,&b.name);if anim.scale.iter().any(|s|!s.is_finite()||(*s-anim.scale[0]).abs()>1e-5)||anim.scale[0]<0.{return None;}let v=anim.scale[0];let parent_scale=rig.parents[i].map_or(1.,|p|scales[p]);if rig.parents[i].is_none(){if root.is_some(){return None;}root=Some((i,v));scales[i]=1.;}else{scales[i]=parent_scale*v;}hidden[i]=scales[i]<=1e-5;
 let pivot=gx(b.pivot);let(parent,offset)=match rig.parents[i]{Some(p)=>(world[p],sub(pivot,gx(g.bones[p].pivot))),None=>(World::identity(),pivot)};let mut a=add(gr(b.rotation),gr(anim.rotation));if let Some((name,r))=head{if b.name==name{a[0]+=r[0];a[1]+=r[1];}}let off=add(offset,gx(anim.position)).map(|v|v*parent_scale);world[i]=parent.child(off,a);let mut p=world[i].pose();p.x_scale=scales[i];p.y_scale=scales[i];p.z_scale=scales[i];out[i]=p;
 }root
}
/// Evaluate a single joint via its ancestor chain, for a tick-rate particle
/// attachment. No heap allocation and no evaluation of unrelated model parts.
pub fn one_rigid_pose(rig:&Rig,clip:&crate::animation::Clip,t:f32,q:crate::animation::Query,index:usize)->Option<PartPose>{one_rigid_pose_extra(rig,clip,t,q,index,None,None)}
pub fn one_rigid_pose_extra(rig:&Rig,clip:&crate::animation::Clip,t:f32,q:crate::animation::Query,index:usize,head:Option<(&str,[f32;2])>,rotator:Option<(&str,[f32;2])>)->Option<PartPose>{
 let g=&rig.geometry;let mut chain=[0usize;255];let mut n=0;let mut p=Some(index);
 while let Some(i)=p{if n>=chain.len()||i>=g.bones.len(){return None;}chain[n]=i;n+=1;p=rig.parents[i];}
 let mut w=World::identity();for &i in chain[..n].iter().rev(){let b=&g.bones[i];let a=clip.bone(&b.name,t,q);if a.scale.iter().any(|s|(*s-1.).abs()>1e-5){return None;}let off=sub(gx(b.pivot),rig.parents[i].map_or([0.;3],|v|gx(g.bones[v].pivot)));let mut angle=add(gr(b.rotation),gr(a.rotation));for (name,r) in [head,rotator].into_iter().flatten(){if b.name==name{angle[0]+=r[0];angle[1]+=r[1];}}w=w.child(add(off,gx(a.position)),angle);}Some(w.pose())
}
/// Shallow original hierarchies can use native local transforms, preserving
/// anisotropic scales (including a zero scale) without approximating shear.
pub fn bake_hierarchy(rig:&Rig)->Option<(ModelPart,Vec<u32>)>{
 let n=rig.geometry.bones.len();let mut children=vec![Vec::new();n];let mut roots=Vec::new();
 let mut paths=vec![String::new();n];let mut depth=vec![0;n];
 for &i in &rig.order{let b=&rig.geometry.bones[i];if let Some(p)=rig.parents[i]{children[p].push(i);paths[i]=format!("{}/{}",paths[p],b.name);depth[i]=depth[p]+1;}else{roots.push(i);paths[i]=b.name.clone();depth[i]=1;}}
 if depth.iter().any(|&x|x>10){return None;}
 fn build(i:usize,rig:&Rig,children:&[Vec<usize>])->ModelPart{
  let g=&rig.geometry;let b=&g.bones[i];let pivot=gx(b.pivot);let parent=rig.parents[i].map_or([0.;3],|p|gx(g.bones[p].pivot));
  let off=sub(pivot,parent);let rot=gr(b.rotation);
  let polys=b.cubes.iter().flat_map(|c|cube_faces(c,pivot,b.mirror,g.description.texture_width,g.description.texture_height)).collect();
  let nodes=children[i].iter().map(|&c|(g.bones[c].name.clone(),build(c,rig,children))).collect();
  ModelPart::new(polys,nodes,PartPose::offset_and_rotation(off[0],off[1],off[2],rot[0],rot[1],rot[2]))
 }
 let tree=ModelPart::new(vec![],roots.iter().map(|&i|(rig.geometry.bones[i].name.clone(),build(i,rig,&children))).collect(),PartPose::ZERO);
 let indices=paths.iter().map(|p|tree.part_index(p)).collect::<Option<Vec<_>>>()?;
 Some((tree,indices))
}
/// Split a deep original skeleton into bounded subtrees, not flattened geometry.
/// Ancestor transforms are applied on the draw stack, retaining nonuniform scales.
pub struct HierarchyChunk{pub tree:ModelPart,pub indices:Vec<(usize,u32)>,pub ancestors:Vec<usize>}
pub fn split_hierarchy(rig:&Rig,max_depth:usize)->Option<Vec<HierarchyChunk>>{
 if max_depth==0||max_depth>4{return None;}let g=&rig.geometry;let n=g.bones.len();let mut children=vec![Vec::new();n];let mut roots=Vec::new();
 for &i in &rig.order{if let Some(p)=rig.parents[i]{children[p].push(i);}else{roots.push(i);}}
 fn make(i:usize,depth:usize,limit:usize,rig:&Rig,children:&[Vec<usize>],path:String,paths:&mut Vec<(usize,String)>,cuts:&mut Vec<usize>)->ModelPart{
  let g=&rig.geometry;let b=&g.bones[i];let p=gx(b.pivot);let parent=rig.parents[i].map_or([0.;3],|v|gx(g.bones[v].pivot));let off=sub(p,parent);let r=gr(b.rotation);
  paths.push((i,path.clone()));let polys=b.cubes.iter().flat_map(|c|cube_faces(c,p,b.mirror,g.description.texture_width,g.description.texture_height)).collect();
  let mut nodes=Vec::new();for &j in &children[i]{if depth==limit{cuts.push(j);}else{let name=g.bones[j].name.clone();let child=make(j,depth+1,limit,rig,children,format!("{path}/{name}"),paths,cuts);nodes.push((name,child));}}
  ModelPart::new(polys,nodes,PartPose::offset_and_rotation(off[0],off[1],off[2],r[0],r[1],r[2]))
 }
 let mut chunks=Vec::new();while let Some(root)=roots.pop(){let name=g.bones[root].name.clone();let mut paths=Vec::new();let node=make(root,1,max_depth,rig,&children,name.clone(),&mut paths,&mut roots);let tree=ModelPart::new(vec![],vec![(name,node)],PartPose::ZERO);
  let indices=paths.iter().map(|(i,p)|Some((*i,tree.part_index(p)?))).collect::<Option<Vec<_>>>()?;
  let mut ancestors=Vec::new();let mut parent=rig.parents[root];while let Some(i)=parent{ancestors.push(i);parent=rig.parents[i];}ancestors.reverse();
  chunks.push(HierarchyChunk{tree,indices,ancestors});
 }Some(chunks)
}
pub fn apply_local_transform(d:&mut dyn BlockEntityDrawContext,p:PartPose){
 d.translate([p.x/16.,p.y/16.,p.z/16.]);
 if p.z_rot!=0.{d.rotate_about([0.,0.,1.],p.z_rot.to_degrees(),[0.;3]);}
 if p.y_rot!=0.{d.rotate_about([0.,1.,0.],p.y_rot.to_degrees(),[0.;3]);}
 if p.x_rot!=0.{d.rotate_about([1.,0.,0.],p.x_rot.to_degrees(),[0.;3]);}
 if [p.x_scale,p.y_scale,p.z_scale]!=[1.;3]{d.scale([p.x_scale,p.y_scale,p.z_scale]);}
}
pub fn local_poses(rig:&Rig,clip:&crate::animation::Clip,t:f32,q:crate::animation::Query,out:&mut[PartPose])->bool{
 local_sampled_poses(rig,out,|_,name|clip.bone(name,t,q))
}
pub fn local_sampled_poses(rig:&Rig,out:&mut[PartPose],mut sample:impl FnMut(usize,&str)->crate::animation::Pose)->bool{
 let g=&rig.geometry;if g.bones.len()!=out.len(){return false;}
 for(i,b)in g.bones.iter().enumerate(){let a=sample(i,&b.name);let off=add(sub(gx(b.pivot),rig.parents[i].map_or([0.;3],|p|gx(g.bones[p].pivot))),gx(a.position));let r=add(gr(b.rotation),gr(a.rotation));
  let mut p=PartPose::offset_and_rotation(off[0],off[1],off[2],r[0],r[1],r[2]);
  p.x_scale=a.scale[0];p.y_scale=a.scale[1];p.z_scale=a.scale[2];if !p.is_finite(){return false;}out[i]=p;
 }true
}
/// Merge rigid, unanimated subtrees into their nearest animated ancestor.
/// Local vertex/normal transforms are baked once. Animated ancestor scales
/// still apply on the native pose stack, preserving nonuniform deformation.
pub struct GeometryGroup{pub mesh:ModelPart,pub chain:Vec<usize>}
pub fn static_groups(rig:&Rig,clips:&[&crate::animation::Clip])->Option<Vec<GeometryGroup>>{
 let g=&rig.geometry;let n=g.bones.len();let mut active=vec![false;n];
 for(i,b)in g.bones.iter().enumerate(){if rig.parents[i].is_none()||clips.iter().any(|c|c.has_track(&b.name)){let mut node=Some(i);while let Some(j)=node{active[j]=true;node=rig.parents[j];}}}
 let mut anchor=vec![0;n];let mut local=vec![World::identity();n];let mut polys:Vec<Vec<ModelPolygon>>=(0..n).map(|_|Vec::new()).collect();
 for &i in &rig.order{let b=&g.bones[i];let pivot=gx(b.pivot);
  if active[i]{anchor[i]=i;}else{let parent=rig.parents[i]?;anchor[i]=anchor[parent];local[i]=local[parent].child(sub(pivot,gx(g.bones[parent].pivot)),gr(b.rotation));}
  let w=local[i];for mut poly in b.cubes.iter().flat_map(|c|cube_faces(c,pivot,b.mirror,g.description.texture_width,g.description.texture_height)){
   for vertex in &mut poly.vertices{vertex.pos=add(w.p,matvec(w.r,vertex.pos));}poly.normal=matvec(w.r,poly.normal);
   polys[anchor[i]].push(poly);
  }
 }
 let mut out=Vec::new();for &i in &rig.order{if polys[i].is_empty(){continue;}let mut chain=Vec::new();let mut p=Some(i);while let Some(j)=p{chain.push(j);p=rig.parents[j];}chain.reverse();let mesh=ModelPart::new(std::mem::take(&mut polys[i]),vec![],PartPose::ZERO);out.push(GeometryGroup{mesh,chain});}
 Some(out)
}
pub fn local_pose_at(rig:&Rig,clip:&crate::animation::Clip,t:f32,q:crate::animation::Query,i:usize)->Option<PartPose>{
 let g=&rig.geometry;let b=g.bones.get(i)?;let a=clip.bone(&b.name,t,q);let off=add(sub(gx(b.pivot),rig.parents[i].map_or([0.;3],|p|gx(g.bones[p].pivot))),gx(a.position));let r=add(gr(b.rotation),gr(a.rotation));let mut p=PartPose::offset_and_rotation(off[0],off[1],off[2],r[0],r[1],r[2]);
 p.x_scale=a.scale[0];p.y_scale=a.scale[1];p.z_scale=a.scale[2];p.is_finite().then_some(p)
}
#[cfg(test)]
mod grouping_tests {
 use super::*;
 #[test]fn tornado_static_groups_preserve_all_faces(){let geo=crate::reference_path("geo/windcaller_tornado.geo.json");let anim=crate::reference_path("animations/windcaller_tornado.animation.json");if !geo.is_file(){return;}
  let rig=crate::geo::read(&std::fs::read(geo).unwrap()).unwrap();let clips=crate::animation::read(&std::fs::read(anim).unwrap()).unwrap();let refs:Vec<_>=clips.values().collect();let groups=static_groups(&rig,&refs).unwrap();let orig=bake(&rig);
  assert_eq!(groups.iter().map(|g|g.mesh.polygons.len()).sum::<usize>(),orig.face_count);assert!(groups.len()<=8);assert_eq!(rig.geometry.bones.len(),122);println!("Tornado: {} original bones, {} retained geometry groups, {} preserved faces.",rig.geometry.bones.len(),groups.len(),orig.face_count);
  // At rest compare every face and UV in world space via a quantized centroid
  // and normal. This also catches lost or duplicated triangles and mirror UV.
  let g=&rig.geometry;let mut world=vec![World::identity();g.bones.len()];for &i in &rig.order{let b=&g.bones[i];let p=rig.parents[i];world[i]=p.map_or(World::identity(),|j|world[j]).child(sub(gx(b.pivot),p.map_or([0.;3],|j|gx(g.bones[j].pivot))),gr(b.rotation));}
  fn sig(poly:&ModelPolygon,w:World)->[i32;9]{let mut center=[0.;3];for v in &poly.vertices{let p=add(w.p,matvec(w.r,v.pos));for k in 0..3{center[k]+=p[k]*0.25;}}let n=matvec(w.r,poly.normal);[ (center[0]*100.).round()as i32,(center[1]*100.).round()as i32,(center[2]*100.).round()as i32,(n[0]*100.).round()as i32,(n[1]*100.).round()as i32,(n[2]*100.).round()as i32,(poly.vertices[0].u*4096.).round()as i32,(poly.vertices[0].v*4096.).round()as i32,(poly.vertices[2].u*4096.).round()as i32 ]}
  let mut a=Vec::new();for(i,b)in g.bones.iter().enumerate(){for p in b.cubes.iter().flat_map(|c|cube_faces(c,gx(b.pivot),b.mirror,g.description.texture_width,g.description.texture_height)){a.push(sig(&p,world[i]));}}let mut b=Vec::new();for group in &groups{let w=world[*group.chain.last().unwrap()];for p in &group.mesh.polygons{b.push(sig(p,w));}}a.sort_unstable();b.sort_unstable();assert_eq!(a,b);
  // Test each animated vertex in both clips at 12 time samples, including
  // rotations and nonuniform/zero scale, not just a frozen rest pose.
  let anchors:Vec<_>=groups.iter().map(|g|*g.chain.last().unwrap()).collect();
  for clip in &refs{for frame in 0..12{let t=clip.length*frame as f32/11.;
    let mut animated=vec![World::identity();g.bones.len()];for &i in &rig.order{let pose=local_pose_at(&rig,clip,t,crate::animation::Query::default(),i).unwrap();let parent=rig.parents[i].map_or(World::identity(),|j|animated[j]);let mut m=rot([pose.x_rot,pose.y_rot,pose.z_rot]);for(k,s)in [pose.x_scale,pose.y_scale,pose.z_scale].into_iter().enumerate(){m[k]=m[k].map(|x|x*s);}animated[i]=World{p:add(parent.p,matvec(parent.r,[pose.x,pose.y,pose.z])),r:mul(parent.r,m)};}
    let mut counts=vec![0;groups.len()];for &i in &rig.order{let mut p=Some(i);let mut target=None;while let Some(j)=p{if let Some(k)=anchors.iter().position(|x|*x==j){target=Some(k);break;}p=rig.parents[j];}
      let polys=g.bones[i].cubes.iter().flat_map(|c|cube_faces(c,gx(g.bones[i].pivot),g.bones[i].mirror,g.description.texture_width,g.description.texture_height));
      for poly in polys{let k=target.expect("missing static group");let got=&groups[k].mesh.polygons[counts[k]];counts[k]+=1;for(v,w)in poly.vertices.iter().zip(&got.vertices){let a=add(animated[i].p,matvec(animated[i].r,v.pos));let b=add(animated[anchors[k]].p,matvec(animated[anchors[k]].r,w.pos));assert!((0..3).all(|j|(a[j]-b[j]).abs()<0.0005),"vertex changed at t={t}, bone={i}: {a:?} vs {b:?}");assert_eq!((v.u,v.v),(w.u,w.v));}}
    }for(k,g)in groups.iter().enumerate(){assert_eq!(counts[k],g.mesh.polygons.len());}
  }}
 }
}
#[cfg(test)]mod tests{
 use super::*;use mod_api::wire::Writer;
 #[test]fn bounded_baked_geometry_in_all_original_models(){
  let root=crate::reference_path("geo");
  if !root.is_dir(){return;}
  let mut count=0;for f in std::fs::read_dir(root).unwrap(){let f=f.unwrap();if f.path().extension().and_then(|x|x.to_str())!=Some("json"){continue;}
   let rig=crate::geo::read(&std::fs::read(f.path()).unwrap()).unwrap();let b=bake(&rig);
   let mut w=Writer::new();w.put(&b.flat);assert!(w.error().is_none(),"{}: {:?}",f.path().display(),w.error());
   assert!(b.face_count>0&&b.face_count<=8192);assert_eq!(b.flat.part_count()as usize,rig.geometry.bones.len()+1);assert!(b.flat.children().all(|(_,n)|n.store_pose().is_finite()));
   println!("{}: {} faces, {} retained parts, {} bytes one-time upload",f.file_name().to_string_lossy(),b.face_count,b.flat.part_count(),w.bytes().len());count+=1;
  } assert_eq!(count,35);
 }
  #[test]fn deep_hierarchy_is_lossless(){
  let root=crate::reference_path("geo/necromancer_orb.geo.json");
  if !root.is_file(){return;}let r=crate::geo::read(&std::fs::read(root).unwrap()).unwrap();
  let chunks=split_hierarchy(&r,4).unwrap();let mut seen=vec![];let mut faces=0;
  fn count(p:&ModelPart)->usize{p.polygons.len()+p.children().map(|(_,p)|count(p)).sum::<usize>()}
  for c in &chunks{assert!(c.indices.len()<=r.geometry.bones.len());let mut w=Writer::new();w.put(&c.tree);assert!(w.error().is_none());faces+=count(&c.tree);seen.extend(c.indices.iter().map(|(i,_)|*i));}
  seen.sort();assert_eq!(seen,(0..r.geometry.bones.len()).collect::<Vec<_>>());assert_eq!(faces,bake(&r).face_count);
 }
 #[test]fn illusioner_uniform_visibility_preserves_source_vertices(){
  let g=crate::reference_path("geo/geo_illager.geo.json");let a=crate::reference_path("animations/illusioner.animation.json");if !g.is_file(){return;}
  let rig=crate::geo::read(&std::fs::read(g).unwrap()).unwrap();let clips=crate::animation::read(&std::fs::read(a).unwrap()).unwrap();let n=rig.geometry.bones.len();let mut checked=0;
  for(name,clip)in &clips{for frame in 0..=60{let t=clip.length*frame as f32/60.;let q=crate::animation::Query{ground_speed:0.3,life_time:t,..Default::default()};let mut flat=vec![PartPose::ZERO;n];let mut hidden=vec![false;n];let(root,scale)=uniform_root_visibility_poses(&rig,clip,t,q,None,&mut flat,&mut hidden).expect(name);let origin=[flat[root].x,flat[root].y,flat[root].z];let mut animated=vec![World::identity();n];
   for &i in &rig.order{let pose=local_pose_at(&rig,clip,t,q,i).unwrap();let parent=rig.parents[i].map_or(World::identity(),|j|animated[j]);let mut m=rot([pose.x_rot,pose.y_rot,pose.z_rot]);for(k,s)in [pose.x_scale,pose.y_scale,pose.z_scale].into_iter().enumerate(){m[k]=m[k].map(|x|x*s);}animated[i]=World{p:add(parent.p,matvec(parent.r,[pose.x,pose.y,pose.z])),r:mul(parent.r,m)};
    let p=flat[i];let f=[p.x,p.y,p.z];let rf=rot([p.x_rot,p.y_rot,p.z_rot]);for v in [[0.,0.,0.],[1.,-2.,3.],[-2.,4.,-1.]]{let exact=add(animated[i].p,matvec(animated[i].r,v));let approx=add(origin,sub(add(f,matvec(rf,v.map(|x|x*p.x_scale))),origin).map(|x|x*scale));assert!((0..3).all(|j|(exact[j]-approx[j]).abs()<0.002),"{name} frame {frame} bone {i}: {exact:?} vs {approx:?}");}if hidden[i]{assert!(p.x_scale<=1e-5);}checked+=1;
   }
  }}assert!(checked>10000);
 }
 #[test]fn rest_pivot_and_cube_rotate(){
  let r=crate::geo::read(br#"{"minecraft:geometry":[{"description":{"identifier":"geometry.synthetic","texture_width":16,"texture_height":16},"bones":[{"name":"root","pivot":[0,0,0],"rotation":[0,0,90]},{"name":"child","parent":"root","pivot":[0,2,0],"cubes":[{"origin":[0,2,0],"size":[1,1,1],"pivot":[0,2,0],"rotation":[0,0,90],"uv":[0,0]}]}]}]}"#).unwrap();
  let b=bake(&r);let c=b.flat.get_child("child").unwrap();assert!((c.x+2.).abs()<0.0001&&c.y.abs()<0.0001);assert_eq!(c.polygons.len(),6);
 }
}

/// GeckoLib's DefaultIllagerRenderer/SkeletonVanguardRenderer preRenderItem convention.
/// Apply the animated hand's full world pose first, then the original local grip transform.
/// Compose local item rotations into one rigid transform before calling the host.
/// This avoids serializing six separate rotation operations for every held item.
fn grip_world(p:PartPose,local:V)->World{
    World{p:[p.x/16.,p.y/16.,p.z/16.],r:rot([p.x_rot,p.y_rot,p.z_rot])}.child([0.;3],local).child([0.;3],[-std::f32::consts::FRAC_PI_2,0.,0.])
}
fn draw_world(d:&mut dyn BlockEntityDrawContext,w:World){
    d.translate(w.p);let r=euler(w.r);d.rotate_about([0.,0.,1.],r[2].to_degrees(),[0.;3]);d.rotate_about([0.,1.,0.],r[1].to_degrees(),[0.;3]);d.rotate_about([1.,0.,0.],r[0].to_degrees(),[0.;3]);
}
pub fn draw_biped_held_item(d:&mut dyn BlockEntityDrawContext,p:PartPose,local:[f32;3],stack:&ItemStack,id:u32,offhand:bool,shield:bool)->bool{
    let mut w=grip_world(p,local);if shield{w=w.child([0.,0.125,if offhand{0.25}else{-0.25}],[0.,if offhand{std::f32::consts::PI}else{0.},0.]);}
    d.push();draw_world(d,w);if p.x_scale!=1.{d.scale([p.x_scale;3]);}let ok=d.item(stack,ItemDisplayContext::ThirdPersonRightHand,None,id as i32);d.pop();ok
}
pub fn render_item_variant(h:&dyn ClientHost,item:&str,model:Option<&str>)->Option<ItemStack>{
    let k=h.item_key(&Identifier::parse(item).ok()?)?;let mut stack=ItemStack::new(k,1)?;
    if let Some(m)=model{let mut c=Compound::new();c.insert("minecraft:item_model".into(),Tag::String(m.into()));stack.set_components(c).ok()?;}
    Some(stack)
}
/// Exact original off-hand shield transform: Geo renderer grip, vanilla 1.19.2
/// third-person item display, ItemRenderer origin correction, then BEWLR reflection.
/// Draw the original kept shield geometry directly; the Horizon item model was
/// tuned for player display and is not a substitute for the Forge mob BEWLR.
fn source_shield_world(p:PartPose,local:V,blocking:bool)->World{
    use std::f32::consts::{PI,FRAC_PI_2,FRAC_PI_4};
    let w=grip_world(p,local).child([0.,0.125,0.25],[0.,PI,0.]);
    let w=if blocking{w.child([3.51/16.,11./16.,-2./16.],[FRAC_PI_4,0.,0.]).child([0.;3],[0.,3.*FRAC_PI_4,0.])}else{w.child([10./16.,6./16.,-4./16.],[0.,FRAC_PI_2,0.])};
    w.child([-0.5,-0.5,-0.5],[0.;3])
}
pub fn draw_biped_source_shield(d:&mut dyn BlockEntityDrawContext,p:PartPose,local:[f32;3],model:KeptModel,tex:&str,blocking:bool,backing:Option<KeptModel>)->bool{
    // Reflection S(1,-1,-1) is exactly an X half-turn. The shield tree's root
    // is part 0. Submit its pose once rather than mutating the host draw stack.
    let mut w=source_shield_world(p,local,blocking).child([0.;3],[std::f32::consts::PI,0.,0.]);w.p=w.p.map(|x|x*16.);
    let overrides=[PartOverride::new(0,w.pose(),true)];
    if let Some(b)=backing{let _=d.kept_model(b,&overrides,"dungeons_mobs:entity/solid_white",0x6dbe03);}
    d.kept_model(model,&overrides,tex,0xffffff)
}
/// ExtendedGeoEntityRenderer.handleItemAndBlockBoneRendering first calls
/// prepMatrixForBone, then translateAndRotateMatrixForBone. The hand bone's
/// *local* rotation is therefore applied twice. The flattened PartPose has
/// already applied it once; do NOT double the entire parent/world rotation.
pub fn item_bone_local_rotation(rig:&Rig,clip:&crate::animation::Clip,bone:usize,t:f32,q:crate::animation::Query)->[f32;3]{item_bone_sample_rotation(rig,bone,clip.bone(&rig.geometry.bones[bone].name,t,q).rotation)}
pub fn item_bone_sample_rotation(rig:&Rig,bone:usize,rotation:[f32;3])->[f32;3]{add(gr(rig.geometry.bones[bone].rotation),gr(rotation))}

#[cfg(test)] mod grip_tests {
    use super::*;
    #[test] fn composed_rotation_preserves_matrices_and_grip(){
        for i in 0..180 {let x=(i as f32*0.113).sin()*3.;let y=(i as f32*0.087).cos()*1.57;let z=(i as f32*0.197).sin()*2.;let p=PartPose::offset_and_rotation(4.,12.,-2.,x,y,z);let local=[y*0.7, -x*0.31, z*0.26];
            for block in [false,true] {let w=source_shield_world(p,local,block);let decoded=rot(euler(w.r));for col in 0..3{for row in 0..3{assert!((decoded[col][row]-w.r[col][row]).abs()<2e-5);}}assert!(w.p.iter().all(|v|v.is_finite()));let mut root=w.child([0.;3],[std::f32::consts::PI,0.,0.]);root.p=root.p.map(|v|v*16.);let pose=root.pose();for point in [[-0.375,-0.6875,-0.125],[0.375,0.6875,-0.0625],[0.0625,-0.1875,0.3125]]{let a=add(w.p,matvec(w.r,[point[0],-point[1],-point[2]]));let b=add([pose.x/16.,pose.y/16.,pose.z/16.],matvec(rot([pose.x_rot,pose.y_rot,pose.z_rot]),point));for j in 0..3{assert!((a[j]-b[j]).abs()<2e-5);}}}
        }
    }
}
// Nightly 66610a2 indexed retained models: preserve exactly the same tree,
// DFS indices, local poses, visibility, skip_draw, vertices and UV. If refused,
// the preexisting legacy registration path is tried, without changing geometry.
pub fn keep_indexed(h:&mut dyn ClientHost,id:&Identifier,tree:&ModelPart)->Result<KeptModel,KeptModelError>{
 let parts=KeptModelPart::from_tree(tree);
 match h.keep_model_parts(id,&parts){
  Ok(model)=>Ok(model),
  Err(error)=>{log::warn!("Dungeons Mobs indexed retained registration refused for {id}: {error:?}; using legacy tree");h.keep_model(id,tree)}
 }
}

#[cfg(test)]
mod indexed_retention_tests{
 use super::*;
 #[test]fn indexed_tree_keeps_deep_dfs_and_geometry(){
  let mut m=MeshDefinition::new();let root=m.root();let mut last=root;
  for i in 0..18{last=m.add_or_replace_child(last,&format!("joint{i}"),CubeListBuilder::create().add_box([1.,2.,3.],[2.,3.,4.]),PartPose::offset(i as f32,4.,-3.));}
  let mut tree=LayerDefinition::create(m,64,64).bake_root();
  let path=(0..18).map(|i|format!("joint{i}")).collect::<Vec<_>>().join("/");
  let node=tree.get_part_mut(&path).unwrap();node.visible=false;node.skip_draw=true;node.x_rot=0.7;
  let parts=KeptModelPart::from_tree(&tree);assert_eq!(parts.len(),tree.part_count() as usize);
  let idx=tree.part_index(&path).unwrap() as usize;assert_eq!(idx,18);assert_eq!(parts[idx].parent,Some(17));
  let node=tree.get_part(&path).unwrap();assert_eq!(parts[idx].pose,node.store_pose());assert_eq!(parts[idx].polygons,node.polygons);assert!(!parts[idx].visible);assert!(parts[idx].skip_draw);
  let mut w=mod_api::wire::Writer::new();w.put(&parts);assert!(w.error().is_none());
  let mut r=mod_api::wire::Reader::new(w.bytes());let roundtrip:Vec<KeptModelPart>=r.take().unwrap();assert_eq!(parts,roundtrip);
 }
}
