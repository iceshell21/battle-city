use super::*;

#[test]
fn test_demo_starts_with_spawn_flickers() {
    let demo = FireDemo::new();
    assert_eq!(demo.world.flickers.len(), 3);
    assert!(demo.world.tanks.is_empty());
    assert_eq!(demo.time, 0.0);
    assert!(!demo.paused);
    assert!(demo.shooters.is_empty());
    assert_eq!(demo.bot_respawn_timer, None);
}

#[test]
fn test_demo_map_contents() {
    let demo = FireDemo::new();
    let terrain = &demo.world.terrain;
    let mut steel = Vec::new();
    terrain.for_each_steel(|x, y, _| steel.push((x, y)));
    assert!(
        steel
            .iter()
            .any(|(x, y)| (96.0..112.0).contains(x) && *y == 0.0),
        "the steel wall"
    );
    let mut river = Vec::new();
    terrain.for_each_river(|x, y, _| river.push((x, y)));
    assert!(river.contains(&(16.0, 48.0)));
    let mut forest = Vec::new();
    terrain.for_each_forest(|x, y, _| forest.push((x, y)));
    assert!(forest.contains(&(32.0, 48.0)));
    assert!(terrain.is_snow_at(48.0, 48.0));
    let mut brick = Vec::new();
    terrain.for_each_brick(|x, y, _| brick.push((x, y)));
    assert!(brick.contains(&(64.0, 48.0)));
    assert_eq!(
        terrain.eagle(),
        Some(Point {
            x: 12.0 * BLOCK_SIZE,
            y: 12.0 * BLOCK_SIZE
        })
    );
}

#[test]
fn test_demo_slows_time() {
    let mut demo = FireDemo::new();
    demo.step(500.0);
    assert!((demo.time - 100.0).abs() < 1e-9);
}

#[test]
fn test_demo_paused_does_not_advance() {
    let mut demo = FireDemo::new();
    demo.paused = true;
    demo.step(1000.0);
    assert_eq!(demo.time, 0.0);
    demo.toggle_pause();
    assert!(!demo.paused);
    demo.step(500.0);
    assert!(demo.time > 0.0);
}

#[test]
fn test_demo_promotes_flickers_and_shooters() {
    let mut demo = FireDemo::new();
    demo.step(1600.0);
    assert_eq!(demo.world.tanks.len(), 2, "both players spawned");
    assert_eq!(demo.shooters.len(), 2);
    assert_eq!(demo.world.flickers.len(), 1, "the bot is still spawning");
    demo.step(1000.0);
    assert_eq!(demo.world.tanks.len(), 3, "the bot spawned too");
    assert_eq!(demo.world.flickers.len(), 0);
}

#[test]
fn test_demo_fires_on_real_time() {
    let mut demo = FireDemo::new();
    demo.step(1600.0);
    demo.step(1000.0);
    demo.step(16.0);
    assert!(
        !demo.world.bullets.is_empty(),
        "spawned players fire at once"
    );
    demo.world.bullets.clear();
    demo.shooters[0].timer = 2900.0;
    demo.shooters[0].pending = false;
    demo.step(200.0);
    assert!(
        (demo.shooters[0].timer - 100.0).abs() < 1e-9,
        "the fire interval is real time, independent of the slowdown"
    );
}

#[test]
fn test_demo_bot_respawn_timer() {
    let mut demo = FireDemo::new();
    let flickers = demo.world.flickers.len();
    demo.bot_respawn_timer = Some(10.0);
    demo.step(20.0);
    assert_eq!(demo.bot_respawn_timer, None);
    assert_eq!(demo.world.flickers.len(), flickers + 1);
}
