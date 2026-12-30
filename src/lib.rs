//! Initial independent port of Dungeons Mobs 4.0.8-beta. See NOTICE.
use mod_api::*;
use std::{collections::{HashMap,HashSet},sync::{Arc,Mutex}};
const JUNGLE:&str="dungeons_mobs:jungle_zombie";
const FROZEN:&str="dungeons_mobs:frozen_zombie";
mod motion;mod guard_transition;mod zombie_visual;mod bow_visual;mod render;mod settings;mod wearable;mod colored_trident;mod drowned_tridents;mod staffs;mod vanilla_variants;mod wildfire;mod ballistic;mod fungus;mod fungus_render;mod wildfire_render;
mod geo_render;
mod hazards;
mod casters;
mod hazard_render;mod visual_bridge;mod caster_visual;mod caster_control;mod mossy;mod skeleton_render;mod vanguard;mod vanguard_render;mod sunken;mod sunken_render;
pub mod geo;
pub mod geo_bake;
pub mod animation;
mod necromancer_mechanics; mod necromancer_aux; mod necromancer; mod necromancer_render; mod necro_particles; mod royal_guard_render; mod iceologer_mechanics; mod ice_cloud; mod iceologer; mod iceologer_render; mod geomancer_mechanics; mod geomancer_construct; mod geomancer; mod geomancer_render; mod windcaller_mechanics; mod tornado_render; mod windcaller_aux; mod windcaller; mod windcaller_render; mod mage_mechanics; mod mage_missile; mod mage_missile_render; mod mage; mod mage_render; mod mage_particles; mod illusioner_mechanics; mod illusioner_projectile; mod illusioner_render; mod drowned_necromancer_mechanics; mod drowned_aux; mod drowned_orb_render; mod drowned_necromancer_render; mod mountaineer; mod mountaineer_render; mod icy_creeper_mechanics; mod icy_creeper; mod icy_creeper_render; mod squall_mechanics; mod squall; mod squall_render; mod redstone_cube; mod redstone_cube_render; mod slime_mechanics; mod slimeball; mod conjured_slime; mod conjured_slime_render; mod area_damage; mod leapleaf_mechanics; mod leapleaf; mod leapleaf_render; mod quick_vine; mod quick_vine_render; mod poison_quill; mod poison_quill_render; mod traps; mod trap_render; mod whisperer; mod whisperer_render; mod enderling; mod enderling_render; mod ensnared; mod ender_shots; mod ender_shot_render;

#[derive(Default)]
struct DungeonsMobs {
    hazards:hazards::Hazards, necromancers:necromancer::Necromancers, necro_aux:necromancer_aux::Auxiliaries, iceologers:iceologer::Iceologers, ice_clouds:ice_cloud::Clouds, geomancer_constructs:geomancer_construct::Constructs,geomancers:geomancer::Geomancers,winds:windcaller_aux::Winds,windcallers:windcaller::Windcallers,mage_missiles:mage_missile::Missiles,mages:mage::Mages,drowned_aux:drowned_aux::DrownedAux,mountaineers:mountaineer::Mountaineers,icy_creepers:icy_creeper::IceCreepers,squalls:squall::Squalls,cubes:redstone_cube::Cubes,balls:slimeball::Slimeballs,slimes:conjured_slime::Slimes,areas:area_damage::Areas,leapleafs:leapleaf::Leapleafs,vines:quick_vine::Vines,quills:poison_quill::Quills,traps:traps::Traps,whisperers:whisperer::Whisperers,enderlings:enderling::Enderlings,wildfires:wildfire::Wildfires,ballistics:ballistic::Ballistics,fungi:fungus::Fungi,staffs:staffs::Staffs,drowned_tridents:drowned_tridents::DrownedTridents,variants:vanilla_variants::Variants,ensnared:ensnared::Ensnared,ender_shots:ender_shots::Shots,
    casters:casters::Casters,mossy:mossy::Mossy,vanguard:vanguard::Vanguard,sunken:sunken::Sunken,
    jungle:Mutex<HashSet<u32>>,raiders:Mutex<HashSet<u32>>,raider_kind_cache:Mutex<HashMap<String,bool>>,spawn_biome_cache:Mutex<HashMap<String,u16>>,
    frozen:Mutex<HashMap<u32,i64>>,
    hits:Mutex<Vec<(u32,bool,u32)>>,
    snowballs:Mutex<HashMap<u32,(EntityRef,i64)>>, zombie_visual:zombie_visual::Visuals,
}
fn effect_ticks(difficulty:&str, frost_ball:bool)->i32 {
    match (difficulty,frost_ball) {("normal",false)=>80,("hard",false)=>160,
        ("normal",true)=>60,("hard",true)=>120,_=>0}
}
fn effect(h:&mut dyn ServerHost,target:EntityRef,frozen:bool,snowball:bool) {
    let Some(level)=target.level(h)else{return;};
    let n=effect_ticks(level.difficulty(h).unwrap_or("easy"),snowball);
    if n<=0{return;}
    let name=if frozen{"minecraft:slowness"}else{"minecraft:poison"};
    if let(Some(living),Some(key))=(h.living(target),h.effect_key(name)){
        let _=living.add_effect(h,&ActiveEffect::new(key,n,if snowball{1}else{0},false,true,true));
    }
}
fn launch(h:&mut dyn ServerHost,shooter:EntityRef,target:EntityRef)->Option<EntityRef>{
    let (Some(l),Some(a),Some(q))=(h.living(shooter),shooter.eye_position(h),target.eye_position(h))else{return None;};
    let dx=q[0]-a[0];let dz=q[2]-a[2];let distance=dx.hypot(dz);
    if distance<0.001{return None;}
    // Original projectile aim: target eyes - 1.1, launch eyes - .1, and ballistic elevation.
    let dy=q[1]-1.1-(a[1]-0.1)+distance*0.2;
    let yaw=(-dx).atan2(dz).to_degrees()as f32;let pitch=(-dy).atan2(distance).to_degrees()as f32;
    let Ok(id)=Identifier::parse("minecraft:snowball")else{return None;};
    let Some(stack)=h.item_key(&id).and_then(|k|ItemStack::new(k,1))else{return None;};
    let old=shooter.rotation(h);
    if !shooter.set_rotation(h,yaw,pitch){return None;}
    let projectile=h.spawn_projectile_from_rotation(l,&id,&stack,0.,1.6,7.5);
    if let Some([y,p])=old{let _=shooter.set_rotation(h,y,p);}
    if projectile.is_some(){let _=shooter.play_sound(h,"minecraft:entity.snow_golem.shoot",1.,0.4);}
    projectile.map(|p|p.entity())
}
#[mod_api::horizon_mod]
impl Hooks for DungeonsMobs { fn tags_updated(&self,host:HostSide,_:&mut TagsUpdatedEvent){if matches!(host,HostSide::Server(_)){self.raider_kind_cache.lock().unwrap().clear();self.spawn_biome_cache.lock().unwrap().clear();}}
    fn register_configs(&self,_:HostSide,e:&mut RegisterConfigsEvent){settings::register(e);} fn config_loading(&self,_:HostSide,e:&mut ConfigLoadingEvent){settings::load(e.config);} fn config_reloading(&self,_:HostSide,e:&mut ConfigReloadingEvent){settings::load(e.config);}
    fn living_model_posed(&self,_:&dyn LoopContext,e:&mut LivingModelPosedEvent){match caster_visual::phase(e.entity.id,e.entity.partial).map(|x|x.0){Some(183)=>ballistic::spider_pose(e),Some(184)=>vanilla_variants::pose(e),Some(mode @ (185|186))=>drowned_tridents::pose(e,mode),_=>{}}}
    fn register_entity_layers(&self,_:&RegistrationContext,e:&mut RegisterEntityLayersEvent){wearable::register(e);} fn register_entity_render_state_modifiers(&self,_:&RegistrationContext,e:&mut RegisterEntityRenderStateModifiersEvent){e.modifiers.register("minecraft:player".into(),Arc::new(wearable::Modifier));}
    fn register_texture_atlases(&self,_:&RegistrationContext,e:&mut RegisterTextureAtlasesEvent){let id=Identifier::parse("dungeons_mobs:armor").unwrap();e.atlases.push(TextureAtlasRegistration{atlas:id.clone(),definition:id});} fn register(&self,r:&mut dyn Registrar,_:&RegistrationContext){hazards::register(r);necromancer_aux::register(r);ice_cloud::register(r);geomancer_construct::register(r);windcaller_aux::register(r);mage_missile::register(r);poison_quill::register(r);traps::register(r);enderling::register(r);wildfire::register(r);ballistic::register(r);colored_trident::register(r);ender_shots::register(r);drowned_aux::register(r);mage_particles::register(r);necro_particles::register(r);icy_creeper::register(r);squall::register(r);redstone_cube::register(r);slimeball::register(r);area_damage::register(r);visual_bridge::register(r);caster_visual::register(r);}
    fn client_tick_post(&self,h:&mut dyn ClientHost,_:&mut ClientTickPostEvent){visual_bridge::tick(h);caster_visual::tick(h);if h.local_player().is_none(){return;}static NEXT:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);let n=NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed);if n<30{log::info!("DM warmup phase {n} begin");}if n%2==0{hazard_render::prepare(h);}else{enderling_render::prepare(h);}wearable::prepare(h);
      let prepare:[fn(&mut dyn ClientHost);27]=[render::prepare,geo_render::prepare,skeleton_render::prepare,vanguard_render::prepare,sunken_render::prepare,necromancer_render::prepare,royal_guard_render::prepare,iceologer_render::prepare,geomancer_render::prepare,tornado_render::prepare,windcaller_render::prepare,mage_missile_render::prepare,poison_quill_render::prepare,trap_render::prepare,whisperer_render::prepare,wildfire_render::prepare,fungus_render::prepare,colored_trident::prepare,ender_shot_render::prepare,mage_render::prepare,illusioner_render::prepare,mountaineer_render::prepare,icy_creeper_render::prepare,squall_render::prepare,redstone_cube_render::prepare,conjured_slime_render::prepare,leapleaf_render::prepare];
      if n%30<27{prepare[n%30](h);}else{match n%30{27=>quick_vine_render::prepare(h),28=>drowned_orb_render::prepare(h),_=>drowned_necromancer_render::prepare(h)}}if n<30{log::info!("DM warmup phase {n} complete");}
    }
    fn player_start_tracking(&self,h:&mut dyn ServerHost,e:&mut PlayerStartTrackingEvent<'_>){self.zombie_visual.track(h,e);self.hazards.tracking(h,e);self.casters.tracking(h,e);self.mossy.tracking(h,e);self.vanguard.track(h,e);self.sunken.track(h,e);self.necromancers.track(h,e);self.necro_aux.tracking(h,e);self.iceologers.track(h,e);self.ice_clouds.tracking(h,e);self.geomancer_constructs.tracking(h,e);self.geomancers.track(h,e);self.winds.tracking(h,e);self.windcallers.track(h,e);self.mage_missiles.tracking(h,e);self.quills.tracking(h,e);self.traps.tracking(h,e);self.whisperers.track(h,e);self.enderlings.track(h,e);self.wildfires.track(h,e);self.ballistics.tracking(h,e);colored_trident::tracking(h,e);self.drowned_tridents.tracking(h,e);self.variants.tracking(h,e);self.fungi.track(h,e);self.ender_shots.tracking(h,e);self.drowned_aux.tracking(h,e);self.mages.track(h,e);self.mountaineers.track(h,e);self.icy_creepers.tracking(h,e);self.squalls.track(h,e);self.cubes.track(h,e);self.leapleafs.track(h,e);self.vines.track(h,e);} fn render_non_living_pre(&self,_:&dyn ClientHost,e:&mut RenderNonLivingPreEvent<'_>)->Flow{if colored_trident::draw(e)==Flow::Cancel{Flow::Cancel}else{visual_bridge::draw(e)}} fn register_entity_renderers(&self,_:&RegistrationContext,e:&mut RegisterEntityRenderersEvent<'_>){
        for flavor in quick_vine::FLAVORS{e.renderers.register(flavor.kind().into(),Arc::new(quick_vine_render::Renderer{fallback:0,flavor}));for n in 1..=26{e.renderers.register(flavor.extended(n),Arc::new(quick_vine_render::Renderer{fallback:n,flavor}));}}e.renderers.register(fungus::KIND.into(),Arc::new(fungus_render::Renderer{zombie:false}));e.renderers.register(fungus::ZOMBIE.into(),Arc::new(fungus_render::Renderer{zombie:true}));e.renderers.register(wildfire::KIND.into(),Arc::new(wildfire_render::Renderer));e.renderers.register(enderling::BLAST.into(),Arc::new(enderling_render::Renderer{boss:false,ranged:1}));e.renderers.register(enderling::SNARE.into(),Arc::new(enderling_render::Renderer{boss:false,ranged:2}));e.renderers.register(enderling::WATCH.into(),Arc::new(enderling_render::Renderer{boss:false,ranged:0}));e.renderers.register(enderling::BOSS.into(),Arc::new(enderling_render::Renderer{boss:true,ranged:0}));e.renderers.register(whisperer::KIND.into(),Arc::new(whisperer_render::Renderer{wave:false}));e.renderers.register(whisperer::WAVE.into(),Arc::new(whisperer_render::Renderer{wave:true}));e.renderers.register(leapleaf::KIND.into(),Arc::new(leapleaf_render::Renderer));for(k,size)in conjured_slime::VARIANTS{e.renderers.register(k.into(),Arc::new(conjured_slime_render::Renderer{size}));}e.renderers.register(redstone_cube::KIND.into(),Arc::new(redstone_cube_render::Renderer));e.renderers.register(squall::KIND.into(),Arc::new(squall_render::Renderer));e.renderers.register(icy_creeper::KIND.into(),Arc::new(icy_creeper_render::Renderer));e.renderers.register(mountaineer::KIND.into(),Arc::new(mountaineer_render::Renderer));e.renderers.register(mage::ILLUSIONER.into(),Arc::new(illusioner_render::Renderer{clone:false}));e.renderers.register(mage::ILLUSIONER_CLONE.into(),Arc::new(illusioner_render::Renderer{clone:true}));e.renderers.register(mage::KIND.into(),Arc::new(mage_render::Renderer));e.renderers.register(mage::CLONE.into(),Arc::new(mage_render::Renderer));e.renderers.register(windcaller::KIND.into(),Arc::new(windcaller_render::Renderer));e.renderers.register(geomancer::KIND.into(),Arc::new(geomancer_render::Renderer));e.renderers.register(iceologer::KIND.into(),Arc::new(iceologer_render::Renderer));e.renderers.register(ice_cloud::KIND.into(),Arc::new(hazard_render::Renderer(hazard_render::Kind::IceCloud)));e.renderers.register(vanguard::ROYAL.into(),Arc::new(royal_guard_render::Renderer));e.renderers.register(necromancer::DROWNED.into(),Arc::new(drowned_necromancer_render::Renderer));e.renderers.register(necromancer::KIND.into(),Arc::new(necromancer_render::Renderer));e.renderers.register(necromancer_aux::ORB.into(),Arc::new(hazard_render::Renderer(hazard_render::Kind::Orb)));e.renderers.register(necromancer_aux::SPOT.into(),Arc::new(hazard_render::Renderer(hazard_render::Kind::SummonSpot)));e.renderers.register(sunken::KIND.into(),Arc::new(sunken_render::Renderer));e.renderers.register(vanguard::KIND.into(),Arc::new(vanguard_render::Renderer));e.renderers.register(mossy::KIND.into(),Arc::new(skeleton_render::Renderer));e.renderers.register(JUNGLE.into(),Arc::new(render::ZombieRenderer{sprite:"dungeons_mobs:entity/zombie/jungle_zombie"}));
        e.renderers.register(FROZEN.into(),Arc::new(render::ZombieRenderer{sprite:"dungeons_mobs:entity/zombie/frozen_zombie"}));
        e.renderers.register("dungeons_mobs:redstone_golem".into(),Arc::new(geo_render::GeoRenderer(geo_render::Kind::Redstone)));
        e.renderers.register("dungeons_mobs:wraith".into(),Arc::new(geo_render::GeoRenderer(geo_render::Kind::Wraith)));
        e.renderers.register(hazards::MINE.into(),Arc::new(hazard_render::Renderer(hazard_render::Kind::Mine)));
        e.renderers.register(hazards::FIRE.into(),Arc::new(hazard_render::Renderer(hazard_render::Kind::Fire)));
    }
    fn entity_join_level(&self,h:&mut dyn ServerHost,e:&mut EntityJoinLevelEvent<'_>)->Flow{self.zombie_visual.join(e.entity,e.kind);
        if e.kind=="minecraft:husk"&&settings::enabled(settings::HUSK){if let Some(l)=h.entity(e.entity).and_then(|e|h.living(e)){let _=l.set_attribute_base(h,"minecraft:armor",10.);let _=l.set_attribute_base(h,"minecraft:movement_speed",0.17);let _=l.set_attribute_base(h,"minecraft:knockback_resistance",0.6);}}let raider=matches!(e.kind,"minecraft:vindicator"|"minecraft:pillager"|"minecraft:evoker"|"minecraft:illusioner"|"minecraft:ravager"|"minecraft:witch"|mage::KIND|mage::CLONE|mage::ILLUSIONER|mage::ILLUSIONER_CLONE|mountaineer::KIND|vanguard::ROYAL|iceologer::KIND|windcaller::KIND|geomancer::KIND|squall::KIND)||{let cached={self.raider_kind_cache.lock().unwrap().get(e.kind).copied()};cached.unwrap_or_else(||{let v=h.entity_type_in_tag(e.kind,"minecraft:raiders");self.raider_kind_cache.lock().unwrap().insert(e.kind.to_owned(),v);v})};if raider{self.raiders.lock().unwrap().insert(e.entity);}
        self.necromancers.join(h,e);self.necro_aux.join(e.entity,e.kind);self.iceologers.join(e.entity,e.kind,e.loaded_from_disk);self.ice_clouds.join(e.entity,e.kind);self.geomancer_constructs.join(e.entity,e.kind);self.geomancers.join(e.entity,e.kind,e.loaded_from_disk);self.winds.join(e.entity,e.kind);self.mage_missiles.join(e.entity,e.kind);self.quills.join(e.entity,e.kind);self.traps.join(e.entity,e.kind);self.whisperers.join(e.entity,e.kind,e.loaded_from_disk);self.enderlings.join(e.entity,e.kind,e.loaded_from_disk);self.wildfires.join(h,e);self.ballistics.join(e.entity,e.kind);colored_trident::join(h,e);self.drowned_tridents.join(h,e);self.staffs.join(h,e);self.variants.join(h,e);self.fungi.join(e.entity,e.kind,e.loaded_from_disk);self.ender_shots.join(e.entity,e.kind);self.drowned_aux.join(e.entity,e.kind);self.mages.join(e.entity,e.kind,e.loaded_from_disk);self.mountaineers.join(e.entity,e.kind,e.loaded_from_disk);self.icy_creepers.join(e.entity,e.kind,e.loaded_from_disk);self.squalls.join(e.entity,e.kind,e.loaded_from_disk);self.cubes.join(e.entity,e.kind);self.slimes.join(e.entity,e.kind,e.loaded_from_disk);self.balls.join(e.entity,e.kind);self.areas.join(e.entity,e.kind);self.leapleafs.join(e.entity,e.kind,e.loaded_from_disk);self.vines.join(e.entity,e.kind,e.loaded_from_disk);self.mages.register_arrow(h,e.entity,e.kind);self.windcallers.join(e.entity,e.kind,e.loaded_from_disk);self.sunken.join(e.entity,e.kind,e.loaded_from_disk);self.vanguard.join(e.entity,e.kind,e.loaded_from_disk);self.mossy.join(h,e);self.hazards.join(e.entity,e.kind,e.loaded_from_disk);self.casters.join(e.entity,e.kind,e.loaded_from_disk);
        if e.kind==JUNGLE{self.jungle.lock().unwrap().insert(e.entity);}
        if e.kind==FROZEN{self.frozen.lock().unwrap().insert(e.entity,0);if !e.loaded_from_disk {if let Some(z)=h.entity(e.entity){if !z.tags(h).unwrap_or_default().iter().any(|t|t=="dm_frozen_equipment"){if let(Some(l),Ok(id))=(h.living(z),Identifier::parse("minecraft:snowball")){if l.equipment(h,EquipmentSlot::OffHand).is_none(){if let Some(stack)=h.item_key(&id).and_then(|k|ItemStack::new(k,1)){let _=l.set_equipment(h,EquipmentSlot::OffHand,Some(stack));}}z.add_tag(h,"dm_frozen_equipment");}}}}}
        Flow::Continue
    }
    fn entity_leave_level(&self,_:&mut dyn ServerHost,e:&mut EntityLeaveLevelEvent<'_>){self.zombie_visual.leave(e.entity);self.raiders.lock().unwrap().remove(&e.entity);
        self.necromancers.leave(e);self.necro_aux.leave(e.entity,e.kind,e.reason);self.iceologers.leave(e.entity,e.kind);self.ice_clouds.leave(e.entity,e.kind,e.reason);self.geomancer_constructs.leave(e.entity,e.kind,e.reason);self.geomancers.leave(e.entity,e.kind);self.winds.leave(e.entity,e.kind,e.reason);self.mage_missiles.leave(e.entity,e.kind,e.reason);self.quills.leave(e.entity,e.kind,e.reason);self.traps.leave(e.entity,e.kind,e.reason);self.whisperers.leave(e.entity,e.kind);self.enderlings.leave(e.entity,e.kind);self.wildfires.leave(e.entity,e.kind,e.reason);self.ballistics.leave(e.entity,e.kind,e.reason);colored_trident::leave(e.entity,e.kind);self.drowned_tridents.leave(e.entity,e.kind);self.staffs.leave(e.entity,e.kind,e.reason);self.variants.leave(e.entity,e.kind);self.fungi.leave(e.entity,e.kind);self.ender_shots.leave(e.entity,e.kind,e.reason);self.drowned_aux.leave(e.entity,e.kind,e.reason);self.mages.leave(e.entity,e.kind);self.mountaineers.leave(e.entity,e.kind);self.icy_creepers.leave(e.entity,e.kind);self.squalls.leave(e.entity,e.kind);self.cubes.leave(e.entity,e.kind);self.slimes.leave(e.entity,e.kind);self.balls.leave(e.entity,e.kind,e.reason);self.areas.leave(e.entity,e.kind);self.leapleafs.leave(e.entity,e.kind);self.vines.leave(e.entity,e.kind);self.mages.remove_arrow(e.entity,e.kind);self.windcallers.leave(e.entity,e.kind);self.sunken.leave(e.entity,e.kind);self.vanguard.leave(e.entity,e.kind);self.mossy.leave(e.entity,e.kind);self.hazards.leave(e.entity,e.kind,e.reason);self.casters.leave(e.entity,e.kind);
        if e.kind==JUNGLE{self.jungle.lock().unwrap().remove(&e.entity);}
        if e.kind==FROZEN{self.frozen.lock().unwrap().remove(&e.entity);} if e.kind=="minecraft:snowball"{self.snowballs.lock().unwrap().remove(&e.entity);}
    }
    fn server_stopping(&self,h:&mut dyn ServerHost,_:&mut ServerStoppingEvent){self.enderlings.remove_bars(h);}
    fn server_stopped(&self,_:&mut dyn ServerHost,_:&mut ServerStoppedEvent){self.zombie_visual.clear();
        self.necromancers.clear();self.necro_aux.clear();self.iceologers.clear();self.ice_clouds.clear();self.geomancer_constructs.clear();self.geomancers.clear();self.winds.clear();self.mage_missiles.clear();self.quills.clear();self.traps.clear();self.whisperers.clear();self.enderlings.clear();self.wildfires.clear();self.ballistics.clear();colored_trident::clear();self.drowned_tridents.clear();self.staffs.clear();self.variants.clear();self.fungi.clear();self.ender_shots.clear();self.ensnared.clear();self.drowned_aux.clear();self.mages.clear();self.mountaineers.clear();self.icy_creepers.clear();self.squalls.clear();self.cubes.clear();self.slimes.clear();self.balls.clear();self.areas.clear();self.leapleafs.clear();self.vines.clear();self.windcallers.clear();self.sunken.clear();self.vanguard.clear();self.mossy.clear();self.hazards.clear();self.casters.clear();self.jungle.lock().unwrap().clear();self.raiders.lock().unwrap().clear();self.raider_kind_cache.lock().unwrap().clear();self.spawn_biome_cache.lock().unwrap().clear();self.frozen.lock().unwrap().clear();self.hits.lock().unwrap().clear();self.snowballs.lock().unwrap().clear();
    }
    fn living_incoming_damage(&self,h:&mut dyn LevelRandomHost,e:&mut LivingIncomingDamageEvent<'_>)->Flow{if e.source.causing>0&&self.staffs.friendly(e.source.causing as u32,e.entity as u32){return Flow::Cancel;}if e.source.damage_type=="minecraft:mob_attack"&&e.source.causing>0&&(self.ballistics.blocked(e.source.causing as u32)||self.variants.blocked(e.source.causing as u32)||self.drowned_tridents.blocked(e.source.causing as u32)){return Flow::Cancel;}if fungus::Fungi::immune(e.kind,e.source.damage_type){return Flow::Cancel;}if self.wildfires.blocked(e){return Flow::Cancel;}if self.enderlings.dying(e.entity as u32)&&e.source.damage_type!="minecraft:out_of_world"{return Flow::Cancel;}if matches!(e.kind,mage::KIND|mage::CLONE|mage::ILLUSIONER|mage::ILLUSIONER_CLONE)&&e.source.damage_type!="minecraft:out_of_world"&&e.source.causing>0&&self.raiders.lock().unwrap().contains(&(e.source.causing as u32)){return Flow::Cancel;}if mage::is_clone(e.kind)&&e.container.original()>0.{self.mages.hurt(e.entity as u32,e.source.causing.max(0) as u32);self.leapleafs.hurt(e.entity as u32,e.source.causing.max(0) as u32);return Flow::Cancel;}if e.source.damage_type=="minecraft:fall"&&(self.windcallers.cancel_native(e.entity as u32)||e.kind==leapleaf::KIND||whisperer::is_kind(e.kind)){return Flow::Cancel;}if e.kind==redstone_cube::KIND&&redstone_cube::fire(e.source.damage_type){return Flow::Cancel;}if self.vines.blocked(e)||quick_vine::is_kind(e.kind)&&(self.leapleafs.managed(e.source.causing.max(0)as u32)||self.vines.managed(e.source.causing.max(0)as u32)){return Flow::Cancel;}if self.squalls.blocked(e){return Flow::Cancel;}if self.vanguard.block_damage(h,e){return Flow::Cancel;}if e.source.damage_type=="minecraft:mob_attack"&&e.source.causing>0&&(self.casters.cancel_native_attack(e.source.causing as u32)||self.mossy.cancel_native_attack(e.source.causing as u32)||self.vanguard.cancel_native(e.source.causing as u32)||self.sunken.cancel_native(e.source.causing as u32)||self.necromancers.cancel_native(e.source.causing as u32)||self.iceologers.cancel_native(e.source.causing as u32)||self.geomancers.cancel_native(e.source.causing as u32)||self.windcallers.cancel_native(e.source.causing as u32)||self.mages.cancel_native(e.source.causing as u32)||self.mountaineers.cancel_native(e.source.causing as u32)||self.icy_creepers.cancel_native(e.source.causing as u32)||self.squalls.cancel_native(e.source.causing as u32)||self.cubes.cancel_native(e.source.causing as u32)||self.slimes.managed(e.source.causing as u32)||(self.leapleafs.managed(e.source.causing as u32)||self.vines.managed(e.source.causing as u32))&&!self.areas.allowed(e.source.causing as u32)){Flow::Cancel}else{Flow::Continue}}
    fn living_conversion_pre(&self,_:&mut dyn ServerHost,e:&mut LivingConversionPreEvent<'_>)->Flow{if fungus::is_kind(e.kind)||e.kind==wildfire::KIND||enderling::is_kind(e.kind)||whisperer::is_kind(e.kind)||quick_vine::is_kind(e.kind)||conjured_slime::is_kind(e.kind)||matches!(e.kind,casters::GOLEM|casters::WRAITH|mossy::KIND|vanguard::KIND|vanguard::ROYAL|sunken::KIND|necromancer::KIND|necromancer::DROWNED|iceologer::KIND|geomancer::KIND|windcaller::KIND|mage::KIND|mage::CLONE|mage::ILLUSIONER|mage::ILLUSIONER_CLONE|mountaineer::KIND|icy_creeper::KIND|squall::KIND|redstone_cube::KIND|conjured_slime::KIND|leapleaf::KIND){Flow::Cancel}else{Flow::Continue}}
    fn get_equipment_drop_chance(&self,h:&mut dyn ServerHost,e:&mut GetEquipmentDropChanceEvent<'_>){if mage::is_clone(e.kind)||(e.kind.starts_with("dungeons_mobs:")||e.stack.item().id(h).starts_with("dungeons_mobs:"))&&((matches!(e.slot,EquipmentSlot::Head|EquipmentSlot::Chest|EquipmentSlot::Legs|EquipmentSlot::Feet)&&!settings::enabled(settings::ARMOR_DROP))||(matches!(e.slot,EquipmentSlot::MainHand|EquipmentSlot::OffHand)&&!settings::enabled(settings::HELD_DROP))){e.chance=0.;}}
    fn living_drops(&self,_:&mut dyn ServerHost,e:&mut LivingDropsEvent<'_>)->Flow{if mage::is_clone(e.kind)||conjured_slime::is_kind(e.kind)&&self.slimes.size(e.entity).is_some_and(|n|n>1){Flow::Cancel}else{Flow::Continue}}
    fn living_experience_drop(&self,_:&mut dyn ServerHost,e:&mut LivingExperienceDropEvent<'_>)->Flow{if mage::is_clone(e.kind){Flow::Cancel}else{if matches!(e.kind,squall::KIND|leapleaf::KIND){e.amount=20;}if e.kind==wildfire::KIND{e.amount=25;}if let Some(n)=self.slimes.size(e.entity){e.amount=i32::from(n);}Flow::Continue}}
    fn living_death_post(&self,h:&mut dyn ServerHost,e:&mut LivingDeathPostEvent<'_>){self.slimes.death(h,e.entity);}
    fn should_apply_effect_tick_this_tick(&self,h:&dyn Host,e:&mut ShouldApplyEffectTickThisTickEvent){self.ensnared.should_tick(h,e);ballistic::warped_should(h,e);}
    fn apply_effect_tick(&self,h:&dyn Host,e:&mut ApplyEffectTickEvent<'_>){self.ensnared.queue(h,e);ballistic::warped_tick(h,e);}
    fn living_death(&self,h:&mut dyn ServerHost,e:&mut LivingDeathEvent<'_>)->Flow{self.enderlings.death(h,e)}
    fn living_damage_post(&self,_:&mut dyn LevelRandomHost,e:&mut LivingDamagePostEvent<'_>){
        self.mossy.damage(e);self.variants.damage(e);if e.container.health_damage()>0.&&e.source.causing>0{self.staffs.hit(e.source.causing as u32,e.entity as u32);}if e.container.health_damage()>0.{self.mages.hurt(e.entity as u32,e.source.causing.max(0) as u32);self.leapleafs.hurt(e.entity as u32,e.source.causing.max(0) as u32);self.vines.hurt(e.entity as u32,e.source.causing.max(0) as u32);self.whisperers.hurt(e.entity as u32,e.source.causing.max(0) as u32);self.enderlings.hurt(e.entity as u32,e.source.causing.max(0) as u32);self.wildfires.hurt(e.entity as u32,e.source.causing.max(0) as u32);self.fungi.hurt(e.entity as u32,e.source.causing.max(0) as u32);}if e.source.causing>0&&e.container.health_damage()>0.{self.casters.on_hurt(e.entity as u32,e.source.causing as u32);self.vanguard.hurt(e.entity as u32,e.source.causing as u32);self.sunken.hit(e.entity as u32,e.source.causing as u32);self.necromancers.hurt(e.entity as u32,e.source.causing as u32);self.iceologers.hurt(e.entity as u32,e.source.causing as u32);self.geomancers.hurt(e.entity as u32,e.source.causing as u32);self.windcallers.hurt(e.entity as u32,e.source.causing as u32);self.mountaineers.hurt(e.entity as u32,e.source.causing as u32);self.icy_creepers.hurt(e.entity as u32,e.source.causing as u32);self.squalls.hurt(e.entity as u32,e.source.causing as u32);}
        if e.source.damage_type!="minecraft:mob_attack"||e.source.causing<=0||e.container.health_damage()<=0.{return;}
        let id=e.source.causing as u32;
        let frozen=self.frozen.lock().unwrap().contains_key(&id);
        if frozen||self.jungle.lock().unwrap().contains(&id){self.hits.lock().unwrap().push((e.entity as u32,frozen,id));}
    }
    fn server_tick(&self,h:&mut dyn ServerHost,e:&mut ServerTickEvent<'_>){
        if !matches!(e.phase,ServerTickPhase::ServerTickEnd{world_running:true}){return;}
        self.hazards.tick(h);self.casters.tick(h,&self.hazards);self.mossy.tick(h);self.vanguard.tick(h);self.sunken.tick(h);self.necro_aux.tick(h);self.necromancers.tick(h,&self.necro_aux,&self.drowned_aux);self.ice_clouds.tick(h);self.geomancer_constructs.tick(h);self.winds.tick(h);self.mage_missiles.tick(h);self.quills.tick(h);self.traps.tick(h);self.ballistics.tick(h,&self.traps);colored_trident::tick(h);self.drowned_tridents.tick(h);self.staffs.tick(h);self.variants.tick(h);self.ballistics.spider_tick(h,&self.traps);self.fungi.tick(h,&self.ballistics);self.whisperers.tick(h,&self.vines,&self.traps);self.enderlings.tick(h,&self.ender_shots);self.wildfires.tick(h,&self.necro_aux);self.ender_shots.tick(h);self.ensnared.tick(h);self.drowned_aux.tick(h);self.mages.tick(h,&self.necro_aux,&self.mage_missiles);self.mountaineers.tick(h);self.icy_creepers.tick(h);self.squalls.tick(h);self.cubes.tick(h);self.balls.tick(h);self.slimes.tick(h,&self.balls);self.areas.tick(h);self.leapleafs.tick(h,&self.areas);self.vines.tick(h,&self.areas,&self.quills);self.windcallers.tick(h,&self.winds);self.geomancers.tick(h,&self.geomancer_constructs);self.iceologers.tick(h,&self.ice_clouds);
        self.snowballs.lock().unwrap().retain(|_,(owner,deadline)| owner.level(h).and_then(|l|l.game_time(h)).is_some_and(|now|now < *deadline));
        self.zombie_visual.tick(h);for(id,frozen,attacker)in std::mem::take(&mut*self.hits.lock().unwrap()){if let Some(z)=h.entity(attacker){self.zombie_visual.swing(h,z);}if let Some(target)=h.entity(id){effect(h,target,frozen,false);}}
        let ids:Vec<(u32,i64)>=self.frozen.lock().unwrap().iter().map(|(&id,&next)|(id,next)).collect();
        for(id,next)in ids{
            let Some(z)=h.entity(id)else{self.frozen.lock().unwrap().remove(&id);continue;};
            let(Some(m),Some(l),Some(level))=(h.mob(z),h.living(z),z.level(h))else{continue;};
            let now=level.game_time(h).unwrap_or(0); if now<next||m.ai_paused(h)==Some(true){continue;}
            // Only evaluate ranged decisions at a bounded cadence, using the native target/LOS.
            self.frozen.lock().unwrap().insert(id,now+5);
            let Some(target)=m.target(h)else{continue;};let t=target.entity();
            if t.is_alive(h)!=Some(true)||t.level(h)!=Some(level)||l.has_line_of_sight(h,t)!=Some(true){continue;}
            if let(Some(a),Some(b))=(z.position(h),t.position(h)){
                let d=(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2]);
                                let main=l.equipment(h,EquipmentSlot::MainHand);
                let off=l.equipment(h,EquipmentSlot::OffHand);
                let throwable=|s:&Option<ItemStack>|s.as_ref().is_some_and(|x|matches!(x.item().id(h).as_str(),"minecraft:snowball"|"minecraft:egg"));
                let (main_ranged,off_ranged)=(throwable(&main),throwable(&off));
                if (d<6.&&main_ranged&&!off_ranged)||(d>6.&&!main_ranged&&off_ranged){
                    if l.set_equipment(h,EquipmentSlot::MainHand,off.clone()).is_ok(){
                        if l.set_equipment(h,EquipmentSlot::OffHand,main.clone()).is_err(){let _=l.set_equipment(h,EquipmentSlot::MainHand,main);}
                    }
                }
                if d<=6.||d>15.{continue;}
                if h.effect_key("minecraft:slowness").is_some_and(|k|target.effect(h,k).is_some()){continue;}
                if !l.equipment(h,EquipmentSlot::MainHand).is_some_and(|x|matches!(x.item().id(h).as_str(),"minecraft:snowball"|"minecraft:egg")){continue;}
                if let Some(ball)=launch(h,z,t){self.zombie_visual.swing(h,z);self.snowballs.lock().unwrap().insert(ball.id(),(z,now+1200));self.frozen.lock().unwrap().insert(id,now+20);}
            }
        }
    }
    fn hears_projectile_impacts(&self,_:&dyn Host,e:&mut HearsProjectileImpactsEvent){if self.mages.hears_impact()||!self.snowballs.lock().unwrap().is_empty(){e.hears=true;}}
    fn projectile_impact(&self,h:&mut dyn ServerHost,e:&mut ProjectileImpactEvent<'_>)->Flow{if e.entity_kind==drowned_aux::STORM{return Flow::Cancel;}if mage::is_clone(e.entity_kind)&&e.owner>0{if let Some(t)=e.entity.and_then(|id|h.entity(id)){if let Some(owner)=h.entity(e.owner){if h.entity_is_allied_to(t,owner)==Some(true)||self.raiders.lock().unwrap().contains(&e.owner){return Flow::Cancel;}}}}
        if e.kind=="minecraft:arrow"{return self.mages.projectile_impact(h,e);}if e.kind!="minecraft:snowball"{return Flow::Continue;}
        // During impact the native projectile may be taken out of its world list.
        // Keep the authoritative shooter handle at launch rather than querying it then.
        let tracked=self.snowballs.lock().unwrap().remove(&e.projectile).map(|(owner,_)|owner);let Some(owner)=tracked.or_else(||h.entity(e.owner))else{return Flow::Continue;};if owner.kind(h).map(|k|k.id(h)).as_deref()!=Some(FROZEN){return Flow::Continue;}
        let ball=h.entity(e.projectile);
        let target=e.entity.and_then(|id|h.entity(id));
        let _=ball.or(target).unwrap_or(owner).play_sound(h,"dungeons_mobs:entity.frozen_zombie.snowball_land",1.,1.);
        if let Some(target)=target{
            if target.kind(h).map(|k|k.id(h)).as_deref()==Some("minecraft:player"){
                let _=target.hurt(h,"minecraft:thrown",2.,ball,Some(owner));
                effect(h,target,true,true);
            }
        }
        Flow::Continue
    }
    fn entity_interact(&self,h:HostSide,e:&mut EntityInteractEvent)->Option<InteractionResult>{self.icy_creepers.interact(h,e)}
    fn entity_struck_by_lightning(&self,h:&mut dyn ServerHost,e:&mut EntityStruckByLightningEvent)->Flow{self.icy_creepers.lightning(h,e.entity);Flow::Continue}
    fn explosion_detonate(&self,h:&mut dyn ServerHost,e:&mut ExplosionDetonateEvent){self.geomancer_constructs.protect(h,e);self.icy_creepers.detonate(h,e)}
    fn attack_entity(&self,h:&mut dyn ServerHost,_:&mut AttackEntityEvent)->Flow{if h.acting_player().is_some_and(|p|ensnared::active(h,p.entity())){Flow::Cancel}else{Flow::Continue}}
    fn break_block(&self,h:&mut dyn ServerHost,_:&mut BreakBlockEvent)->Flow{if h.acting_player().is_some_and(|p|ensnared::active(h,p.entity())){Flow::Cancel}else{Flow::Continue}}
    fn left_click_block(&self,h:&mut dyn ServerHost,_:&mut LeftClickBlockEvent)->Flow{if h.acting_player().is_some_and(|p|ensnared::active(h,p.entity())){Flow::Cancel}else{Flow::Continue}}
    fn entity_place(&self,h:&mut dyn ServerHost,e:&mut EntityPlaceEvent)->Flow{if e.placer.is_some_and(|p|ensnared::active(h,p)){Flow::Cancel}else{Flow::Continue}}
    fn fill_bucket(&self,h:&mut dyn ServerHost,_:&mut FillBucketEvent)->Flow{if h.acting_player().is_some_and(|p|ensnared::active(h,p.entity())){Flow::Cancel}else{Flow::Continue}}
    fn block_tool_modification(&self,h:&dyn Host,e:&mut BlockToolModificationEvent)->Flow{if e.tool.player.and_then(|id|h.entity(id)).is_some_and(|p|ensnared::active(h,p)){Flow::Cancel}else{Flow::Continue}}
    fn living_knockback(&self,_:&mut dyn LevelRandomHost,e:&mut LivingKnockbackEvent)->Flow{if self.ensnared.blocked(e.entity as u32){Flow::Cancel}else{Flow::Continue}}
    fn movement_input(&self,h:&dyn ClientHost,e:&mut MovementInputEvent){if h.local_player().is_some_and(|p|ensnared::active(h,p.entity())){e.forward=0.;e.strafe=0.;e.jump=false;}} fn living_jump_power(&self,_:&dyn LoopContext,e:&mut LivingJumpPowerEvent){if self.ensnared.blocked(e.entity){e.power=0.;}}
    fn living_entity_use_item_stop(&self,h:HostSide,e:&mut LivingEntityUseItemStopEvent)->Flow{colored_trident::stop(h,e)}
    fn living_entity_use_item_start(&self,h:HostSide,e:&mut LivingEntityUseItemStartEvent)->Flow{if ensnared::side_entity(&h,e.entity){Flow::Cancel}else{Flow::Continue}}
    fn living_entity_use_item_tick(&self,h:HostSide,e:&mut LivingEntityUseItemTickEvent)->Flow{if ensnared::side_entity(&h,e.entity){Flow::Cancel}else{Flow::Continue}}
    fn right_click_item(&self,h:HostSide,e:&mut RightClickItemEvent)->Flow{if ensnared::side_block(&h,e.click.player){*e.cancellation_result=InteractionResult::Fail;return Flow::Cancel;}let colored=match &h{HostSide::Client(h)=>matches!(e.click.stack.item().id(*h).as_str(),colored_trident::YELLOW|colored_trident::PURPLE),HostSide::Server(h)=>matches!(e.click.stack.item().id(*h).as_str(),colored_trident::YELLOW|colored_trident::PURPLE)};if colored{return colored_trident::click(h,e);}let artifact=match &h{HostSide::Client(h)=>staffs::artifact(&e.click.stack.item().id(*h)),HostSide::Server(h)=>staffs::artifact(&e.click.stack.item().id(*h))};if artifact{self.staffs.air(h,e,&self.geomancer_constructs,&self.winds)}else{self.ballistics.player_use(h,e)}}
    fn right_click_block(&self,h:HostSide,e:&mut RightClickBlockEvent)->Flow{if ensnared::side_block(&h,e.click.player){*e.cancellation_result=InteractionResult::Fail;return Flow::Cancel;}let artifact=match &h{HostSide::Client(h)=>e.click.stack.is_some_and(|s|staffs::artifact(&s.item().id(*h))),HostSide::Server(h)=>e.click.stack.is_some_and(|s|staffs::artifact(&s.item().id(*h)))};if artifact{self.staffs.block(h,e,&self.geomancer_constructs,&self.winds)}else{self.drowned_aux.trident_use(h,e)}}
    fn entity_enter_block(&self,h:&mut dyn ServerHost,e:&mut EntityEnterBlockEvent){if !matches!(e.kind,casters::GOLEM|squall::KIND){return;}let Some(ent)=h.entity(e.entity)else{return;};let Some(level)=ent.level(h)else{return;};if level.game_rule(h,"minecraft:mob_griefing").ok().flatten()!=Some(GameRuleValue::Bool(true)){return;}if level.block_state(h,e.pos).is_some_and(|s|h.block_in_tag(s.block(),"minecraft:crops")==Some(true)){let _=level.destroy_block_with_entity(h,e.pos,true,Some(ent),None,false);}}
    fn mob_spawn_placement_check(&self,h:&dyn Host,e:&mut MobSpawnPlacementCheckEvent){
        if matches!(e.kind,sunken::KIND|necromancer::DROWNED|whisperer::WAVE){sunken::spawn_check(h,e);return;}if e.reason==SpawnReason::Spawner{return;}
        let pos=[e.pos.x,e.pos.y,e.pos.z];if fungus::is_kind(e.kind)&&e.level.block_state(h,[pos[0],pos[1]-1,pos[2]]).is_some_and(|s|h.block_in_tag(s.block(),"minecraft:wart_blocks")==Some(true)){*e.result=SpawnCheck::Fail;}
        if e.kind==whisperer::KIND&&pos[1]<e.level.sea_level(h).unwrap_or(63){*e.result=SpawnCheck::Fail;}if (e.kind==JUNGLE||e.kind==mossy::KIND)&&e.level.brightness(h,LightLayer::Sky,pos).is_some_and(|v|v<=4){*e.result=SpawnCheck::Fail;}
        if matches!(e.kind,FROZEN|icy_creeper::KIND)&&e.level.can_see_sky(h,pos)==Some(false){*e.result=SpawnCheck::Fail;}
    }
    fn potential_spawns(&self,h:&dyn Host,e:&mut PotentialSpawnsEvent)->Flow{
        if e.category!="monster"{return Flow::Continue;}let Some(level)=h.level(e.dimension)else{return Flow::Continue;};let Some(biome)=level.biome_at(h,e.pos)else{return Flow::Continue;};
        // Biome tag membership is invariant until the data tables reload. Do not
        // issue the same host query on every natural monster-spawn attempt.
        const TAGS:[&str;11]=["dungeons_mobs:is_snowy","minecraft:is_jungle","minecraft:is_ocean","minecraft:is_end","minecraft:is_savanna","minecraft:is_mountain","minecraft:is_overworld","dungeons_mobs:is_soulsand","minecraft:has_structure/desert_pyramid","dungeons_mobs:is_peak_or_slope","dungeons_mobs:is_mushroom"];
        let cached={self.spawn_biome_cache.lock().unwrap().get(&biome).copied()};let flags=cached.unwrap_or_else(||{let mut b=0u16;for(i,tag)in TAGS.iter().enumerate(){if level.biome_in_tag(h,&biome,tag)==Some(true){b|=1<<i;}}self.spawn_biome_cache.lock().unwrap().insert(biome.clone(),b);b});let has=|i:u8|flags&(1u16<<i)!=0;
        let fortress=settings::enabled(settings::FORTRESS);let jungle_temple=settings::enabled(settings::JUNGLE_TEMPLE);let desert=settings::enabled(settings::DESERT)&&(has(8)||biome=="minecraft:desert");let structures=if fortress||jungle_temple||desert{level.structures_at(h,e.pos)}else{None};let inside=|name:&str|structures.as_ref().is_some_and(|s|s.iter().any(|x|x.structure==name&&x.in_box));
        if e.dimension=="minecraft:the_end"{let sum:u32=e.entries.iter().filter(|x|x.entity=="minecraft:enderman").map(|x|x.weight).sum();if sum>0&&sum<100{e.entries.push(SpawnEntry{entity:"minecraft:enderman".into(),weight:100-sum,min:4,max:4,constant:true});}}
        let add=|kind:&str,weight:u32,min:u32,max:u32|{if !e.entries.iter().any(|x|x.entity==kind){e.entries.push(SpawnEntry{entity:kind.into(),weight,min,max,constant:true});}};
        spawn_rules(flags,&biome,jungle_temple&&inside("minecraft:jungle_pyramid"),fortress&&inside("minecraft:fortress"),desert&&inside("minecraft:desert_pyramid"),add);Flow::Continue
    }
}
fn spawn_rules(flags:u16,biome:&str,jungle_temple:bool,fortress:bool,desert:bool,mut add:impl FnMut(&str,u32,u32,u32)){let has=|i:u8|flags&(1u16<<i)!=0;        if jungle_temple{add(whisperer::KIND,2,1,1);add(leapleaf::KIND,1,1,1);}if fortress{add(wildfire::KIND,1,1,1);}
        if matches!(biome,"minecraft:crimson_forest"|"minecraft:warped_forest"){add(fungus::KIND,5,1,1);add(fungus::ZOMBIE,1,1,1);}if has(2){add(sunken::KIND,80,1,2);add(necromancer::DROWNED,5,1,1);add(whisperer::WAVE,10,1,1);}if has(1){add(JUNGLE,100,2,4);add(mossy::KIND,80,1,2);add(leapleaf::KIND,50,1,1);add(whisperer::KIND,100,1,1);}
        if has(3)&&biome!="minecraft:the_end"{add(enderling::WATCH,50,2,4);add(enderling::BOSS,1,1,1);add(enderling::BLAST,30,1,1);add(enderling::SNARE,40,1,3);}if has(0){add(icy_creeper::KIND,100,1,1);add(FROZEN,100,1,1);add(iceologer::KIND,50,1,1);}if has(4){add(geomancer::KIND,50,1,1);}if has(5)&&has(9){add(windcaller::KIND,50,1,1);add(mountaineer::KIND,50,1,3);}let normal_overworld=has(6)&&!has(10);if normal_overworld||has(7){add(casters::WRAITH,60,1,1);}if normal_overworld{add(necromancer::KIND,5,1,1);}if desert{add(vanguard::KIND,1,1,5);}}
#[cfg(test)]mod spawn_rule_tests{use super::*;fn plan(mask:u16,biome:&str,temple:bool,fortress:bool,desert:bool)->Vec<(String,u32,u32,u32)>{let mut p=Vec::new();spawn_rules(mask,biome,temple,fortress,desert,|k,w,a,b|p.push((k.to_owned(),w,a,b)));p}#[test]fn original_snowy_added_weights(){let p=plan(1,"minecraft:snowy_plains",false,false,false);assert_eq!(p.len(),3);assert!(p.contains(&(icy_creeper::KIND.into(),100,1,1)));assert!(p.contains(&(FROZEN.into(),100,1,1)));assert!(p.contains(&(iceologer::KIND.into(),50,1,1)));}#[test]fn original_meadow_and_mushroom_tags(){let p=plan((1<<5)|(1<<9),"minecraft:meadow",false,false,false);assert!(p.contains(&(mountaineer::KIND.into(),50,1,3)));assert!(p.contains(&(windcaller::KIND.into(),50,1,1)));assert!(plan((1<<6)|(1<<10),"minecraft:mushroom_fields",false,false,false).is_empty());}#[test]fn jungle_temple_flag_gates_additions(){assert!(plan(0,"minecraft:jungle",false,false,false).is_empty());let p=plan(0,"minecraft:jungle",true,false,false);assert!(p.contains(&(whisperer::KIND.into(),2,1,1)));assert!(p.contains(&(leapleaf::KIND.into(),1,1,1)));}}
#[cfg(test)] pub(crate) fn reference_path(sub:&str)->std::path::PathBuf{std::env::var_os("DUNGEONS_REFERENCE_RESOURCES").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("reference/src/main/resources/assets/dungeons_mobs")).join(sub)}
#[cfg(test)]mod tests{use super::*;#[test]fn original_effect_durations(){assert_eq!([effect_ticks("easy",false),effect_ticks("normal",false),effect_ticks("hard",false)],[0,80,160]);assert_eq!([effect_ticks("easy",true),effect_ticks("normal",true),effect_ticks("hard",true)],[0,60,120]);}}
































