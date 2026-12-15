//! `/perf start|stop` (PerfCommand, dedicated servers only, owners):
//! a recording that begins with the next tick, stops only at the tick's
//! end (`ActiveMetricsRecorder.end()`'s kill switch, `endTick`'s finish)
//! — by `/perf stop` or its ten seconds — reports the run to the source
//! that started it on that source's own channel, and saves
//! `debug/profiling/<date>-<level>-<version>.zip` named by
//! `FileUtil.findAvailableName`. Both literals answer 0.
use super::*;
use crate::game::native_machines::tests::server_game;
use horizon_core::geometry::Vec3;
use std::time::{Duration, Instant};

/// A game on a dedicated server's tree (`Commands.includeDedicated`).
fn dedicated_game<'a>(
    resources: &'a mut Option<std::sync::Arc<crate::game::Resources>>,
) -> Game<'a> {
    let mut game = server_game(resources);
    game.options.execution_role = crate::game::execution_role::ExecutionRole::DedicatedServer;
    game.build_registries();
    game.set_allow_commands(true);
    game
}

/// One dedicated command at `permission`, parsed off the dedicated tree
/// (the process-wide one stays integrated for the other tests).
fn run_dedicated(game: &mut Game<'_>, command: &str, permission: u8) -> R<i32> {
    let dispatcher = horizon_client::command::vanilla::build_for(false, true);
    game.ui.registries.permission = permission;
    let parsed = dispatcher.parse(command, &game.ui.registries);
    let (ctx, _) = parsed.executable().expect("a dedicated command");
    let (root, ctx) = (parsed.context.clone(), ctx.clone());
    game.run_chain(&root, &ctx)
}

fn keys(game: &mut Game<'_>) -> Vec<Option<String>> {
    game.chat_capture
        .as_ref()
        .unwrap()
        .iter()
        .map(|l| l.translation_key().map(str::to_owned))
        .collect()
}

fn profiling_dir() -> std::path::PathBuf {
    std::env::current_dir().unwrap().join("debug/profiling")
}

/// The zip `saveResults` wrote, named by its `reportSaved` line in the
/// capture: its entries, with the file taken back out of
/// `debug/profiling` so the run leaves nothing behind.
fn take_report(game: &Game<'_>) -> (String, Vec<String>) {
    let line = game
        .chat_capture
        .as_ref()
        .unwrap()
        .iter()
        .find(|l| l.translation_key() == Some("commands.perf.reportSaved"))
        .expect("a reportSaved line");
    let name = line.component()["with"][0]["text"]
        .as_str()
        .expect("the report name")
        .to_owned();
    let path = profiling_dir().join(&name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    std::fs::remove_file(&path).ok();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    (name, names)
}

/// The report name out of a console log line
/// (`System chat: Created debug report in <name>`), taken back out of
/// `debug/profiling`.
fn take_report_from_log(lines: &[String]) -> String {
    let line = lines
        .iter()
        .find(|l| l.contains("Created debug report in "))
        .unwrap_or_else(|| panic!("no report line in {lines:?}"));
    let name = line.rsplit("in ").next().unwrap().trim().to_owned();
    std::fs::remove_file(profiling_dir().join(&name)).ok();
    name
}

/// Starts a recording from the console (`console_broadcast` set, as
/// `console_line_telling` sets it) and ticks it active.
fn console_start(game: &mut Game<'_>) {
    let inform = game.console_broadcast.replace(true);
    let started = run_dedicated(game, "perf start", 4);
    game.console_broadcast = inform;
    assert_eq!(started.unwrap(), 0);
    game.tick_command_extras();
    assert!(game.cmds.perf.is_some());
}

#[test]
#[ignore = "daily"]
fn start_then_stop_reports_the_run_and_saves_the_zip() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.chat_capture = Some(Vec::new());
    assert_eq!(run_dedicated(&mut game, "perf start", 4).unwrap(), 0);
    assert_eq!(keys(&mut game), [Some("commands.perf.started".to_owned())]);
    // `willStartRecordingMetrics`: nothing is recording until the tick,
    // and a stop before it fails while the pending start stands.
    assert!(game.cmds.perf.is_none() && game.cmds.perf_delay.is_some());
    let err = run_dedicated(&mut game, "perf stop", 4).unwrap_err();
    assert_eq!(
        err.message.translation_key(),
        Some("commands.perf.notRunning")
    );
    assert!(game.cmds.perf_delay.is_some(), "the pending start stands");
    game.tick_command_extras();
    assert!(game.cmds.perf.is_some());
    // `end()` only sets the kill switch: no lines yet, still recording.
    assert_eq!(run_dedicated(&mut game, "perf stop", 4).unwrap(), 0);
    assert_eq!(keys(&mut game), [Some("commands.perf.started".to_owned())]);
    game.tick_command_extras();
    let seen = keys(&mut game);
    assert!(
        seen.contains(&Some("commands.perf.stopped".to_owned())),
        "{seen:?}"
    );
    assert!(game.cmds.perf.is_none());
    let (name, entries) = take_report(&game);
    // `findAvailableName` sanitizes first: the version's dot is an
    // underscore, and no other dot than the extension's survives.
    assert!(name.contains("-26_3.zip") && !name.contains("26.3"), "{name}");
    assert_eq!(name.matches('.').count(), 1, "{name}");
    assert_eq!(entries, ["system.txt", "metrics.json"]);
}

#[test]
#[ignore = "daily"]
fn a_second_start_while_recording_fails() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.chat_capture = Some(Vec::new());
    assert_eq!(run_dedicated(&mut game, "perf start", 4).unwrap(), 0);
    game.tick_command_extras();
    let err = run_dedicated(&mut game, "perf start", 4).unwrap_err();
    assert_eq!(
        err.message.translation_key(),
        Some("commands.perf.alreadyRunning")
    );
    assert_eq!(run_dedicated(&mut game, "perf stop", 4).unwrap(), 0);
    game.tick_command_extras();
    take_report(&game);
}

/// Between `/perf stop` and the tick's end the recording is still
/// active: a same-tick `/perf start` fails alreadyRunning and a second
/// stop answers 0 again; one finish then tells the run once.
#[test]
#[ignore = "daily"]
fn same_tick_stop_then_start_fails_and_double_stop_answers_zero() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.chat_capture = Some(Vec::new());
    assert_eq!(run_dedicated(&mut game, "perf start", 4).unwrap(), 0);
    game.tick_command_extras();
    assert_eq!(run_dedicated(&mut game, "perf stop", 4).unwrap(), 0);
    let err = run_dedicated(&mut game, "perf start", 4).unwrap_err();
    assert_eq!(
        err.message.translation_key(),
        Some("commands.perf.alreadyRunning")
    );
    assert_eq!(run_dedicated(&mut game, "perf stop", 4).unwrap(), 0);
    game.tick_command_extras();
    let seen = keys(&mut game);
    assert_eq!(
        seen.iter()
            .filter(|k| *k == &Some("commands.perf.stopped".to_owned()))
            .count(),
        1,
        "{seen:?}"
    );
    take_report(&game);
}

#[test]
#[ignore = "daily"]
fn stop_without_a_recording_fails() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.chat_capture = Some(Vec::new());
    let err = run_dedicated(&mut game, "perf stop", 4).unwrap_err();
    assert_eq!(
        err.message.translation_key(),
        Some("commands.perf.notRunning")
    );
}

#[test]
#[ignore = "daily"]
fn the_recording_ends_itself_after_ten_seconds() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.chat_capture = Some(Vec::new());
    assert_eq!(run_dedicated(&mut game, "perf start", 4).unwrap(), 0);
    game.tick_command_extras();
    game.cmds.perf.as_mut().unwrap().started = Instant::now() - Duration::from_secs(11);
    game.tick_command_extras();
    assert!(game.cmds.perf.is_none(), "the deadline ended it");
    let seen = keys(&mut game);
    assert!(
        seen.contains(&Some("commands.perf.stopped".to_owned())),
        "{seen:?}"
    );
    take_report(&game);
    let err = run_dedicated(&mut game, "perf stop", 4).unwrap_err();
    assert_eq!(
        err.message.translation_key(),
        Some("commands.perf.notRunning")
    );
}

/// `FileUtil.findAvailableName`'s counter is ` (n)`, space and parens:
/// with the plain name taken, the report gains it. The plain names are
/// taken between the stop and the finish tick that saves (the stamp is
/// UTC, as `filename_date_time` makes it), for the next few seconds so
/// a boundary crossing stays covered; a retry covers a parallel test
/// taking the counter first.
#[test]
#[ignore = "daily"]
fn the_report_name_takes_vanillas_counter_suffix() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.chat_capture = Some(Vec::new());
    let mut name = String::new();
    for _ in 0..5 {
        assert_eq!(run_dedicated(&mut game, "perf start", 4).unwrap(), 0);
        game.tick_command_extras();
        assert_eq!(run_dedicated(&mut game, "perf stop", 4).unwrap(), 0);
        let dir = profiling_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let mut taken = Vec::new();
        for ahead in 0..4 {
            // `filename_date_time`'s `HH.mm.ss`, sanitized by
            // `findAvailableName` to underscores like every other dot.
            let stamp = (chrono::Utc::now() + chrono::Duration::seconds(ahead))
                .format("%Y-%m-%d_%H_%M_%S");
            let path = dir.join(format!("{stamp}-{}-26_3.zip", game.level.name));
            std::fs::write(&path, b"").unwrap();
            taken.push(path);
        }
        game.tick_command_extras();
        let (reported, _) = take_report(&game);
        for path in &taken {
            std::fs::remove_file(path).ok();
        }
        name = reported;
        if name.contains(" (") {
            break;
        }
    }
    assert!(
        name.contains(" (") && name.ends_with(".zip"),
        "the taken name gains vanilla's ` (n)` counter: {name}"
    );
}

/// A console-started recording's tick-end lines reach the console log:
/// no command is running at the tick's end to carry them, so the finish
/// logs them itself, stopped line and report line alike.
#[test]
#[ignore = "daily"]
fn a_console_starts_tick_end_lines_reach_the_console_log_on_stop() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    console_start(&mut game);
    assert_eq!(run_dedicated(&mut game, "perf stop", 4).unwrap(), 0);
    let lines = crate::game::dedicated::capture_log(|| game.tick_command_extras());
    assert!(
        lines
            .iter()
            .any(|l| l.contains("System chat: Stopped performance profiling")),
        "{lines:?}"
    );
    let name = take_report_from_log(&lines);
    assert!(name.contains("-26_3.zip"), "{name}");
}

/// The same at the ten-second deadline, with no `/perf stop` at all.
#[test]
#[ignore = "daily"]
fn a_console_starts_tick_end_lines_reach_the_console_log_on_timeout() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    console_start(&mut game);
    game.cmds.perf.as_mut().unwrap().started = Instant::now() - Duration::from_secs(11);
    let lines = crate::game::dedicated::capture_log(|| game.tick_command_extras());
    assert!(game.cmds.perf.is_none(), "the deadline ended it");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("System chat: Stopped performance profiling")),
        "{lines:?}"
    );
    take_report_from_log(&lines);
}

/// A player-started recording's tick-end lines reach the player's chat
/// (the capture standing in for it here), not the console log.
#[test]
#[ignore = "daily"]
fn a_player_starts_tick_end_lines_reach_the_player() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.player = Some(
        horizon_client::motion::PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5))
            .unwrap(),
    );
    game.chat_capture = Some(Vec::new());
    assert_eq!(run_dedicated(&mut game, "perf start", 4).unwrap(), 0);
    game.tick_command_extras();
    assert_eq!(run_dedicated(&mut game, "perf stop", 4).unwrap(), 0);
    game.tick_command_extras();
    let seen = keys(&mut game);
    assert!(
        seen.contains(&Some("commands.perf.stopped".to_owned())),
        "{seen:?}"
    );
    take_report(&game);
}

#[test]
#[ignore = "daily"]
fn below_owners_perf_is_not_there() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    let dispatcher = horizon_client::command::vanilla::build_for(false, true);
    game.ui.registries.permission = 3;
    for line in ["perf start", "perf stop"] {
        let parsed = dispatcher.parse(line, &game.ui.registries);
        assert!(parsed.executable().is_err(), "{line}");
    }
    assert!(game.cmds.perf.is_none() && game.cmds.perf_delay.is_none());
}
