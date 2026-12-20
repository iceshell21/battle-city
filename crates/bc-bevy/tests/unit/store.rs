use super::*;
use bc_core::systems::input::KeyCode;

fn result(scores: &[u32]) -> GameResult {
    GameResult {
        stage_name: String::from("1"),
        scores: scores.to_vec(),
        cleared: false,
        autopilot: vec![false],
    }
}

fn custom(name: &str) -> RawStageConfig {
    RawStageConfig {
        name: name.to_string(),
        custom: true,
        difficulty: 1,
        map: vec![String::from("x"); 13],
        bots: vec![String::from("1*basic")],
    }
}

#[test]
fn test_defaults_match_original() {
    let store = UiStore::default();
    assert_eq!(store.last_game, None);
    assert_eq!(store.hi_score, DEFAULT_HI_SCORE);
    assert_eq!(store.hi_score, 20000);
    assert_eq!(store.editor_content, None);
    assert!(store.custom_stages.is_empty());
    assert_eq!(store.bindings, Bindings::default());
    assert!(store.autopilot);
}

#[test]
fn test_next_hi_score() {
    assert_eq!(next_hi_score(20000, &[]), 20000);
    assert_eq!(next_hi_score(20000, &[100, 500]), 20000);
    assert_eq!(next_hi_score(20000, &[100, 30000]), 30000);
}

#[test]
fn test_finish_game_updates_hi_score() {
    let mut store = UiStore::default();
    store.finish_game(result(&[500, 30000]));
    assert_eq!(store.hi_score, 30000);
    let last = store.last_game.clone().expect("last game");
    assert!(last.new_hi_score);
    assert_eq!(last.result.scores, vec![500, 30000]);

    store.finish_game(result(&[100, 200]));
    assert_eq!(store.hi_score, 30000);
    assert!(!store.last_game.expect("last game").new_hi_score);
}

#[test]
fn test_record_scores_keeps_last_game() {
    let mut store = UiStore::default();
    store.finish_game(result(&[500]));
    let last = store.last_game.clone();
    store.record_scores(&[40000]);
    assert_eq!(store.hi_score, 40000);
    assert_eq!(store.last_game, last);
}

#[test]
fn test_custom_stage_upsert_and_delete() {
    let mut store = UiStore::default();
    store.add_custom_stage(custom("a"));
    store.add_custom_stage(custom("b"));
    let mut updated = custom("a");
    updated.difficulty = 4;
    store.add_custom_stage(updated);
    let names: Vec<&str> = store
        .custom_stages
        .iter()
        .map(|stage| stage.name.as_str())
        .collect();
    assert_eq!(names, vec!["a", "b"]);
    assert_eq!(store.custom_stages[0].difficulty, 4);
    store.delete_custom_stage("a");
    assert_eq!(store.custom_stages, vec![custom("b")]);
}

#[test]
fn test_binding_mutation_and_reset() {
    let mut store = UiStore::default();
    assert!(store.set_binding(0, Action::Fire, KeyCode::new(42)));
    assert_eq!(store.bindings.players[0].fire, KeyCode::new(42));
    store.reset_bindings();
    assert_eq!(store.bindings, Bindings::default());
}

#[test]
fn test_all_stages_builtin_then_custom() {
    let mut store = UiStore::default();
    store.add_custom_stage(custom("z"));
    store.add_custom_stage(custom("y"));
    let builtin = vec![String::from("1"), String::from("2")];
    let mut names: Vec<String> = builtin.clone();
    names.extend(store.custom_stages.iter().map(|stage| stage.name.clone()));
    assert_eq!(names, vec!["1", "2", "z", "y"]);
}

#[test]
fn test_format_score() {
    assert_eq!(format_score(0), "    00");
    assert_eq!(format_score(500), "   500");
    assert_eq!(format_score(20000), " 20000");
    assert_eq!(format_score(123456), "123456");
    assert_eq!(format_score(1234567), "1234567");
}

#[test]
fn test_editor_content_is_settable() {
    let mut store = UiStore::default();
    store.set_editor_content(Some(custom("draft")));
    assert_eq!(store.editor_content, Some(custom("draft")));
    store.set_editor_content(None);
    assert_eq!(store.editor_content, None);
}

#[test]
fn test_persisted_round_trip() {
    let mut store = UiStore {
        hi_score: 33000,
        autopilot: false,
        ..UiStore::default()
    };
    store.add_custom_stage(custom("mine"));
    store.set_binding(1, Action::Up, KeyCode::new(7));
    store.finish_game(result(&[100]));
    store.set_editor_content(Some(custom("draft")));

    let text = store.to_ron().expect("serialize");
    let loaded = UiStore::from_ron(&text).expect("deserialize");
    assert_eq!(loaded.hi_score, 33000);
    assert!(!loaded.autopilot);
    assert_eq!(loaded.custom_stages, store.custom_stages);
    assert_eq!(loaded.bindings, store.bindings);
    assert_eq!(loaded.last_game, None);
    assert_eq!(loaded.editor_content, None);
}

#[test]
fn test_partial_file_merges_defaults() {
    let store = UiStore::from_ron("(version: 0, state: (hi_score: 4242))").expect("parse");
    assert_eq!(store.hi_score, 4242);
    assert!(store.autopilot);
    assert_eq!(store.bindings, Bindings::default());
    assert!(store.custom_stages.is_empty());
}

#[test]
fn test_unknown_version_is_ignored() {
    let store = UiStore::from_ron("(version: 9, state: (hi_score: 4242))").expect("parse");
    assert_eq!(store.hi_score, DEFAULT_HI_SCORE);
}

#[test]
fn test_save_and_load() {
    let path = std::env::temp_dir().join("bc-store-roundtrip-test.ron");
    let store = UiStore {
        hi_score: 9999,
        autopilot: false,
        ..UiStore::default()
    };
    store.save(&path).expect("save");
    let loaded = UiStore::load_or_default(&path);
    assert_eq!(loaded.hi_score, 9999);
    assert!(!loaded.autopilot);
    let _ = std::fs::remove_file(&path);
    assert_eq!(UiStore::load_or_default(&path), UiStore::default());
}

#[test]
fn test_animation_clock_advances() {
    let mut clock = AnimationClock::default();
    assert_eq!(clock.elapsed(), 0.0);
    clock.advance(16.0);
    clock.advance(17.0);
    assert_eq!(clock.elapsed(), 33.0);
}
