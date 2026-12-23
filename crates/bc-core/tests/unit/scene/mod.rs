use super::*;
use crate::ai::spots::N;
use crate::constants::{
    bot_spawn_interval, MAX_BOT_ON_FIELD_MULTI, MAX_BOT_ON_FIELD_SINGLE, SPAWN_HELMET_DURATION,
};
use crate::entities::flicker::FLICKER_DURATION;
use crate::entities::{Bullet, BulletInit};
use crate::session::Pilot;
use crate::systems::input::{InputState, KeyCode, PlayerControls};
use crate::systems::shovel::ShovelPhase;
use crate::types::{Input, Point, TankColor};

#[test]
fn test_scene_flickers_player_then_bots() {
    let mut scene = BattleScene::new(TerrainMap::new(), Vec::new(), 1, 1);
    assert!(scene.flickers().is_empty());
    let player = Flicker::with_speed(1, Tank::new(1, TankSide::Player, 0.0, 0.0), 1.0);
    let bot = Flicker::with_speed(2, Tank::new(2, TankSide::Bot, 0.0, 0.0), 1.0);
    scene.player_slots[0].flicker = Some(player.clone());
    scene.bot_flickers.push(bot.clone());
    assert_eq!(scene.flickers(), vec![player, bot]);
}

fn controls() -> PlayerControls {
    PlayerControls::new(
        KeyCode::new(1),
        KeyCode::new(2),
        KeyCode::new(3),
        KeyCode::new(4),
        KeyCode::new(5),
    )
}

fn player_state() -> PlayerState {
    PlayerState {
        control: controls(),
        color: TankColor::Yellow,
        spawn_pos: Point { x: 64.0, y: 192.0 },
        lives: 3,
        score: 0,
        reserved_tank_level: None,
        pilot: Pilot::Human,
        idle_time: 0.0,
        touched_this_stage: false,
    }
}

fn scene(bots: Vec<TankLevel>, player_count: usize) -> BattleScene {
    BattleScene::new(TerrainMap::new(), bots, player_count, 1)
}

#[test]
fn test_constructs_slots_and_queue() {
    let scene = scene(vec![TankLevel::Basic, TankLevel::Fast], 2);
    assert_eq!(scene.player_slots.len(), 2);
    assert_eq!(scene.remaining_bots.len(), 2);
    assert_eq!(scene.max_bots_on_field, MAX_BOT_ON_FIELD_MULTI);
    assert_eq!(scene.bot_spawn_interval, bot_spawn_interval(1, true));
    assert_eq!(scene.kill_info.len(), 2);
    assert!(scene.brains.is_empty());
    assert!(scene.intents.is_empty());
}

#[test]
fn test_single_player_cap_and_interval() {
    let scene = scene(vec![], 1);
    assert_eq!(scene.max_bots_on_field, MAX_BOT_ON_FIELD_SINGLE);
    assert_eq!(scene.bot_spawn_interval, bot_spawn_interval(1, false));
}

#[test]
fn test_initial_state() {
    let scene = scene(vec![], 1);
    assert_eq!(scene.status, StageStatus::Playing);
    assert_eq!(scene.lose_reason, None);
    assert_eq!(scene.time, 0.0);
    assert_eq!(scene.bot_spawn_timer, 0.0);
    assert_eq!(scene.spawned_bot_count, 0);
    assert_eq!(scene.bot_freeze_ticks, 0);
    assert_eq!(scene.shovel.phase(), ShovelPhase::None);
    assert!(scene.spots.is_none());
    assert!(scene.world.tanks.is_empty());
}

#[test]
fn test_start_spawns_players() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    scene.start(&mut players);
    assert_eq!(players[0].lives, 2);
    let slot = &scene.player_slots[0];
    assert!(slot.tank.is_none());
    let flicker = slot.flicker.as_ref().expect("flicker spawned");
    assert_eq!(flicker.tank.helmet_duration, SPAWN_HELMET_DURATION);
    assert_eq!(flicker.tank.direction, Direction::Up);
    assert_eq!(flicker.tank.color, TankColor::Yellow);
}

#[test]
fn test_spawn_uses_reserved_level_without_life() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    players[0].reserved_tank_level = Some(TankLevel::Power);
    scene.start(&mut players);
    assert_eq!(players[0].lives, 3);
    assert_eq!(players[0].reserved_tank_level, None);
    let flicker = scene.player_slots[0].flicker.as_ref().expect("spawned");
    assert_eq!(flicker.tank.level, TankLevel::Power);
}

#[test]
fn test_no_spawn_without_lives() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    players[0].lives = 0;
    scene.start(&mut players);
    assert!(scene.player_slots[0].flicker.is_none());
}

#[test]
fn test_reserve_tanks_stores_level() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    scene.start(&mut players);
    scene.reserve_tanks(&mut players);
    assert_eq!(players[0].reserved_tank_level, Some(TankLevel::Basic));
    assert!(scene.player_slots[0].flicker.is_none());
    assert!(scene.world.tanks.is_empty());
}

#[test]
fn test_reserve_dead_tank_reserves_nothing() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    scene.start(&mut players);
    scene.player_slots[0]
        .flicker
        .as_mut()
        .expect("spawned")
        .tank
        .alive = false;
    scene.reserve_tanks(&mut players);
    assert_eq!(players[0].reserved_tank_level, None);
}

#[test]
fn test_restricted_areas_follow_spawns() {
    let mut scene = scene(vec![TankLevel::Basic], 1);
    let mut players = vec![player_state()];
    scene.start(&mut players);
    assert_eq!(
        scene.restricted_areas(),
        vec![Rect::new(64.0, 192.0, 16.0, 16.0)]
    );
    scene.spawn_bot();
    let areas = scene.restricted_areas();
    assert_eq!(areas.len(), 2);
    assert_eq!(areas[1], Rect::new(96.0, 0.0, 16.0, 16.0));
}

#[test]
fn test_controllable_requires_placed_tank() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    scene.start(&mut players);
    assert!(!scene.controllable(0));
    scene.player_slots[0].tank = Some(1);
    assert!(scene.controllable(0));
    assert!(!scene.controllable(1));
}

#[test]
fn test_lives_in_slot_order() {
    let scene = scene(vec![], 2);
    let mut players = vec![player_state(), player_state()];
    players[1].lives = 1;
    assert_eq!(scene.lives(&players), vec![3, 1]);
}

#[test]
fn test_spot_cache_reuses_and_rebuilds() {
    let mut scene = scene(vec![], 1);
    scene.world.terrain.set_brick(0, 0, true);
    assert!(!scene.spots()[N + 1].can_pass);

    scene.world.terrain.set_brick(4, 4, true);
    assert!(scene.spots()[3 * N + 3].can_pass);

    scene.world.terrain.remove_bricks(&[0]);
    assert!(!scene.spots()[3 * N + 3].can_pass);
}

#[test]
fn test_first_bot_spawns_on_first_step() {
    let mut scene = scene(vec![TankLevel::Basic], 1);
    scene.update_bot_spawn(16.0);
    assert_eq!(scene.bot_flickers.len(), 1);
    assert_eq!(scene.bot_spawn_timer, scene.bot_spawn_interval);
    assert_eq!(scene.next_bot_spawn_index, 1);
    assert_eq!(scene.remaining_bot_count(), 0);
}

#[test]
fn test_timer_blocks_the_next_spawn() {
    let mut scene = scene(vec![TankLevel::Basic, TankLevel::Basic], 1);
    scene.update_bot_spawn(16.0);
    scene.update_bot_spawn(16.0);
    assert_eq!(scene.bot_flickers.len(), 1);
    assert!(scene.bot_spawn_timer < scene.bot_spawn_interval);
}

#[test]
fn test_cap_counts_flickers_and_dying_timers() {
    let mut scene = scene(vec![TankLevel::Basic; 10], 1);
    for _ in 0..3 {
        scene.bot_spawn_timer = 0.0;
        scene.update_bot_spawn(16.0);
    }
    assert_eq!(scene.bot_flickers.len(), 3);
    scene.dying_bot_timers.push(100.0);
    scene.bot_spawn_timer = 0.0;
    scene.update_bot_spawn(16.0);
    assert_eq!(scene.bot_flickers.len(), 3);
}

#[test]
fn test_spawn_x_rotates() {
    let mut scene = scene(vec![TankLevel::Basic; 3], 1);
    scene.spawn_bot();
    scene.spawn_bot();
    scene.spawn_bot();
    let xs: Vec<f64> = scene
        .bot_flickers
        .iter()
        .map(|flicker| flicker.tank.x)
        .collect();
    assert_eq!(xs, vec![96.0, 192.0, 0.0]);
    assert_eq!(scene.next_bot_spawn_index, 0);
}

#[test]
fn test_power_up_carrier_clears_field() {
    let mut scene = scene(vec![TankLevel::Basic; 4], 1);
    scene.spawn_bot();
    scene.spawn_bot();
    scene.spawn_bot();
    scene
        .world
        .spawn_power_up(crate::types::PowerUpName::Star, 8.0, 8.0);
    scene.spawn_bot();
    assert!(scene.world.power_ups.is_empty());
    assert!(scene.bot_flickers[3].tank.with_power_up);
    assert!(!scene.bot_flickers[0].tank.with_power_up);
}

#[test]
fn test_armor_bot_has_four_hp() {
    let mut scene = scene(vec![TankLevel::Armor], 1);
    scene.spawn_bot();
    assert_eq!(scene.bot_flickers[0].tank.hp, 4);
    assert_eq!(scene.bot_flickers[0].tank.level, TankLevel::Armor);
}

#[test]
fn test_bot_flicker_uses_bot_speed() {
    let mut scene = scene(vec![TankLevel::Basic], 1);
    scene.spawn_bot();
    assert_eq!(
        scene.bot_flickers[0].speed(),
        speed_for_duration(BOT_FLICKER_DURATION)
    );
}

#[test]
fn test_bot_flicker_speed_matches_duration() {
    let speed = speed_for_duration(BOT_FLICKER_DURATION);
    let mut flicker = Flicker::with_speed(1, Tank::new(1, TankSide::Bot, 0.0, 0.0), speed);
    flicker.advance(BOT_FLICKER_DURATION + 1.0);
    assert!(flicker.done);
}

#[derive(Default)]
struct RecordingAudio {
    sounds: Vec<SoundName>,
}

impl AudioPort for RecordingAudio {
    fn play(&mut self, name: SoundName) {
        self.sounds.push(name);
    }
}

#[test]
fn test_add_score_and_life_bonus() {
    let scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    scene.add_score(&mut players, 0, 500);
    assert_eq!(players[0].score, 500);
    assert_eq!(players[0].lives, 3);
    scene.add_score(&mut players, 0, 9_500);
    assert_eq!(players[0].score, 10_000);
    assert_eq!(players[0].lives, 4);
    scene.add_score(&mut players, 0, 20_000);
    assert_eq!(players[0].score, 30_000);
    assert_eq!(players[0].lives, 6);
}

#[test]
fn test_count_kill_per_slot_and_level() {
    let mut scene = scene(vec![], 2);
    scene.count_kill(0, TankLevel::Basic);
    scene.count_kill(0, TankLevel::Basic);
    scene.count_kill(1, TankLevel::Armor);
    assert_eq!(scene.kill_info[0].basic, 2);
    assert_eq!(scene.kill_info[0].armor, 0);
    assert_eq!(scene.kill_info[1].armor, 1);
}

#[test]
fn test_player_slot_of_tank() {
    let mut scene = scene(vec![], 2);
    assert_eq!(scene.player_slot_of_tank(5), None);
    scene.player_slots[1].tank = Some(5);
    assert_eq!(scene.player_slot_of_tank(5), Some(1));
}

#[test]
fn test_kill_bot_credits_shooter() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let shooter = scene.world.spawn_tank(TankSide::Player, 0.0, 0.0);
    scene.player_slots[0].tank = Some(shooter);
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    scene.world.tanks[1].level = TankLevel::Fast;
    let mut audio = RecordingAudio::default();

    scene.kill_bot(bot, shooter, &mut players, &mut audio);

    assert!(!scene.world.tanks[1].alive);
    assert_eq!(players[0].score, 200);
    assert_eq!(scene.kill_info[0].fast, 1);
    assert_eq!(scene.world.score_popups.len(), 1);
    assert_eq!(scene.world.score_popups[0].score, 200);
    assert_eq!(scene.world.score_popups[0].delay(), BIG_EXPLOSION_DURATION);
    assert_eq!(scene.world.explosions.len(), 1);
    assert_eq!(scene.world.explosions[0].kind, ExplosionKind::Big);
    assert_eq!(
        scene.dying_bot_timers,
        vec![BIG_EXPLOSION_DURATION + SCORE_POPUP_DURATION]
    );
    assert_eq!(audio.sounds, vec![SoundName::Explosion1]);
}

#[test]
fn test_kill_bot_without_shooter_keeps_score() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    let mut audio = RecordingAudio::default();

    scene.kill_bot(bot, 999, &mut players, &mut audio);

    assert_eq!(players[0].score, 0);
    assert_eq!(scene.kill_info[0].basic, 0);
    assert_eq!(scene.world.score_popups.len(), 1);
    assert_eq!(scene.dying_bot_timers.len(), 1);
}

#[test]
fn test_kill_player_arms_respawn() {
    let mut scene = scene(vec![], 1);
    let tank = scene.world.spawn_tank(TankSide::Player, 100.0, 100.0);
    scene.player_slots[0].tank = Some(tank);
    let mut audio = RecordingAudio::default();

    scene.kill_player(0, &mut audio);

    assert!(scene.player_slots[0].tank.is_none());
    assert_eq!(scene.player_slots[0].respawn_timer, BIG_EXPLOSION_DURATION);
    assert!(!scene.world.tanks[0].alive);
    assert_eq!(scene.world.explosions.len(), 1);
    assert_eq!(audio.sounds, vec![SoundName::Explosion1]);
}

#[test]
fn test_kill_player_without_tank_does_nothing() {
    let mut scene = scene(vec![], 1);
    let mut audio = RecordingAudio::default();
    scene.kill_player(0, &mut audio);
    assert!(scene.world.explosions.is_empty());
    assert!(audio.sounds.is_empty());
    assert_eq!(scene.player_slots[0].respawn_timer, 0.0);
}

#[test]
fn test_update_dying_bots() {
    let mut scene = scene(vec![], 1);
    scene.dying_bot_timers = vec![100.0, 50.0, 10.0];
    scene.update_dying_bots(20.0);
    assert_eq!(scene.dying_bot_timers, vec![80.0, 30.0]);
    scene.update_dying_bots(40.0);
    assert_eq!(scene.dying_bot_timers, vec![40.0]);
}

struct MockBrain;

impl TankController for MockBrain {
    fn movement(
        &mut self,
        _tank: &Tank,
        _context: &mut AIContext<'_>,
        _delta: f64,
    ) -> Option<crate::types::Input> {
        None
    }

    fn fire(&mut self, _tank: &Tank, _context: &mut AIContext<'_>, _delta: f64) -> bool {
        false
    }
}

#[test]
fn test_cleanup_tanks_removes_dead_entries() {
    let mut scene = scene(vec![], 1);
    let first = scene.world.spawn_tank(TankSide::Player, 0.0, 0.0);
    let dead = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    let third = scene.world.spawn_tank(TankSide::Bot, 200.0, 0.0);
    scene.world.tanks[1].alive = false;
    scene.brains.insert(dead, Box::new(MockBrain));
    scene.intents.insert(
        dead,
        TankIntent {
            movement: None,
            fire: false,
        },
    );
    scene.cleanup_tanks();
    let ids: Vec<u64> = scene.world.tanks.iter().map(|tank| tank.id).collect();
    assert_eq!(ids, vec![first, third]);
    assert!(scene.brains.is_empty());
    assert!(scene.intents.is_empty());
}

#[test]
fn test_ai_context_reports_slots_and_time() {
    let mut scene = scene(vec![], 2);
    scene.player_slots[0].tank = Some(7);
    scene.time = 123.0;
    let mut players = vec![player_state(), player_state()];
    players[1].pilot = Pilot::Autopilot;
    let mut rng = SeededRng::new(1);
    let context = scene.ai_context(&players, &mut rng);
    assert_eq!(context.players, vec![Some(7), None]);
    assert_eq!(context.pilots, vec![Pilot::Human, Pilot::Autopilot]);
    assert_eq!(context.time, 123.0);
    assert_eq!(context.stage_number, 1);
    assert_eq!(context.spots.len(), N * N);
    assert!(context.restricted_areas.is_empty());
}

#[test]
fn test_ai_context_shares_random_stream() {
    let mut scene = scene(vec![], 1);
    let players = vec![player_state()];
    let mut rng = SeededRng::new(5);
    let expected = SeededRng::new(5).next_f64();
    let context = scene.ai_context(&players, &mut rng);
    assert_eq!(context.random.next_f64(), expected);
}

#[test]
fn test_upgrade_table() {
    assert_eq!(upgraded_level(TankLevel::Basic), TankLevel::Fast);
    assert_eq!(upgraded_level(TankLevel::Fast), TankLevel::Power);
    assert_eq!(upgraded_level(TankLevel::Power), TankLevel::Armor);
    assert_eq!(upgraded_level(TankLevel::Armor), TankLevel::Armor);
}

fn place_tank(scene: &mut BattleScene, slot: usize, level: TankLevel) -> u64 {
    let id = scene.world.spawn_tank(TankSide::Player, 100.0, 100.0);
    if let Some(tank) = scene.world.tanks.iter_mut().find(|tank| tank.id == id) {
        tank.level = level;
    }
    scene.player_slots[slot].tank = Some(id);
    id
}

fn place_power_up(scene: &mut BattleScene, name: PowerUpName) -> u64 {
    scene.world.spawn_power_up(name, 96.0, 96.0)
}

#[test]
fn test_pickup_star_upgrades_and_scores() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let tank = place_tank(&mut scene, 0, TankLevel::Basic);
    place_power_up(&mut scene, PowerUpName::Star);
    let mut audio = RecordingAudio::default();

    scene.handle_pickups(&mut players, &mut audio);

    let level = scene
        .world
        .tanks
        .iter()
        .find(|candidate| candidate.id == tank)
        .map(|candidate| candidate.level);
    assert_eq!(level, Some(TankLevel::Fast));
    assert_eq!(players[0].score, POWER_UP_SCORE);
    assert_eq!(audio.sounds, vec![SoundName::PowerupPick]);
    assert_eq!(scene.world.score_popups.len(), 1);
    assert_eq!(scene.world.score_popups[0].delay(), 0.0);
    assert!(scene.world.power_ups[0].dead);
}

#[test]
fn test_pickup_star_on_armor_scores_five_thousand() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let tank = place_tank(&mut scene, 0, TankLevel::Armor);
    place_power_up(&mut scene, PowerUpName::Star);
    let mut audio = RecordingAudio::default();

    scene.handle_pickups(&mut players, &mut audio);

    assert_eq!(players[0].score, POWER_UP_SCORE + STAR_ARMOR_SCORE);
    let level = scene
        .world
        .tanks
        .iter()
        .find(|candidate| candidate.id == tank)
        .map(|candidate| candidate.level);
    assert_eq!(level, Some(TankLevel::Armor));
}

#[test]
fn test_pickup_tank_adds_life() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    place_tank(&mut scene, 0, TankLevel::Basic);
    place_power_up(&mut scene, PowerUpName::Tank);
    let mut audio = RecordingAudio::default();

    scene.handle_pickups(&mut players, &mut audio);

    assert_eq!(players[0].lives, 4);
}

#[test]
fn test_pickup_grenade_kills_bots() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    place_tank(&mut scene, 0, TankLevel::Basic);
    scene.world.spawn_tank(TankSide::Bot, 10.0, 10.0);
    scene.world.spawn_tank(TankSide::Bot, 50.0, 50.0);
    scene.world.tanks[2].level = TankLevel::Power;
    place_power_up(&mut scene, PowerUpName::Grenade);
    let mut audio = RecordingAudio::default();

    scene.handle_pickups(&mut players, &mut audio);

    assert!(scene
        .world
        .tanks
        .iter()
        .filter(|tank| tank.side == TankSide::Bot)
        .all(|tank| !tank.alive));
    assert_eq!(scene.kill_info[0].basic, 1);
    assert_eq!(scene.kill_info[0].power, 1);
    assert_eq!(scene.world.explosions.len(), 2);
    assert_eq!(scene.dying_bot_timers.len(), 2);
    assert_eq!(
        audio.sounds,
        vec![SoundName::PowerupPick, SoundName::Explosion1]
    );
    assert_eq!(players[0].score, POWER_UP_SCORE);
    assert_eq!(scene.world.score_popups.len(), 1);
}

#[test]
fn test_pickup_timer_sets_freeze() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    place_tank(&mut scene, 0, TankLevel::Basic);
    place_power_up(&mut scene, PowerUpName::Timer);
    let mut audio = RecordingAudio::default();
    scene.handle_pickups(&mut players, &mut audio);
    assert_eq!(scene.bot_freeze_ticks, TIMER_FREEZE_TICKS);
}

#[test]
fn test_pickup_helmet_replaces_duration() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let tank = place_tank(&mut scene, 0, TankLevel::Basic);
    if let Some(placed) = scene.world.tanks.iter_mut().find(|t| t.id == tank) {
        placed.helmet_duration = 100.0;
    }
    place_power_up(&mut scene, PowerUpName::Helmet);
    let mut audio = RecordingAudio::default();
    scene.handle_pickups(&mut players, &mut audio);
    let helmet = scene
        .world
        .tanks
        .iter()
        .find(|t| t.id == tank)
        .map(|t| t.helmet_duration);
    assert_eq!(helmet, Some(crate::constants::HELMET_POWERUP_DURATION));
}

#[test]
fn test_pickup_shovel_starts_sequence() {
    let mut scene = scene(vec![], 1);
    scene
        .world
        .terrain
        .set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    let mut players = vec![player_state()];
    place_tank(&mut scene, 0, TankLevel::Basic);
    place_power_up(&mut scene, PowerUpName::Shovel);
    let mut audio = RecordingAudio::default();
    scene.handle_pickups(&mut players, &mut audio);
    assert_eq!(scene.shovel.phase(), ShovelPhase::Steel);
}

#[test]
fn test_pickup_first_slot_wins() {
    let mut scene = scene(vec![], 2);
    let mut players = vec![player_state(), player_state()];
    place_tank(&mut scene, 0, TankLevel::Basic);
    place_tank(&mut scene, 1, TankLevel::Basic);
    place_power_up(&mut scene, PowerUpName::Tank);
    let mut audio = RecordingAudio::default();
    scene.handle_pickups(&mut players, &mut audio);
    assert_eq!(players[0].lives, 4);
    assert_eq!(players[1].lives, 3);
}

#[test]
fn test_pickup_skips_dead_powerup() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    place_tank(&mut scene, 0, TankLevel::Basic);
    place_power_up(&mut scene, PowerUpName::Tank);
    scene.world.power_ups[0].dead = true;
    let mut audio = RecordingAudio::default();
    scene.handle_pickups(&mut players, &mut audio);
    assert_eq!(players[0].lives, 3);
    assert!(audio.sounds.is_empty());
}

#[test]
fn test_judge_eagle_loss_has_priority() {
    let mut scene = scene(vec![], 1);
    scene.world.terrain.destroy_eagle();
    scene.judge(&[player_state()]);
    assert_eq!(scene.status, StageStatus::Lost);
    assert_eq!(scene.lose_reason, Some(LoseReason::Eagle));
}

#[test]
fn test_judge_all_players_out() {
    let mut scene = scene(vec![TankLevel::Basic], 1);
    let mut players = vec![player_state()];
    players[0].lives = 0;
    scene.judge(&players);
    assert_eq!(scene.status, StageStatus::Lost);
    assert_eq!(scene.lose_reason, Some(LoseReason::Dead));
}

#[test]
fn test_judge_respawn_timer_keeps_playing() {
    let mut scene = scene(vec![TankLevel::Basic], 1);
    let mut players = vec![player_state()];
    players[0].lives = 0;
    scene.player_slots[0].respawn_timer = 100.0;
    scene.judge(&players);
    assert_eq!(scene.status, StageStatus::Playing);
}

#[test]
fn test_judge_wins_on_empty_field() {
    let mut scene = scene(vec![], 1);
    scene.judge(&[player_state()]);
    assert_eq!(scene.status, StageStatus::Won);
    assert_eq!(scene.lose_reason, None);
}

#[test]
fn test_judge_win_ignores_powerups() {
    let mut scene = scene(vec![], 1);
    scene.world.spawn_power_up(PowerUpName::Star, 8.0, 8.0);
    scene.judge(&[player_state()]);
    assert_eq!(scene.status, StageStatus::Won);
}

#[test]
fn test_judge_keeps_decided_status() {
    let mut scene = scene(vec![TankLevel::Basic], 1);
    scene.status = StageStatus::Won;
    scene.judge(&[player_state()]);
    assert_eq!(scene.status, StageStatus::Won);
    assert_eq!(scene.lose_reason, None);
}

#[test]
fn test_judge_without_players_can_win() {
    let mut scene = scene(vec![], 0);
    scene.judge(&[]);
    assert_eq!(scene.status, StageStatus::Won);
}

struct EdgeInput {
    fire: bool,
    direction: Option<KeyCode>,
}

impl InputState for EdgeInput {
    fn last_pressed(&self, codes: &[KeyCode]) -> Option<KeyCode> {
        self.direction.filter(|code| codes.contains(code))
    }

    fn consume_fire(&self, _code: KeyCode) -> bool {
        self.fire
    }

    fn fire_pressed(&self, _controls: &PlayerControls) -> bool {
        self.fire
    }

    fn touched(&self, _controls: &PlayerControls) -> bool {
        false
    }

    fn held(&self, _controls: &PlayerControls) -> bool {
        false
    }

    fn end_tick(&mut self) {}
}

#[test]
fn test_lender_requires_out_of_tanks_player() {
    let scene = scene(vec![], 2);
    let players = vec![player_state(), player_state()];
    assert_eq!(scene.lender_of(0, &players), None);

    let mut out = vec![player_state(), player_state()];
    out[0].lives = 0;
    assert_eq!(scene.lender_of(0, &out), Some(1));
    assert_eq!(scene.can_borrow_life(&out), vec![true, false]);
}

#[test]
fn test_lender_ignores_placed_tank_and_flicker() {
    let mut scene = scene(vec![], 2);
    let mut players = vec![player_state(), player_state()];
    players[0].lives = 0;
    scene.player_slots[0].tank = Some(1);
    assert_eq!(scene.lender_of(0, &players), None);

    scene.player_slots[0].tank = None;
    scene.player_slots[0].flicker = Some(Flicker::new(1, Tank::new(1, TankSide::Player, 0.0, 0.0)));
    assert_eq!(scene.lender_of(0, &players), None);
}

#[test]
fn test_single_player_has_no_lender() {
    let scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    players[0].lives = 0;
    assert_eq!(scene.lender_of(0, &players), None);
    assert_eq!(scene.can_borrow_life(&players), vec![false]);
}

#[test]
fn test_borrow_lives_moves_and_spends() {
    let mut scene = scene(vec![], 2);
    let mut players = vec![player_state(), player_state()];
    players[0].lives = 0;
    let input = EdgeInput {
        fire: true,
        direction: None,
    };
    scene.borrow_lives(&input, &mut players);
    assert_eq!(players[1].lives, 2);
    assert_eq!(players[0].lives, 0);
    assert!(scene.player_slots[0].flicker.is_some());
}

#[test]
fn test_borrow_requires_fire_edge() {
    let mut scene = scene(vec![], 2);
    let mut players = vec![player_state(), player_state()];
    players[0].lives = 0;
    let input = EdgeInput {
        fire: false,
        direction: None,
    };
    scene.borrow_lives(&input, &mut players);
    assert_eq!(players[1].lives, 3);
    assert!(scene.player_slots[0].flicker.is_none());
}

#[test]
fn test_borrow_without_lender_does_nothing() {
    let mut scene = scene(vec![], 2);
    let mut players = vec![player_state(), player_state()];
    players[0].lives = 0;
    players[1].lives = 0;
    let input = EdgeInput {
        fire: true,
        direction: None,
    };
    scene.borrow_lives(&input, &mut players);
    assert_eq!(players[1].lives, 0);
    assert!(scene.player_slots[0].flicker.is_none());
}

const UP: KeyCode = KeyCode::new(1);

fn placed_player(scene: &mut BattleScene) -> u64 {
    let tank = scene.world.spawn_tank(TankSide::Player, 64.0, 64.0);
    scene.player_slots[0].tank = Some(tank);
    tank
}

struct FixedBrain {
    movement: Option<Input>,
    fire: bool,
}

impl TankController for FixedBrain {
    fn movement(
        &mut self,
        _tank: &Tank,
        _context: &mut AIContext<'_>,
        _delta: f64,
    ) -> Option<Input> {
        self.movement
    }

    fn fire(&mut self, _tank: &Tank, _context: &mut AIContext<'_>, _delta: f64) -> bool {
        self.fire
    }
}

#[test]
fn test_update_flickers_places_player() {
    let mut scene = scene(vec![], 1);
    scene.player_slots[0].flicker =
        Some(Flicker::new(1, Tank::new(9, TankSide::Player, 64.0, 192.0)));
    scene.update_flickers(FLICKER_DURATION + 1.0);
    assert!(scene.player_slots[0].flicker.is_none());
    assert_eq!(scene.player_slots[0].tank, Some(9));
    assert_eq!(scene.world.tanks.len(), 1);
}

#[test]
fn test_update_flickers_places_bots_and_compacts() {
    let mut scene = scene(vec![], 1);
    scene
        .bot_flickers
        .push(Flicker::new(1, Tank::new(10, TankSide::Bot, 96.0, 0.0)));
    scene
        .bot_flickers
        .push(Flicker::new(2, Tank::new(11, TankSide::Bot, 192.0, 0.0)));
    scene.bot_flickers[0].advance(FLICKER_DURATION);
    scene.update_flickers(0.0);
    assert_eq!(scene.bot_flickers.len(), 1);
    assert_eq!(scene.bot_flickers[0].tank.id, 11);
    assert_eq!(scene.world.tanks.len(), 1);
    assert_eq!(scene.world.tanks[0].id, 10);
    assert!(scene.brains.contains_key(&10));
    assert!(!scene.brains.contains_key(&11));
}

#[test]
fn test_step_advances_time() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    let input = EdgeInput {
        fire: false,
        direction: None,
    };
    scene.step(16.0, &input, &mut players, &mut rng, &mut audio);
    assert_eq!(scene.time, 16.0);
}

#[test]
fn test_drive_moves_and_fires() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let tank_id = placed_player(&mut scene);
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    let input = EdgeInput {
        fire: true,
        direction: Some(UP),
    };
    scene.step(16.0, &input, &mut players, &mut rng, &mut audio);
    let tank = scene
        .world
        .tanks
        .iter()
        .find(|tank| tank.id == tank_id)
        .expect("tank exists");
    assert!(tank.y < 64.0);
    assert_eq!(scene.world.bullets.len(), 1);
    assert_eq!(
        scene.intents.get(&tank_id),
        Some(&TankIntent {
            movement: Some(Input::Forward { max_distance: None }),
            fire: true,
        })
    );
}

#[test]
fn test_frozen_bot_is_skipped() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    scene.brains.insert(
        bot,
        Box::new(FixedBrain {
            movement: Some(Input::Turn {
                direction: Direction::Left,
            }),
            fire: true,
        }),
    );
    scene.intents.insert(
        bot,
        TankIntent {
            movement: None,
            fire: false,
        },
    );
    scene.bot_freeze_ticks = 1;
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    let input = EdgeInput {
        fire: false,
        direction: None,
    };
    scene.step(16.0, &input, &mut players, &mut rng, &mut audio);
    assert_eq!(scene.world.tanks[0].direction, Direction::Up);
    assert!(!scene.intents.contains_key(&bot));
    assert!(scene.world.bullets.is_empty());
}

#[test]
fn test_unfrozen_bot_is_driven() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    scene.brains.insert(
        bot,
        Box::new(FixedBrain {
            movement: Some(Input::Turn {
                direction: Direction::Left,
            }),
            fire: true,
        }),
    );
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    let input = EdgeInput {
        fire: false,
        direction: None,
    };
    scene.step(16.0, &input, &mut players, &mut rng, &mut audio);
    assert_eq!(scene.world.tanks[0].direction, Direction::Left);
    assert_eq!(scene.world.bullets.len(), 1);
}

#[test]
fn test_autopilot_creates_and_reuses_brain() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    players[0].pilot = Pilot::Autopilot;
    place_tank(&mut scene, 0, TankLevel::Basic);
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    let input = EdgeInput {
        fire: false,
        direction: None,
    };
    scene.step(16.0, &input, &mut players, &mut rng, &mut audio);
    let first = format!(
        "{:p}",
        scene.player_slots[0]
            .brain
            .as_ref()
            .map(|brain| &**brain as *const dyn TankController)
            .expect("autopilot brain is created")
    );
    scene.step(16.0, &input, &mut players, &mut rng, &mut audio);
    let second = format!(
        "{:p}",
        scene.player_slots[0]
            .brain
            .as_ref()
            .map(|brain| &**brain as *const dyn TankController)
            .expect("autopilot brain is kept")
    );
    assert_eq!(first, second);
    players[0].pilot = Pilot::Human;
    scene.step(16.0, &input, &mut players, &mut rng, &mut audio);
    assert!(scene.player_slots[0].brain.is_none());
}

#[test]
fn test_freeze_counter_decrements_on_boundary() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    scene.bot_freeze_ticks = 1;
    scene.time = TIMER_FREEZE_TICK_MS - 1.0;
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    let input = EdgeInput {
        fire: false,
        direction: None,
    };
    scene.step(2.0, &input, &mut players, &mut rng, &mut audio);
    assert_eq!(scene.bot_freeze_ticks, 0);
}

#[test]
fn test_step_resolves_tank_hit() {
    let mut scene = scene(vec![TankLevel::Basic], 1);
    let mut players = vec![player_state()];
    let shooter = placed_player(&mut scene);
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    scene.world.tanks[1].hp = 1;
    scene.world.tanks[1].direction = Direction::Up;
    scene.world.bullets.push(Bullet::new(
        1,
        BulletInit {
            side: TankSide::Player,
            tank_id: shooter,
            direction: Direction::Up,
            speed: 0.12,
            power: 1,
            x: 104.0,
            y: 108.0,
        },
    ));
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    let input = EdgeInput {
        fire: false,
        direction: None,
    };
    scene.step(16.0, &input, &mut players, &mut rng, &mut audio);
    assert!(scene.world.tanks.iter().all(|tank| tank.id != bot));
    assert_eq!(players[0].score, 100);
}

#[test]
fn test_spawn_power_up_uses_valid_position() {
    let mut scene = scene(vec![], 1);
    scene.world.terrain.set_brick(1, 1, true);
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    scene.spawn_power_up(&mut rng, &mut audio);
    assert_eq!(scene.world.power_ups.len(), 1);
    let positions = valid_power_up_positions(&scene.world.terrain);
    let power_up = &scene.world.power_ups[0];
    assert!(positions.contains(&Point {
        x: power_up.x,
        y: power_up.y
    }));
    assert_eq!(audio.sounds, vec![SoundName::PowerupAppear]);
}

#[test]
fn test_spawn_power_up_fallback_is_half_block() {
    let mut scene = scene(vec![], 1);
    let mut rng = SeededRng::new(3);
    let mut audio = RecordingAudio::default();
    scene.spawn_power_up(&mut rng, &mut audio);
    let power_up = &scene.world.power_ups[0];
    assert_eq!(power_up.x % 8.0, 0.0);
    assert_eq!(power_up.y % 8.0, 0.0);
    assert!((0.0..=192.0).contains(&power_up.x));
    assert!((0.0..=192.0).contains(&power_up.y));
}

#[test]
fn test_spawn_power_up_consumes_expected_draws() {
    let mut scene = scene(vec![], 1);
    let mut rng = SeededRng::new(1);
    let mut manual = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    manual.next_f64();
    manual.next_f64();
    manual.next_f64();
    scene.spawn_power_up(&mut rng, &mut audio);
    assert_eq!(rng.next_f64(), manual.next_f64());
}

fn player_hit(tank_id: u64, side: TankSide, shooter_id: u64) -> TankHit {
    TankHit {
        bullet_id: 1,
        tank_id,
        side,
        shooter_id,
    }
}

#[test]
fn test_apply_hit_drops_carried_power_up() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    scene.world.tanks[0].with_power_up = true;
    scene.world.tanks[0].hp = 2;
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    scene.apply_hit(
        player_hit(bot, TankSide::Player, 99),
        &mut players,
        &mut rng,
        &mut audio,
    );
    assert!(!scene.world.tanks[0].with_power_up);
    assert_eq!(scene.world.tanks[0].hp, 1);
    assert!(scene.world.tanks[0].alive);
    assert_eq!(scene.world.power_ups.len(), 1);
}

#[test]
fn test_apply_hit_without_carrier_keeps_field_clear() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    scene.world.tanks[0].hp = 2;
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    scene.apply_hit(
        player_hit(bot, TankSide::Player, 99),
        &mut players,
        &mut rng,
        &mut audio,
    );
    assert_eq!(scene.world.tanks[0].hp, 1);
    assert!(scene.world.power_ups.is_empty());
}

#[test]
fn test_apply_hit_destroys_armor_after_four_hits() {
    let mut scene = scene(vec![TankLevel::Basic], 1);
    let mut players = vec![player_state()];
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    scene.world.tanks[0].hp = 4;
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    for _ in 0..3 {
        scene.apply_hit(
            player_hit(bot, TankSide::Player, 99),
            &mut players,
            &mut rng,
            &mut audio,
        );
    }
    assert!(scene.world.tanks[0].alive);
    assert_eq!(scene.world.tanks[0].hp, 1);
    scene.apply_hit(
        player_hit(bot, TankSide::Player, 99),
        &mut players,
        &mut rng,
        &mut audio,
    );
    assert!(!scene.world.tanks[0].alive);
    assert_eq!(scene.world.score_popups.len(), 1);
}

#[test]
fn test_apply_hit_friendly_fire_freezes() {
    let mut scene = scene(vec![], 2);
    let mut players = vec![player_state(), player_state()];
    let target = scene.world.spawn_tank(TankSide::Player, 100.0, 100.0);
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    scene.apply_hit(
        player_hit(target, TankSide::Player, 99),
        &mut players,
        &mut rng,
        &mut audio,
    );
    assert_eq!(scene.world.tanks[0].frozen_timeout, FREEZE_DURATION);
    assert_eq!(scene.world.tanks[0].hp, 1);
}

#[test]
fn test_apply_hit_bot_bullet_kills_player() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let target = scene.world.spawn_tank(TankSide::Player, 100.0, 100.0);
    scene.player_slots[0].tank = Some(target);
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    scene.apply_hit(
        player_hit(target, TankSide::Bot, 2),
        &mut players,
        &mut rng,
        &mut audio,
    );
    assert!(scene.player_slots[0].tank.is_none());
    assert_eq!(scene.player_slots[0].respawn_timer, BIG_EXPLOSION_DURATION);
}

#[test]
fn test_apply_hit_ignores_dead_target() {
    let mut scene = scene(vec![], 1);
    let mut players = vec![player_state()];
    let bot = scene.world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    scene.world.tanks[0].alive = false;
    scene.world.tanks[0].hp = 3;
    scene.world.tanks[0].with_power_up = true;
    let mut rng = SeededRng::new(1);
    let mut audio = RecordingAudio::default();
    scene.apply_hit(
        player_hit(bot, TankSide::Player, 99),
        &mut players,
        &mut rng,
        &mut audio,
    );
    assert_eq!(scene.world.tanks[0].hp, 3);
    assert!(scene.world.power_ups.is_empty());
}
