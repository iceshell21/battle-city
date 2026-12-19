use super::*;

#[test]
fn test_computes_frame_milliseconds() {
    assert_eq!(frame(60), (1000.0 / 60.0) * 60.0);
    assert_eq!(frame(0), 0.0);
}

#[test]
fn test_matches_field_geometry() {
    assert_eq!(FIELD_SIZE, 208.0);
    assert_eq!(TANK_SIZE, 16.0);
    assert_eq!(N_BRICK, 52);
    assert_eq!(N_STEEL, 26);
    assert_eq!(N_RIVER, 13);
    assert_eq!(N_SNOW, 13);
    assert_eq!(N_FOREST, 13);
}

#[test]
fn test_maps_kill_scores() {
    assert_eq!(kill_score(TankLevel::Basic), 100);
    assert_eq!(kill_score(TankLevel::Fast), 200);
    assert_eq!(kill_score(TankLevel::Power), 300);
    assert_eq!(kill_score(TankLevel::Armor), 400);
}

#[test]
fn test_shortens_spawn_interval_per_stage() {
    assert_eq!(bot_spawn_interval(1, false), frame(186));
    assert_eq!(bot_spawn_interval(1, true), frame(166));
    assert_eq!(bot_spawn_interval(35, false), frame(50));
    assert_eq!(bot_spawn_interval(99, false), frame(50));
}
