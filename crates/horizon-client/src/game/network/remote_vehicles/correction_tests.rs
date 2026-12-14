//! #20862: the server putting back the boat or mount the player drives keeps
//! its motion and is answered at once (`handleMoveVehicle`), and a teleport of
//! the driven mount takes the packet's motion (`handleTeleportEntity`).
use crate::game::*;
use horizon_client::{items::ItemStack, mobs::Mob, motion::PlayerMotion};
use horizon_core::geometry::Vec3;
use horizon_protocol::{
    connection::ConnReader,
    packets::play::{self, Clientbound as C, Serverbound as S},
};

fn sent_moves(reader: &mut ConnReader) -> Vec<play::MoveVehicleRequest> {
    reader
        .set_read_timeout(Some(std::time::Duration::from_millis(200)))
        .unwrap();
    let mut moves = Vec::new();
    while let Ok((id, body)) = reader.recv() {
        if let Ok(S::MoveVehicle(p)) = S::decode(id, &body) {
            moves.push(p);
        }
    }
    moves
}

/// A client game joined to a server, riding a saddled horse it drives at
/// (0.5, 64, 0.5).
fn with_driven_horse(test: impl FnOnce(&mut Game<'_>, &mut ConnReader)) {
    use crate::game::native_entity_refs::tests::with_client_game;
    use crate::game::remote::tests::connect_menu_test;

    with_client_game(|game| {
        let (mut reader, _writer) = connect_menu_test(game);
        game.handle_packet(C::Login(play::Login {
            player_id: 1,
            hardcore: false,
            levels: vec!["minecraft:overworld".into()],
            max_players: 20,
            chunk_radius: 8,
            simulation_distance: 8,
            reduced_debug_info: false,
            show_death_screen: true,
            limited_crafting: false,
            spawn: play::SpawnInfo {
                dimension_type: 0,
                dimension: "minecraft:overworld".into(),
                seed: 1,
                game_type: 0,
                previous_game_type: None,
                debug: false,
                flat: false,
                last_death: None,
                portal_cooldown: 0,
                sea_level: 63,
            },
            online_mode: false,
            enforces_secure_chat: false,
        }))
        .unwrap();
        let remote = game.remote.as_mut().unwrap();
        remote.joined = true;
        remote.first_passenger = true;
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        let kind = game.res.mob_types().get("minecraft:horse").unwrap().clone();
        let mut horse = Mob::new(7, kind, Vec3::new(0.5, 64.0, 0.5), 0.0);
        horse.set_saddle(Some(ItemStack::new("minecraft:saddle", 1)));
        horse.velocity = Vec3::new(0.3, 0.0, 0.2);
        game.mobs.clear();
        game.mobs.push(horse);
        game.riding = Some(7);
        assert!(game.driven_mount().is_some());
        sent_moves(&mut reader);
        test(game, &mut reader);
    });
}

#[test]
#[ignore = "daily"]
fn a_corrected_vehicle_keeps_its_speed_and_answers_with_its_place() {
    with_driven_horse(|game, reader| {
        game.handle_packet(C::MoveVehicle(play::MoveVehicle {
            position: [2.5, 65.0, 0.5],
            yaw: 450.0,
            pitch: 12.0,
        }))
        .unwrap();
        let m = &game.mobs[0];
        assert_eq!(m.position, Vec3::new(2.5, 65.0, 0.5));
        assert_eq!(m.previous, m.position, "absSnapTo sets the old position");
        assert_eq!(
            m.velocity,
            Vec3::new(0.3, 0.0, 0.2),
            "absSnapTo keeps the motion"
        );
        assert_eq!((m.yaw, m.head_pitch), (90.0, 12.0));
        let moves = sent_moves(reader);
        assert_eq!(moves.len(), 1, "answered once, at once: {moves:?}");
        assert_eq!(moves[0].position, [2.5, 65.0, 0.5]);
        assert_eq!((moves[0].yaw, moves[0].pitch), (90.0, 12.0));

        // Already there: no snap (the turn stays), but still an answer.
        game.handle_packet(C::MoveVehicle(play::MoveVehicle {
            position: [2.5, 65.0, 0.5],
            yaw: 0.0,
            pitch: 0.0,
        }))
        .unwrap();
        assert_eq!((game.mobs[0].yaw, game.mobs[0].head_pitch), (90.0, 12.0));
        assert_eq!(sent_moves(reader).len(), 1);

        // The boat the player drives: the same.
        game.mobs.clear();
        let mut boat =
            super::super::boats::Boat::new(9, "oak".into(), Vec3::new(0.5, 63.0, 0.5), 0.0);
        boat.velocity = Vec3::new(0.0, 0.0, 1.5);
        game.boats.push(boat);
        game.riding = Some(9);
        game.handle_packet(C::MoveVehicle(play::MoveVehicle {
            position: [0.5, 63.0, 4.0],
            yaw: -30.0,
            pitch: 0.0,
        }))
        .unwrap();
        let b = &game.boats[0];
        assert_eq!(b.position, Vec3::new(0.5, 63.0, 4.0));
        assert_eq!(b.velocity, Vec3::new(0.0, 0.0, 1.5));
        assert_eq!(b.yaw, -30.0);
        let moves = sent_moves(reader);
        assert_eq!(moves.len(), 1, "{moves:?}");
        assert_eq!((moves[0].position, moves[0].yaw), ([0.5, 63.0, 4.0], -30.0));

        // ClientPacketListener.handleSetEntityMotion: a player-driven boat takes
        // the server's velocity rather than dropping the packet.
        assert!(game.controls_boat(9));
        game.handle_packet(C::SetEntityMotion(play::SetEntityMotion {
            id: 9,
            velocity: [0.25, 0.4, -0.15],
        }))
        .unwrap();
        assert_eq!(
            game.boats[0].velocity,
            Vec3::new(0.25, 0.4, -0.15),
            "SetEntityMotion applies server velocity to the player-driven boat"
        );
    });
}

#[test]
#[ignore = "daily"]
fn a_teleported_driven_mount_takes_the_packets_motion() {
    use play::relative::DELTA_Y;
    with_driven_horse(|game, reader| {
        game.handle_packet(C::TeleportEntity(play::TeleportEntity {
            id: 7,
            position: [3.5, 64.0, 0.5],
            delta: [0.1, 0.5, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            relatives: DELTA_Y,
            on_ground: false,
        }))
        .unwrap();
        let m = &game.mobs[0];
        assert_eq!(m.position, Vec3::new(3.5, 64.0, 0.5));
        assert_eq!(
            m.velocity,
            Vec3::new(0.1, 0.5, 0.0),
            "Y relative, X and Z set"
        );
        assert!(
            sent_moves(reader).is_empty(),
            "a move vanilla interpolates isn't answered"
        );

        // Over 64 blocks it is snapped, and the snap is answered.
        game.handle_packet(C::TeleportEntity(play::TeleportEntity {
            id: 7,
            position: [103.5, 64.0, 0.5],
            delta: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            relatives: 0,
            on_ground: true,
        }))
        .unwrap();
        let moves = sent_moves(reader);
        assert_eq!(moves.len(), 1, "{moves:?}");
        assert_eq!(moves[0].position, [103.5, 64.0, 0.5]);
    });
}

/// `handleMoveVehicle` walks to `getRootVehicle`: the mount this client
/// drives rides a root horse, so the correction snaps the root (and
/// answers with its place), not the mount below it. A NoAI root's
/// `Mob.getControllingPassenger` fallback gives no controller, and a root
/// whose first passenger is someone else gives the mount below it none
/// either, so corrections for those are ignored.
#[test]
#[ignore = "daily"]
fn a_corrected_root_vehicle_above_the_driven_mount_is_snapped_and_answered() {
    with_driven_horse(|game, reader| {
        let kind = game.res.mob_types().get("minecraft:horse").unwrap().clone();
        let mut root = Mob::new(8, kind, Vec3::new(10.5, 64.0, 0.5), 0.0);
        root.velocity = Vec3::new(0.0, 0.0, -0.4);
        // As `SetPassengers` seats it: the driven mount is the root's
        // first passenger, its controller.
        root.extra.rider = Some(7);
        game.mobs.push(root);
        game.mobs[0].extra.mount = Some(8);
        game.handle_packet(C::MoveVehicle(play::MoveVehicle {
            position: [20.5, 65.0, 0.5],
            yaw: 90.0,
            pitch: 0.0,
        }))
        .unwrap();
        assert_eq!(game.mobs[1].position, Vec3::new(20.5, 65.0, 0.5));
        assert_eq!(
            game.mobs[1].velocity,
            Vec3::new(0.0, 0.0, -0.4),
            "absSnapTo keeps the root's motion"
        );
        assert_eq!(
            game.mobs[0].position,
            Vec3::new(0.5, 64.0, 0.5),
            "the driven mount below the root is not snapped"
        );
        let moves = sent_moves(reader);
        assert_eq!(moves.len(), 1, "answered once, at once: {moves:?}");
        assert_eq!(moves[0].position, [20.5, 65.0, 0.5]);

        game.mobs[1].no_ai = true;
        game.handle_packet(C::MoveVehicle(play::MoveVehicle {
            position: [30.5, 65.0, 0.5],
            yaw: 0.0,
            pitch: 0.0,
        }))
        .unwrap();
        assert_eq!(game.mobs[1].position, Vec3::new(20.5, 65.0, 0.5));
        assert!(sent_moves(reader).is_empty(), "a NoAI root is not answered");

        game.mobs[1].no_ai = false;
        game.mobs[1].extra.rider = Some(999);
        game.handle_packet(C::MoveVehicle(play::MoveVehicle {
            position: [30.5, 65.0, 0.5],
            yaw: 0.0,
            pitch: 0.0,
        }))
        .unwrap();
        assert_eq!(game.mobs[1].position, Vec3::new(20.5, 65.0, 0.5));
        assert!(
            sent_moves(reader).is_empty(),
            "a root whose first passenger is not the driven mount is not answered"
        );
    });
}

/// `setValuesFromPositionPacket` puts the driven mount's old position and
/// rotations through the packet's relative rules too: a relative axis
/// advances the old values by the same change, an absolute one snaps them.
#[test]
#[ignore = "daily"]
fn a_relative_teleport_of_the_driven_mount_advances_its_old_place() {
    use play::relative::{X, X_ROT, Y_ROT, Z};
    with_driven_horse(|game, _reader| {
        let m = &mut game.mobs[0];
        m.previous = Vec3::new(0.25, 63.5, 0.75);
        m.yaw = 20.0;
        m.previous_yaw = 15.0;
        m.head_pitch = 10.0;
        m.previous_head_pitch = 5.0;
        game.handle_packet(C::TeleportEntity(play::TeleportEntity {
            id: 7,
            position: [1.0, 70.0, -1.0],
            delta: [0.0; 3],
            yaw: 30.0,
            pitch: 12.0,
            relatives: X | Z | Y_ROT | X_ROT,
            on_ground: false,
        }))
        .unwrap();
        let m = &game.mobs[0];
        assert_eq!(m.position, Vec3::new(1.5, 70.0, -0.5));
        assert_eq!(
            m.previous,
            Vec3::new(1.25, 70.0, -0.25),
            "X and Z keep the tick's movement, Y snaps"
        );
        assert_eq!((m.yaw, m.previous_yaw), (50.0, 45.0));
        assert_eq!((m.head_pitch, m.previous_head_pitch), (22.0, 17.0));
    });
}
