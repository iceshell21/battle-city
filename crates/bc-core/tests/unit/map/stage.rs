use super::*;

fn stage_rows(center: &str) -> Vec<String> {
    let mut rows = Vec::new();
    for row in 0..13 {
        let mut cells = Vec::new();
        for col in 0..13 {
            if row == 6 && col == 6 {
                cells.push(center.to_string());
            } else if row == 12 && col == 6 {
                cells.push(String::from("e"));
            } else {
                cells.push(String::from("x"));
            }
        }
        rows.push(cells.join(" "));
    }
    rows
}

#[test]
fn test_expands_short_brick_hex() {
    assert_eq!(parse_brick_bits("1").expect("valid"), 0xf000);
    assert_eq!(parse_brick_bits("2").expect("valid"), 0x0f00);
    assert_eq!(parse_brick_bits("4").expect("valid"), 0x00f0);
    assert_eq!(parse_brick_bits("8").expect("valid"), 0x000f);
    assert_eq!(parse_brick_bits("f").expect("valid"), 0xffff);
    assert_eq!(parse_brick_bits("0").expect("valid"), 0);
}

#[test]
fn test_keeps_full_brick_hex() {
    assert_eq!(parse_brick_bits("abcd").expect("valid"), 0xabcd);
}

#[test]
fn test_rejects_invalid_brick_hex() {
    assert!(matches!(
        parse_brick_bits("12"),
        Err(LoadError::BrickHex(_))
    ));
    assert!(matches!(
        parse_brick_bits("zzzz"),
        Err(LoadError::BrickHex(_))
    ));
}

#[test]
fn test_parses_brick_quadrant_bits() {
    assert_eq!(parse_brick_bits("1").expect("valid"), 0xf000);
    assert_eq!(parse_brick_bits("2").expect("valid"), 0x0f00);
    assert_eq!(parse_brick_bits("4").expect("valid"), 0x00f0);
    assert_eq!(parse_brick_bits("8").expect("valid"), 0x000f);
    assert_eq!(parse_brick_bits("f").expect("valid"), 0xffff);
    assert_eq!(parse_brick_bits("ffff").expect("valid"), 0xffff);
    assert_eq!(parse_brick_bits("abcd").expect("valid"), 0xabcd);
    assert!(matches!(
        parse_brick_bits("abc"),
        Err(LoadError::BrickHex(_))
    ));
}

#[test]
fn test_rejects_duplicate_eagle_stage() {
    let mut rows = empty_rows();
    set_cell(&mut rows, 0, 0, "E");
    set_cell(&mut rows, 12, 6, "E");
    let raw = RawStageConfig {
        name: String::from("bad"),
        custom: false,
        difficulty: 1,
        map: rows,
        bots: vec![String::from("20*basic")],
    };
    let error = parse_stage(&raw).expect_err("two eagles are rejected");
    assert!(matches!(error, LoadError::EagleCount(2)));
    assert!(error.to_string().contains("Eagle"), "{error}");
}

#[test]
fn test_maps_brick_nibbles_to_quadrants() {
    let map = parse_stage_map(&stage_rows("bffff")).expect("map parses");
    for row in 24..28 {
        for col in 24..28 {
            assert!(map.brick_at(row, col), "cell {row},{col}");
        }
    }
}

#[test]
fn test_maps_steel_bits() {
    let map = parse_stage_map(&stage_rows("t5")).expect("map parses");
    assert!(map.steel_at(12, 12));
    assert!(!map.steel_at(12, 13));
    assert!(map.steel_at(13, 12));
    assert!(!map.steel_at(13, 13));
}

#[test]
fn test_places_eagle_and_markers() {
    let map = parse_stage_map(&stage_rows("r")).expect("map parses");
    assert_eq!(map.eagle(), Some(Point { x: 96.0, y: 192.0 }));
    assert!(map.river_at(6, 6));
}

#[test]
fn test_rejects_two_eagles() {
    let mut rows = stage_rows("x");
    rows[10] = rows[10].replace("x", "e");
    assert!(matches!(
        parse_stage_map(&rows),
        Err(LoadError::EagleCount(2))
    ));
}

#[test]
fn test_rejects_unknown_item() {
    assert!(matches!(
        parse_stage_map(&stage_rows("q")),
        Err(LoadError::MapItem(_))
    ));
}

#[test]
fn test_rejects_short_rows() {
    let rows = vec![String::from("x")];
    assert!(matches!(parse_stage_map(&rows), Err(LoadError::MapRow(0))));
}

#[test]
fn test_validates_bot_descriptors() {
    let groups = parse_stage_bots(&[String::from("18*basic"), String::from("2*fast")])
        .expect("descriptors parse");
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].count, 18);
    assert!(matches!(
        parse_stage_bots(&[String::from("100*basic")]),
        Err(LoadError::BotDescriptor(_))
    ));
    assert!(matches!(
        parse_stage_bots(&[String::from("1*giant")]),
        Err(LoadError::BotDescriptor(_))
    ));
    assert!(matches!(
        parse_stage_bots(&[String::from("1.5*basic")]),
        Err(LoadError::BotDescriptor(_))
    ));
}

#[test]
fn test_expands_bot_queue_in_order() {
    let groups = parse_stage_bots(&[String::from("2*basic"), String::from("1*armor")])
        .expect("descriptors parse");
    assert_eq!(
        expand_bots(&groups),
        vec![TankLevel::Basic, TankLevel::Basic, TankLevel::Armor]
    );
}

#[test]
fn test_expands_bot_groups_in_declared_order() {
    let groups = [
        BotGroupConfig {
            tank_level: TankLevel::Basic,
            count: 2,
        },
        BotGroupConfig {
            tank_level: TankLevel::Fast,
            count: 1,
        },
    ];
    assert_eq!(
        expand_bots(&groups),
        vec![TankLevel::Basic, TankLevel::Basic, TankLevel::Fast]
    );
}

fn empty_rows() -> Vec<String> {
    (0..13).map(|_| vec!["x"; 13].join(" ")).collect()
}

fn set_cell(rows: &mut [String], row: usize, col: usize, token: &str) {
    let mut cells: Vec<String> = rows[row].split_whitespace().map(str::to_string).collect();
    cells[col] = token.to_string();
    rows[row] = cells.join(" ");
}

fn brick_count(map: &TerrainMap) -> usize {
    let mut count = 0;
    map.for_each_brick(|_, _, _| count += 1);
    count
}

fn steel_count(map: &TerrainMap) -> usize {
    let mut count = 0;
    map.for_each_steel(|_, _, _| count += 1);
    count
}

#[test]
fn test_accepts_stage_token_vocabulary() {
    for token in [
        "x", "b3", "b4", "b5", "b8", "ba", "bc", "bf", "t3", "t5", "ta", "tc", "tf", "r", "s", "f",
    ] {
        let map = parse_stage_map(&stage_rows(token)).unwrap_or_else(|_| panic!("{token}"));
        match token.chars().next() {
            Some('b') => assert!(brick_count(&map) > 0, "{token}"),
            Some('t') => assert!(steel_count(&map) > 0, "{token}"),
            Some('r') => assert!(map.river_at(6, 6), "{token}"),
            Some('s') => assert!(map.is_snow_at(104.0, 104.0), "{token}"),
            Some('f') => {
                let mut count = 0;
                map.for_each_forest(|_, _, _| count += 1);
                assert!(count > 0, "{token}");
            }
            _ => {}
        }
    }
}

#[test]
fn test_accepts_eagle_token_variants() {
    for token in ["e", "ee"] {
        let mut rows = empty_rows();
        set_cell(&mut rows, 12, 6, token);
        let map = parse_stage_map(&rows).unwrap_or_else(|_| panic!("{token}"));
        assert_eq!(map.eagle(), Some(Point { x: 96.0, y: 192.0 }), "{token}");
    }
}

#[test]
fn test_allows_missing_eagle() {
    let map = parse_stage_map(&empty_rows()).expect("map without eagle parses");
    assert_eq!(map.eagle(), None);
}

#[test]
fn test_rejects_second_eagle_token() {
    let mut rows = empty_rows();
    set_cell(&mut rows, 3, 3, "e");
    set_cell(&mut rows, 9, 9, "ee");
    assert!(matches!(
        parse_stage_map(&rows),
        Err(LoadError::EagleCount(2))
    ));
}

#[test]
fn test_reads_full_grid_geometry() {
    let mut rows = empty_rows();
    set_cell(&mut rows, 0, 0, "r");
    set_cell(&mut rows, 12, 12, "s");
    let map = parse_stage_map(&rows).expect("map parses");
    assert!(map.river_at(0, 0));
    assert!(!map.is_snow_at(8.0, 8.0));
    assert!(map.is_snow_at(200.0, 200.0));
}

#[test]
fn test_ignores_extra_map_tokens() {
    let mut rows = stage_rows("x");
    rows[0] = format!("r  {}", rows[0]);
    let map = parse_stage_map(&rows).expect("extra token ignored");
    assert!(map.river_at(0, 0));
    assert!(!map.river_at(0, 12));
}

#[test]
fn test_ignores_extra_map_rows() {
    let mut rows = stage_rows("x");
    rows.push(vec!["r"; 13].join(" "));
    let map = parse_stage_map(&rows).expect("extra row ignored");
    assert!(!map.river_at(12, 0));
}

#[test]
fn test_rejects_row_shorter_than_field() {
    let mut rows = stage_rows("x");
    rows[5] = String::from("x  x");
    assert!(matches!(parse_stage_map(&rows), Err(LoadError::MapRow(5))));
}

#[test]
fn test_pins_bot_count_bounds() {
    for accepted in ["99*basic", "0*fast", " 7 * armor "] {
        let groups = parse_stage_bots(&[accepted.to_string()])
            .unwrap_or_else(|_| panic!("{accepted} is accepted"));
        assert_eq!(groups.len(), 1);
    }
    for rejected in ["1e309*basic", "100*basic", "-1*basic", "1.5*basic"] {
        assert!(
            matches!(
                parse_stage_bots(&[rejected.to_string()]),
                Err(LoadError::BotDescriptor(_))
            ),
            "{rejected} is rejected"
        );
    }
}

#[test]
fn test_ignores_extra_bot_descriptor_parts() {
    let groups = parse_stage_bots(&[String::from("1*basic*extra")]).expect("extra parts ignored");
    assert_eq!(
        groups,
        vec![BotGroupConfig {
            tank_level: TankLevel::Basic,
            count: 1,
        }]
    );
}

#[test]
fn test_keeps_bot_group_order_and_duplicates() {
    let groups = parse_stage_bots(&[
        String::from("3*basic"),
        String::from("2*fast"),
        String::from("7*basic"),
    ])
    .expect("descriptors parse");
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].count, 3);
    assert_eq!(groups[1].tank_level, TankLevel::Fast);
    assert_eq!(groups[2].count, 7);
    assert_eq!(expand_bots(&groups).len(), 12);
}
