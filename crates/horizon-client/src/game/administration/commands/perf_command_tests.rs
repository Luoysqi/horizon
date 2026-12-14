//! `/perf start|stop` (PerfCommand, dedicated servers only, owners):
//! a recording that begins with the next tick, whose stop reports the
//! run and saves `debug/profiling/<date>-<level>-<version>.zip`; both
//! literals answer 0, and the failures are vanilla's exception texts.
use super::*;
use crate::game::native_machines::tests::server_game;
use std::time::{Duration, Instant};

/// A game on a dedicated server's tree (`Commands.includeDedicated`).
fn dedicated_game<'a>(resources: &'a mut Option<std::sync::Arc<crate::game::Resources>>) -> Game<'a> {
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

/// The zip `saveResults` wrote, by the name its line reports; taken back
/// out of `debug/profiling` so the run leaves nothing behind.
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
    let path = std::env::current_dir()
        .unwrap()
        .join("debug/profiling")
        .join(&name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    std::fs::remove_file(&path).ok();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    (name, names)
}

#[test]
#[ignore = "daily"]
fn start_then_stop_reports_the_run_and_saves_the_zip() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.chat_capture = Some(Vec::new());
    assert_eq!(run_dedicated(&mut game, "perf start", 4).unwrap(), 0);
    assert_eq!(keys(&mut game), [Some("commands.perf.started".to_owned())]);
    // `willStartRecordingMetrics`: nothing is recording until the tick.
    assert!(game.cmds.perf.is_none() && game.cmds.perf_delay.is_some());
    let err = run_dedicated(&mut game, "perf stop", 4).unwrap_err();
    assert_eq!(err.message.translation_key(), Some("commands.perf.notRunning"));
    assert!(game.cmds.perf_delay.is_some(), "the pending start stands");
    game.tick_command_extras();
    assert!(game.cmds.perf.is_some());
    assert_eq!(run_dedicated(&mut game, "perf stop", 4).unwrap(), 0);
    let seen = keys(&mut game);
    assert!(seen.contains(&Some("commands.perf.stopped".to_owned())), "{seen:?}");
    assert!(game.cmds.perf.is_none());
    let (name, entries) = take_report(&game);
    assert!(name.ends_with(".zip") && name.contains("-26.3.zip"), "{name}");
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
    take_report(&game);
}

#[test]
#[ignore = "daily"]
fn stop_without_a_recording_fails() {
    let mut resources = None;
    let mut game = dedicated_game(&mut resources);
    game.chat_capture = Some(Vec::new());
    let err = run_dedicated(&mut game, "perf stop", 4).unwrap_err();
    assert_eq!(err.message.translation_key(), Some("commands.perf.notRunning"));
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
    assert!(seen.contains(&Some("commands.perf.stopped".to_owned())), "{seen:?}");
    take_report(&game);
    let err = run_dedicated(&mut game, "perf stop", 4).unwrap_err();
    assert_eq!(err.message.translation_key(), Some("commands.perf.notRunning"));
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
