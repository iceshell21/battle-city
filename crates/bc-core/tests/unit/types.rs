use super::*;

#[test]
fn test_round_trips_point_through_ron() {
    let point = Point { x: 64.0, y: 192.0 };
    let text = ron::to_string(&point).expect("point serializes");
    let back: Point = ron::from_str(&text).expect("point deserializes");
    assert_eq!(point, back);
}

#[test]
fn test_round_trips_bot_group_through_ron() {
    let group = BotGroupConfig {
        tank_level: TankLevel::Fast,
        count: 18,
    };
    let text = ron::to_string(&group).expect("group serializes");
    let back: BotGroupConfig = ron::from_str(&text).expect("group deserializes");
    assert_eq!(group, back);
}

#[test]
fn test_loads_valid_stage_from_ron() {
    let text = r#"(name: "Stage 1", difficulty: 2, map: ["XEB"], bots: ["18*basic"])"#;
    let stage = RawStageConfig::from_ron(text).expect("stage parses");
    assert_eq!(stage.name, "Stage 1");
    assert_eq!(stage.difficulty, 2);
    assert!(!stage.custom);
    assert_eq!(stage.map, vec!["XEB".to_string()]);
}

#[test]
fn test_rejects_invalid_ron() {
    let error = RawStageConfig::from_ron("(name: ").expect_err("invalid ron is rejected");
    assert!(matches!(error, LoadError::Ron(_)));
}

#[test]
fn test_rejects_difficulty_out_of_range() {
    let text = r#"(name: "Stage 1", difficulty: 5, map: [], bots: [])"#;
    let error = RawStageConfig::from_ron(text).expect_err("difficulty 5 is rejected");
    assert!(matches!(error, LoadError::Difficulty(5)));
    let text = r#"(name: "Stage 1", difficulty: 0, map: [], bots: [])"#;
    let error = RawStageConfig::from_ron(text).expect_err("difficulty 0 is rejected");
    assert!(matches!(error, LoadError::Difficulty(0)));
}

#[test]
fn test_accepts_difficulty_bounds() {
    for difficulty in [1, 4] {
        let text = format!(r#"(name: "Stage", difficulty: {difficulty}, map: [], bots: [])"#);
        let stage = RawStageConfig::from_ron(&text).expect("difficulty is in range");
        assert_eq!(stage.difficulty, difficulty);
    }
}

#[test]
fn test_tolerates_custom_flag() {
    let text = r#"(name: "custom", custom: true, difficulty: 3, map: ["X  "], bots: ["1*basic"])"#;
    let stage = RawStageConfig::from_ron(text).expect("custom stage parses");
    assert!(stage.custom);
    let text = r#"(name: "1", difficulty: 1, map: [], bots: [])"#;
    let stage = RawStageConfig::from_ron(text).expect("built-in stage parses");
    assert!(!stage.custom);
}

#[test]
fn test_round_trips_stage_config_through_ron() {
    let stage = RawStageConfig {
        name: String::from("1"),
        custom: false,
        difficulty: 2,
        map: vec![String::from("X  X  "), String::from("E  X  ")],
        bots: vec![String::from("18*basic"), String::from("2*fast")],
    };
    let text = ron::to_string(&stage).expect("stage serializes");
    let back = RawStageConfig::from_ron(&text).expect("stage deserializes");
    assert_eq!(stage, back);
}
