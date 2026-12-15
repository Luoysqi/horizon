//! The local (in-place) player's block-contact and death criteria, and a
//! guest's block contact through the same shared drain: entering a block
//! grants `enter_block`, sliding down honey on a twentieth tick grants
//! `slide_down_block`, and dying to a zombie grants `entity_killed_player`
//! with that zombie as the killer.
use super::*;
use crate::game::{game_tests::tests::server_game, native_guest_turn_tests::with_guests};
use horizon_client::{
    chunk::Chunk,
    mobs::Mob,
    motion::{MotionWorld, PlayerMotion},
};
use horizon_core::geometry::Vec3;
use std::sync::Arc;

fn tree(dir: &str, files: &[(&str, &str)]) -> Arc<Tree> {
    let scratch = std::env::current_dir().unwrap().join(dir);
    let advancements = scratch.join("data/testmod/advancement");
    std::fs::create_dir_all(&advancements).unwrap();
    for (name, json) in files {
        std::fs::write(advancements.join(format!("{name}.json")), json).unwrap();
    }
    let tree = Arc::new(Tree::load(&scratch.join("data")));
    let _ = std::fs::remove_dir_all(&scratch);
    tree
}

/// One block-contact sweep of the local player's position, its events taken
/// the way a tick's drain takes them.
fn sweep(game: &mut Game<'_>) -> Vec<horizon_client::motion::MotionEvent> {
    let mut player = game.player.take().unwrap();
    {
        let mut world = MotionWorld {
            entities: &[],
            player: &mut player,
            scene: &mut game.world,
            assets: &game.pack.assets,
            collision_binding: game.collision,
            resources: game.motion,
            health: &game.health_resources,
            tag_items: None,
            loop_context: &game.loop_context,
            damage_hooks: &game.damage_hooks,
            block_registries: Some(&game.pack.block_registries),
        };
        world.apply_effects_from_blocks().unwrap();
    }
    let events = std::mem::take(&mut player.events);
    game.player = Some(player);
    events
}

fn put(game: &mut Game<'_>, x: i32, y: i32, z: i32, block: &str) {
    let state = game.pack.assets.registry.default_state(block).unwrap();
    game.world.set(x, y, z, state).unwrap();
}

/// `ServerPlayer.onInsideBlock` for the local player: standing in a sweet
/// berry bush grants an `enter_block` criterion naming it.
#[test]
#[ignore = "daily"]
fn local_enter_block_grants() {
    let mut resources = None;
    let mut game = server_game(&mut resources);
    game.adv.tree = tree(
        "local-enter-data",
        &[(
            "entered",
            r#"{"criteria":{"c":{"trigger":"minecraft:enter_block","conditions":{"blocks":"minecraft:sweet_berry_bush"}}}}"#,
        )],
    );
    put(&mut game, 0, 64, 0, "minecraft:sweet_berry_bush");
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
    let events = sweep(&mut game);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, horizon_client::motion::MotionEvent::EnterBlock { .. })),
        "the pass reports the block entered: {events:?}"
    );
    game.record_combat(&events);
    assert!(
        game.adv.progress.has("testmod:entered", "c"),
        "enter_block grants for the local player"
    );
}

/// `HoneyBlock.entityInside` for the local player: falling along a honey
/// block's side grants `slide_down_block` only on a twentieth tick.
#[test]
#[ignore = "daily"]
fn local_honey_slide_grants_on_the_twentieth_tick() {
    let mut resources = None;
    let mut game = server_game(&mut resources);
    game.adv.tree = tree(
        "local-slide-data",
        &[(
            "slid",
            r#"{"criteria":{"c":{"trigger":"minecraft:slide_down_block","conditions":{"blocks":"minecraft:honey_block"}}}}"#,
        )],
    );
    put(&mut game, 1, 64, 0, "minecraft:honey_block");
    let mut player = PlayerMotion::new(game.motion, Vec3::new(0.76, 64.0, 0.5)).unwrap();
    // Falling fast enough to slide (`HoneyBlock`'s -0.08 threshold), not grounded.
    player.velocity.y = -1.0;
    game.player = Some(player);
    // Not a twentieth tick: the criterion is not checked yet.
    game.world.game_time = 21;
    let events = sweep(&mut game);
    game.record_combat(&events);
    assert!(
        !game.adv.progress.has("testmod:slid", "c"),
        "no slide criterion off the twentieth tick"
    );
    // The twentieth tick, still sliding: it grants.
    game.world.game_time = 40;
    game.player.as_mut().unwrap().velocity.y = -1.0;
    let events = sweep(&mut game);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, horizon_client::motion::MotionEvent::HoneySlide { .. })),
        "the slide queues its event: {events:?}"
    );
    game.record_combat(&events);
    assert!(
        game.adv.progress.has("testmod:slid", "c"),
        "slide_down_block grants on the twentieth tick"
    );
}

/// `Entity.awardKillScore` for the local player: killed by a zombie,
/// `entity_killed_player` grants with that zombie as the killer (the
/// vanilla adventure/root `killed_by_something`, and an entity-conditioned
/// criterion naming the zombie).
#[test]
#[ignore = "daily"]
fn local_death_by_a_zombie_grants_entity_killed_player() {
    let mut resources = None;
    let mut game = server_game(&mut resources);
    game.build_registries();
    game.set_allow_commands(true);
    game.adv.tree = tree(
        "local-killed-data",
        &[
            (
                "killed",
                r#"{"criteria":{"c":{"trigger":"minecraft:entity_killed_player"}}}"#,
            ),
            (
                "killed_by_zombie",
                r#"{"criteria":{"c":{"trigger":"minecraft:entity_killed_player","conditions":{"entity":{"minecraft:entity_type":"minecraft:zombie"}}}}}"#,
            ),
        ],
    );
    let zombie_type = game
        .res
        .mob_types()
        .get("minecraft:zombie")
        .unwrap()
        .clone();
    let mut zombie = Mob::new(90, zombie_type, Vec3::new(2.5, 64.0, 0.5), 0.0);
    zombie.health = 20.0;
    game.mobs.push(zombie);
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
    assert!(
        game.hurt_player_from(
            100.0,
            Some([2.5, 64.0, 0.5]),
            "minecraft:mob_attack",
            Some(Some(90)),
            false
        ),
        "the zombie's blow lands"
    );
    assert!(
        game.player.as_ref().unwrap().health.dead_or_dying(),
        "the blow kills the local player"
    );
    let events = std::mem::take(&mut game.player.as_mut().unwrap().events);
    game.record_combat(&events);
    assert!(
        game.adv.progress.has("testmod:killed", "c"),
        "entity_killed_player grants for the local player"
    );
    assert!(
        game.adv.progress.has("testmod:killed_by_zombie", "c"),
        "with the zombie as the kill credit"
    );
}

/// A LAN guest entering a block still grants through the guest drain, once:
/// a second tick inside the same bush does not grant it again (the
/// criterion is already held).
#[test]
#[ignore = "daily"]
fn a_guest_entering_a_block_still_grants_once() {
    with_guests(|game| {
        game.adv.tree = tree(
            "guest-enter-data",
            &[(
                "entered",
                r#"{"criteria":{"c":{"trigger":"minecraft:enter_block","conditions":{"blocks":"minecraft:sweet_berry_bush"}}}}"#,
            )],
        );
        if !game.world.chunks.contains_key(&(0, 0)) {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        }
        // The fixture guest (conn 12) stands at [3.0, 64.0, 5.0].
        put(game, 3, 64, 5, "minecraft:sweet_berry_bush");
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .guests
            .update_all(|guest| guest.advancements_loaded = true);
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |guest| {
                guest.moves.push(horizon_client::lan::guest::GuestMove {
                    from: guest.position,
                    to: guest.position,
                    on_ground: false,
                    rests_on_ground: false,
                    boundary: None,
                });
            })
            .unwrap();
        game.tick_guests();
        let granted = |game: &Game<'_>| {
            game.lan
                .as_ref()
                .unwrap()
                .hub
                .guest(12)
                .unwrap()
                .advancements
                .criteria
                .get("testmod:entered")
                .is_some_and(|criteria| criteria.contains_key("c"))
        };
        assert!(granted(game), "the guest's enter_block grants");
        // A second tick in the bush: still granted, still one criterion.
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |guest| {
                guest.moves.push(horizon_client::lan::guest::GuestMove {
                    from: guest.position,
                    to: guest.position,
                    on_ground: false,
                    rests_on_ground: false,
                    boundary: None,
                });
            })
            .unwrap();
        game.tick_guests();
        assert!(granted(game), "and not ungranted by the second tick");
    });
}
