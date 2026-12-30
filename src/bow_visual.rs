//! Vanilla bow draw item-model stages, using the game's resources directly.
//! Source vanilla predicate selects pulling_0, pulling_1 (>=0.65),
//! pulling_2 (>=0.9) from the 20-tick draw progress.
use mod_api::*;
pub fn stacks(h:&dyn ClientHost)->Option<[ItemStack;4]>{
 let id=Identifier::parse("minecraft:bow").ok()?;let key=h.item_key(&id)?;
 let plain=ItemStack::new(key,1)?;
 let mut stack=[plain.clone(),plain.clone(),plain.clone(),plain];
 for (i,model) in ["dungeons_mobs:bow_pull_0","dungeons_mobs:bow_pull_1","dungeons_mobs:bow_pull_2"].into_iter().enumerate(){let mut tags=Compound::new();tags.insert("minecraft:item_model".into(),Tag::String(model.into()));stack[i+1].set_components(tags).ok()?;}
 Some(stack)
}
pub fn index(age:f32)->usize{if !age.is_finite(){return 1;}if age>=18.{3}else if age>=13.{2}else{1}}
pub fn aiming(mode:u8,age:f32)->f32{match mode{crate::mossy::BOW_DRAW=>(age/2.).clamp(0.,1.),crate::mossy::BOW_IDLE=>1.-(age/2.).clamp(0.,1.),_=>0.}}
#[cfg(test)]mod tests{use super::*;#[test]fn source_bow_stages(){assert_eq!([index(0.),index(12.9),index(13.),index(17.9),index(18.)],[1,1,2,2,3]);assert_eq!([aiming(crate::mossy::BOW_DRAW,0.),aiming(crate::mossy::BOW_DRAW,2.),aiming(crate::mossy::BOW_IDLE,0.),aiming(crate::mossy::BOW_IDLE,3.)],[0.,1.,1.,0.]);}}
