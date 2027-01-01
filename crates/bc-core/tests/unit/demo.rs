use super::*;

const STEP_MS: f64 = 1000.0 / 60.0;

fn run(demo: &mut FireDemo, ms: f64) {
    let mut elapsed = 0.0;
    while elapsed < ms {
        demo.step(STEP_MS);
        elapsed += STEP_MS;
    }
}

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

fn count_true(cells: &[bool]) -> usize {
    cells.iter().filter(|&&cell| cell).count()
}

#[test]
fn test_destroys_and_respawns_demo_bot() {
    let mut demo = FireDemo::new();
    let bricks_before = count_true(demo.world.terrain.brick_cells());
    let steels_before = count_true(demo.world.terrain.steel_cells());

    run(&mut demo, 2500.0);
    let players = demo
        .world
        .tanks
        .iter()
        .filter(|tank| tank.side == TankSide::Player)
        .count();
    assert_eq!(players, 2, "both demo players have spawned");
    assert!(
        demo.world
            .tanks
            .iter()
            .any(|tank| tank.side == TankSide::Bot),
        "the demo bot is present"
    );

    let mut elapsed = 0;
    while demo
        .world
        .tanks
        .iter()
        .any(|tank| tank.side == TankSide::Bot)
        && elapsed < 10_000
    {
        run(&mut demo, 100.0);
        elapsed += 100;
    }
    assert!(
        !demo
            .world
            .tanks
            .iter()
            .any(|tank| tank.side == TankSide::Bot),
        "player fire destroys the bot within 10 s"
    );
    assert!(count_true(demo.world.terrain.brick_cells()) < bricks_before);
    assert_eq!(count_true(demo.world.terrain.steel_cells()), steels_before);

    run(&mut demo, 9000.0);
    assert!(
        !demo
            .world
            .tanks
            .iter()
            .any(|tank| tank.side == TankSide::Bot),
        "the bot stays absent 9 s after destruction"
    );
    run(&mut demo, 3500.0);
    assert!(
        demo.world
            .tanks
            .iter()
            .any(|tank| tank.side == TankSide::Bot),
        "the bot is present again 3.5 s later"
    );
}

#[test]
fn test_pauses_demo_world() {
    let mut demo = FireDemo::new();
    demo.paused = true;
    run(&mut demo, 3000.0);
    assert_eq!(demo.time, 0.0);
    assert!(demo.world.tanks.is_empty());
}
