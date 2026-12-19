//! Battle scene of one stage: world, spawns and per-player slots.

use std::collections::{BTreeMap, VecDeque};

use crate::ai::bot_brain::BotBrain;
use crate::ai::context::{AIContext, SceneWorld};
use crate::ai::controller::{TankController, TankIntent};
use crate::ai::spots::{build_spots, Spot};
use crate::ai::teammate_brain::TeammateBrain;
use crate::constants::{
    bot_spawn_interval, kill_score, BLOCK_SIZE, BOT_FLICKER_DURATION, BOT_SPAWN_X, FREEZE_DURATION,
    LIFE_BONUS_SCORE, MAX_BOT_ON_FIELD_MULTI, MAX_BOT_ON_FIELD_SINGLE, POWER_UP_BOT_INDICES,
    POWER_UP_SCORE, SCORE_POPUP_DURATION, SPAWN_HELMET_DURATION, STAR_ARMOR_SCORE,
    TIMER_FREEZE_TICKS, TIMER_FREEZE_TICK_MS,
};
use crate::entities::explosion::BIG_EXPLOSION_DURATION;
use crate::entities::flicker::speed_for_duration;
use crate::entities::{ExplosionKind, Flicker, Tank};
use crate::map::TerrainMap;
use crate::physics::geometry::test_collide;
use crate::physics::rect::Rect;
use crate::rng::SeededRng;
use crate::session::{Pilot, PlayerState};
use crate::statistics::{empty_counts, LevelCounts};
use crate::systems::animation::update_animations;
use crate::systems::bullet::TankHit;
use crate::systems::fire::fire_tank;
use crate::systems::input::{InputState, KeyboardController};
use crate::systems::movement::{apply_input, apply_player_move};
use crate::systems::powerup::{
    apply_helmet, decay_tank_timers, determine_power_up_name, update_power_ups,
    valid_power_up_positions,
};
use crate::systems::shovel::{shovel_excludes, ShovelPhase, ShovelState};
use crate::types::{AudioPort, Direction, Point, PowerUpName, SoundName, TankLevel, TankSide};
use crate::world::BattleWorld;

/// Outcome of one stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageStatus {
    /// The battle is running.
    Playing,
    /// The stage was cleared.
    Won,
    /// The stage was lost.
    Lost,
}

/// Why a stage was lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoseReason {
    /// Every player ran out of tanks.
    Dead,
    /// The eagle was destroyed.
    Eagle,
}

/// Per-player bookkeeping of one scene.
pub struct PlayerSlot {
    /// Index of this player in the session's player array.
    pub player_index: usize,
    /// Placed tank id, if the tank is on the field.
    pub tank: Option<u64>,
    /// Spawn animation holding the next tank, if spawning.
    pub flicker: Option<Flicker>,
    /// Milliseconds until the next respawn.
    pub respawn_timer: f64,
    /// Controller of this player's tank.
    pub brain: Option<Box<dyn TankController>>,
}

impl PlayerSlot {
    /// Creates an empty slot for a player index.
    pub fn new(player_index: usize) -> Self {
        Self {
            player_index,
            tank: None,
            flicker: None,
            respawn_timer: 0.0,
            brain: None,
        }
    }
}

/// One stage's battlefield: the mutable world plus spawn bookkeeping.
///
/// Player states stay owned by the session; slots only hold their indices
/// and receive `&mut [PlayerState]` per call. The audio port and RNG are
/// lent per call for the same reason.
pub struct BattleScene {
    /// Terrain, tanks, bullets, power-ups, explosions and id allocators.
    pub world: BattleWorld,
    /// Bots that have not started spawning yet, in roster order.
    pub remaining_bots: VecDeque<TankLevel>,
    /// One slot per player, in player order.
    pub player_slots: Vec<PlayerSlot>,
    /// Per-player kills by level.
    pub kill_info: Vec<LevelCounts>,
    /// Bot cap on the field including spawning and dying bots.
    pub max_bots_on_field: usize,
    /// Milliseconds between bot spawns for this stage.
    pub bot_spawn_interval: f64,
    /// 1-based stage number.
    pub stage_number: u32,
    /// Milliseconds left before the next bot spawn attempt.
    pub bot_spawn_timer: f64,
    /// Next index into the rotating spawn columns.
    pub next_bot_spawn_index: usize,
    /// Number of bots that already started spawning.
    pub spawned_bot_count: u32,
    /// Bot spawn animations in array order.
    pub bot_flickers: Vec<Flicker>,
    /// Remaining lifetimes of destroyed bots that still occupy their slot.
    pub dying_bot_timers: Vec<f64>,
    /// Timer power-up counter; while positive bots are skipped.
    pub bot_freeze_ticks: u32,
    /// Eagle-wall shovel state machine.
    pub shovel: ShovelState,
    /// Cached spot map with the terrain version it was built from.
    pub spots: Option<(u32, Vec<Spot>)>,
    /// Stage logical time in milliseconds.
    pub time: f64,
    /// Outcome of the stage.
    pub status: StageStatus,
    /// Why the stage was lost, when it was.
    pub lose_reason: Option<LoseReason>,
    /// Controllers of placed tanks by tank id.
    pub brains: BTreeMap<u64, Box<dyn TankController>>,
    /// Last intent of every driven tank by tank id.
    pub intents: BTreeMap<u64, TankIntent>,
}

impl BattleScene {
    /// Builds an empty scene for one stage.
    ///
    /// The bot roster is copied into [`Self::remaining_bots`], one slot is
    /// created per player, and every collection starts empty.
    pub fn new(
        terrain: TerrainMap,
        bots: Vec<TankLevel>,
        player_count: usize,
        stage_number: u32,
    ) -> Self {
        let multi = player_count > 1;
        let max_bots_on_field = if multi {
            MAX_BOT_ON_FIELD_MULTI
        } else {
            MAX_BOT_ON_FIELD_SINGLE
        };
        tracing::debug!(
            player_count,
            stage_number,
            bots = bots.len(),
            max_bots_on_field,
            "battle scene created"
        );
        Self {
            world: BattleWorld::new(terrain),
            remaining_bots: bots.into(),
            player_slots: (0..player_count).map(PlayerSlot::new).collect(),
            kill_info: (0..player_count).map(|_| empty_counts(0)).collect(),
            max_bots_on_field,
            bot_spawn_interval: bot_spawn_interval(stage_number, multi),
            stage_number,
            bot_spawn_timer: 0.0,
            next_bot_spawn_index: 0,
            spawned_bot_count: 0,
            bot_flickers: Vec::new(),
            dying_bot_timers: Vec::new(),
            bot_freeze_ticks: 0,
            shovel: ShovelState::default(),
            spots: None,
            time: 0.0,
            status: StageStatus::Playing,
            lose_reason: None,
            brains: BTreeMap::new(),
            intents: BTreeMap::new(),
        }
    }

    /// Starts the stage: spawns every player in slot order.
    pub fn start(&mut self, players: &mut [PlayerState]) {
        for slot_index in 0..self.player_slots.len() {
            self.spawn_player(slot_index, players);
        }
    }

    /// Spawns one player tank, consuming a life or a reserved level.
    ///
    /// A reserved level is free and cleared; otherwise one spare tank is
    /// consumed and the tank is basic. Without either nothing spawns. The
    /// new tank appears at the spawn position facing up with a spawn helmet
    /// inside a speed-1 flicker, and the slot's timer and brain are reset.
    pub fn spawn_player(&mut self, slot_index: usize, players: &mut [PlayerState]) {
        let Some(slot) = self.player_slots.get_mut(slot_index) else {
            return;
        };
        let Some(state) = players.get_mut(slot.player_index) else {
            return;
        };
        let level = match state.reserved_tank_level.take() {
            Some(level) => level,
            None => {
                if state.lives == 0 {
                    tracing::debug!(player = slot.player_index, "no spare tanks, no spawn");
                    return;
                }
                state.lives -= 1;
                TankLevel::Basic
            }
        };

        let tank_id = self.world.tank_ids.next_id();
        let mut tank = Tank::new(
            tank_id,
            TankSide::Player,
            state.spawn_pos.x,
            state.spawn_pos.y,
        );
        tank.level = level;
        tank.color = state.color;
        tank.direction = Direction::Up;
        tank.hp = 1;
        tank.helmet_duration = SPAWN_HELMET_DURATION;

        let flicker_id = self.world.flicker_ids.next_id();
        slot.flicker = Some(Flicker::new(flicker_id, tank));
        slot.respawn_timer = 0.0;
        slot.brain = None;
        tracing::debug!(
            player = slot.player_index,
            tank_id,
            ?level,
            lives = state.lives,
            "player spawn started"
        );
    }

    /// Stores the level of each player's current tank for the next stage.
    ///
    /// A live placed tank or spawning tank reserves its level; the tank is
    /// then dropped. Only the reserved tanks are cleaned up here; general
    /// dead-tank cleanup belongs to the scene step.
    pub fn reserve_tanks(&mut self, players: &mut [PlayerState]) {
        for slot in &mut self.player_slots {
            let mut reserved = None;
            if let Some(id) = slot.tank {
                if let Some(tank) = self.world.tanks.iter_mut().find(|tank| tank.id == id) {
                    if tank.alive {
                        reserved = Some(tank.level);
                    }
                    tank.alive = false;
                }
            } else if let Some(flicker) = &slot.flicker {
                if flicker.tank.alive {
                    reserved = Some(flicker.tank.level);
                }
            }
            if let Some(level) = reserved {
                if let Some(player) = players.get_mut(slot.player_index) {
                    player.reserved_tank_level = Some(level);
                    tracing::debug!(player = slot.player_index, ?level, "tank level reserved");
                }
            }
            slot.tank = None;
            slot.flicker = None;
        }
        self.world.tanks.retain(|tank| tank.alive);
    }

    /// Cells kept clear by spawn animations: player slots in order, then
    /// bot flickers.
    pub fn restricted_areas(&self) -> Vec<Rect> {
        let mut areas = Vec::new();
        for slot in &self.player_slots {
            if let Some(flicker) = &slot.flicker {
                areas.push(flicker.rect());
            }
        }
        for flicker in &self.bot_flickers {
            areas.push(flicker.rect());
        }
        areas
    }

    /// Collision view over the current terrain, tanks and spawn areas.
    pub fn world(&self) -> SceneWorld<'_> {
        SceneWorld {
            terrain: &self.world.terrain,
            tanks: &self.world.tanks,
            restricted: self.restricted_areas(),
        }
    }

    /// Spare tanks of every slot, in slot order.
    pub fn lives(&self, players: &[PlayerState]) -> Vec<u32> {
        self.player_slots
            .iter()
            .filter_map(|slot| players.get(slot.player_index).map(|player| player.lives))
            .collect()
    }

    /// Whether a slot has a placed tank.
    pub fn controllable(&self, slot_index: usize) -> bool {
        self.player_slots
            .get(slot_index)
            .is_some_and(|slot| slot.tank.is_some())
    }

    /// Bots that have not started spawning yet.
    pub fn remaining_bot_count(&self) -> usize {
        self.remaining_bots.len()
    }

    /// Cached spot map, rebuilt when the terrain version changed.
    pub fn spots(&mut self) -> &[Spot] {
        self.ensure_spots();
        self.cached_spots()
    }

    /// Rebuilds the spot cache when the terrain version changed.
    fn ensure_spots(&mut self) {
        let version = self.world.terrain.version();
        let stale = self
            .spots
            .as_ref()
            .is_none_or(|(cached, _)| *cached != version);
        if stale {
            tracing::trace!(version, "rebuilding spot cache");
            let spots = build_spots(&self.world.terrain);
            self.spots = Some((version, spots));
        }
    }

    /// Spot cache without rebuilding.
    fn cached_spots(&self) -> &[Spot] {
        self.spots
            .as_ref()
            .map(|(_, spots)| spots.as_slice())
            .unwrap_or(&[])
    }

    /// Advances dying-bot timers and drops expired ones.
    pub fn update_dying_bots(&mut self, delta: f64) {
        for timer in &mut self.dying_bot_timers {
            *timer -= delta;
        }
        let before = self.dying_bot_timers.len();
        self.dying_bot_timers.retain(|timer| *timer > 0.0);
        if self.dying_bot_timers.len() != before {
            tracing::trace!(
                remaining = self.dying_bot_timers.len(),
                "dying bot timers expired"
            );
        }
    }

    /// Removes dead tanks and their brain and intent entries, keeping order.
    pub fn cleanup_tanks(&mut self) {
        let removed: Vec<u64> = self
            .world
            .tanks
            .iter()
            .filter(|tank| !tank.alive)
            .map(|tank| tank.id)
            .collect();
        if removed.is_empty() {
            return;
        }
        self.world.tanks.retain(|tank| tank.alive);
        for tank_id in removed {
            self.brains.remove(&tank_id);
            self.intents.remove(&tank_id);
            tracing::trace!(tank_id, "tank cleaned up");
        }
    }

    /// Builds the per-tick AI context.
    ///
    /// The context carries the pre-tick scene time, the stage number, the
    /// placed tank id and pilot of every slot, the restricted spawn areas and
    /// the current spot cache, with the session's random stream lent in.
    pub fn ai_context<'a>(
        &'a mut self,
        players: &[PlayerState],
        random: &'a mut SeededRng,
    ) -> AIContext<'a> {
        self.ensure_spots();
        let player_tanks: Vec<Option<u64>> =
            self.player_slots.iter().map(|slot| slot.tank).collect();
        let pilots: Vec<Pilot> = self
            .player_slots
            .iter()
            .filter_map(|slot| players.get(slot.player_index).map(|player| player.pilot))
            .collect();
        let restricted_areas = self.restricted_areas();
        AIContext {
            terrain: &self.world.terrain,
            tanks: &self.world.tanks,
            bullets: &self.world.bullets,
            power_ups: &self.world.power_ups,
            restricted_areas,
            spots: self.cached_spots(),
            random,
            time: self.time,
            stage_number: self.stage_number,
            players: player_tanks,
            pilots,
        }
    }

    /// Schedules and spawns bots once per tick.
    ///
    /// A positive timer is only decremented (nothing spawns on the tick it
    /// reaches zero). Otherwise a spawn happens when the roster is non-empty
    /// and the in-use count (alive bots, spawn flickers, dying timers) is
    /// below the cap; the timer is then rearmed for this stage.
    pub fn update_bot_spawn(&mut self, delta: f64) {
        if self.bot_spawn_timer > 0.0 {
            self.bot_spawn_timer = (self.bot_spawn_timer - delta).max(0.0);
            return;
        }
        let in_use = self.alive_bot_count() + self.bot_flickers.len() + self.dying_bot_timers.len();
        if self.remaining_bots.is_empty() || in_use >= self.max_bots_on_field {
            return;
        }
        self.spawn_bot();
        self.bot_spawn_timer = self.bot_spawn_interval;
    }

    /// Number of alive bots in the world.
    pub fn alive_bot_count(&self) -> usize {
        self.world
            .tanks
            .iter()
            .filter(|tank| tank.side == TankSide::Bot && tank.alive)
            .count()
    }

    /// Starts the next bot's spawn animation.
    ///
    /// The spawn column rotates center, right, left. The next level is taken
    /// from the roster. Spawns 3, 10 and 17 carry a power-up and first clear
    /// every power-up on the field. No occupancy check is made.
    pub fn spawn_bot(&mut self) {
        let x = BOT_SPAWN_X[self.next_bot_spawn_index];
        self.next_bot_spawn_index = (self.next_bot_spawn_index + 1) % BOT_SPAWN_X.len();

        let Some(level) = self.remaining_bots.pop_front() else {
            return;
        };
        let with_power_up = POWER_UP_BOT_INDICES.contains(&(self.spawned_bot_count as usize));
        if with_power_up {
            self.world.power_ups.clear();
        }
        self.spawned_bot_count += 1;

        let tank_id = self.world.tank_ids.next_id();
        let mut tank = Tank::new(tank_id, TankSide::Bot, x, 0.0);
        tank.level = level;
        tank.direction = Direction::Down;
        tank.hp = if level == TankLevel::Armor { 4 } else { 1 };
        tank.with_power_up = with_power_up;

        let flicker_id = self.world.flicker_ids.next_id();
        let speed = speed_for_duration(BOT_FLICKER_DURATION);
        self.bot_flickers
            .push(Flicker::with_speed(flicker_id, tank, speed));
        tracing::debug!(
            tank_id,
            ?level,
            x,
            with_power_up,
            remaining = self.remaining_bots.len(),
            "bot spawn started"
        );
    }

    /// Adds score to a player slot and grants one life per crossed
    /// 10,000-point boundary.
    pub fn add_score(&self, players: &mut [PlayerState], slot_index: usize, amount: u32) {
        let Some(player_index) = self
            .player_slots
            .get(slot_index)
            .map(|slot| slot.player_index)
        else {
            return;
        };
        let Some(player) = players.get_mut(player_index) else {
            return;
        };
        let before = player.score;
        player.score += amount;
        let bonuses = player.score / LIFE_BONUS_SCORE - before / LIFE_BONUS_SCORE;
        if bonuses > 0 {
            player.lives += bonuses;
            tracing::debug!(
                player = player_index,
                bonuses,
                lives = player.lives,
                "life bonus granted"
            );
        }
    }

    /// Counts one kill of a level for a player slot.
    pub fn count_kill(&mut self, slot_index: usize, level: TankLevel) {
        if let Some(info) = self.kill_info.get_mut(slot_index) {
            let value = info.get(level) + 1;
            info.set(level, value);
        }
    }

    /// Slot of the placed tank with this id, if any.
    pub fn player_slot_of_tank(&self, tank_id: u64) -> Option<usize> {
        self.player_slots
            .iter()
            .position(|slot| slot.tank == Some(tank_id))
    }

    /// Destroys a bot, crediting the shooter when its tank is still placed.
    ///
    /// The big explosion and the delayed score popup are always created; the
    /// kill count and the score only when the shooter's tank is on the field.
    /// The dying-bot timer keeps the spawn slot occupied for an explosion
    /// plus a popup.
    pub fn kill_bot(
        &mut self,
        tank_id: u64,
        shooter_id: u64,
        players: &mut [PlayerState],
        audio: &mut dyn AudioPort,
    ) {
        let Some(index) = self.world.tanks.iter().position(|tank| tank.id == tank_id) else {
            return;
        };
        let (level, x, y) = {
            let bot = &mut self.world.tanks[index];
            bot.alive = false;
            (bot.level, bot.x, bot.y)
        };
        let score = kill_score(level);
        self.world.spawn_explosion(
            Point {
                x: x + 8.0,
                y: y + 8.0,
            },
            ExplosionKind::Big,
        );
        audio.play(SoundName::Explosion1);
        self.world
            .spawn_score_popup(score, x, y, BIG_EXPLOSION_DURATION);
        if let Some(slot) = self.player_slot_of_tank(shooter_id) {
            self.count_kill(slot, level);
            self.add_score(players, slot, score);
        }
        self.dying_bot_timers
            .push(BIG_EXPLOSION_DURATION + SCORE_POPUP_DURATION);
        tracing::debug!(tank_id, shooter_id, score, "bot destroyed");
    }

    /// Destroys a player's placed tank and arms its respawn timer.
    ///
    /// Does nothing when the slot has no tank.
    pub fn kill_player(&mut self, slot_index: usize, audio: &mut dyn AudioPort) {
        let Some(slot) = self.player_slots.get_mut(slot_index) else {
            return;
        };
        let Some(tank_id) = slot.tank else {
            return;
        };
        let center = self
            .world
            .tanks
            .iter_mut()
            .find(|tank| tank.id == tank_id)
            .map(|tank| {
                tank.alive = false;
                Point {
                    x: tank.x + 8.0,
                    y: tank.y + 8.0,
                }
            });
        if let Some(center) = center {
            self.world.spawn_explosion(center, ExplosionKind::Big);
        }
        audio.play(SoundName::Explosion1);
        slot.tank = None;
        slot.respawn_timer = BIG_EXPLOSION_DURATION;
        tracing::debug!(slot = slot_index, tank_id, "player destroyed");
    }

    /// Excluded rects for shovel conversions: the eagle and the alive tanks.
    pub fn shovel_excludes(&self) -> Vec<Rect> {
        shovel_excludes(&self.world.terrain, &self.world.tanks)
    }

    /// Starts the shovel sequence with the current exclusions.
    pub fn start_shovel(&mut self) {
        let excludes = self.shovel_excludes();
        self.shovel.start(&mut self.world.terrain, &excludes);
    }

    /// Advances the shovel state machine, recomputing exclusions.
    pub fn update_shovel(&mut self, delta: f64) {
        if self.shovel.phase() == ShovelPhase::None {
            return;
        }
        let excludes = self.shovel_excludes();
        self.shovel
            .update(&mut self.world.terrain, &excludes, delta);
    }

    /// Resolves power-up pickups for one tick.
    ///
    /// Power-ups are scanned in array order, skipping dead ones; slots are
    /// scanned in order, skipping empty or dead tanks. The first colliding
    /// slot marks the power-up dead, plays the pickup sound, awards score
    /// with a zero-delay popup and applies the effect.
    pub fn handle_pickups(&mut self, players: &mut [PlayerState], audio: &mut dyn AudioPort) {
        for power_index in 0..self.world.power_ups.len() {
            if self.world.power_ups[power_index].dead {
                continue;
            }
            let pickup = self.world.power_ups[power_index].pickup_rect();
            let name = self.world.power_ups[power_index].name;
            let (x, y) = (
                self.world.power_ups[power_index].x,
                self.world.power_ups[power_index].y,
            );
            for slot_index in 0..self.player_slots.len() {
                let Some(tank_id) = self.player_slots[slot_index].tank else {
                    continue;
                };
                let tank_rect = self
                    .world
                    .tanks
                    .iter()
                    .find(|tank| tank.id == tank_id && tank.alive)
                    .map(Tank::rect);
                let Some(tank_rect) = tank_rect else {
                    continue;
                };
                if !test_collide(pickup, tank_rect, 0.0) {
                    continue;
                }
                self.world.power_ups[power_index].dead = true;
                audio.play(SoundName::PowerupPick);
                self.add_score(players, slot_index, POWER_UP_SCORE);
                self.world.spawn_score_popup(POWER_UP_SCORE, x, y, 0.0);
                self.apply_power_up(slot_index, name, players, audio);
                tracing::debug!(slot = slot_index, ?name, "power-up picked");
                break;
            }
        }
    }

    /// Applies one collected power-up to its slot.
    fn apply_power_up(
        &mut self,
        slot_index: usize,
        name: PowerUpName,
        players: &mut [PlayerState],
        audio: &mut dyn AudioPort,
    ) {
        match name {
            PowerUpName::Tank => {
                let player_index = self
                    .player_slots
                    .get(slot_index)
                    .map(|slot| slot.player_index);
                if let Some(player) = player_index.and_then(|index| players.get_mut(index)) {
                    player.lives += 1;
                }
            }
            PowerUpName::Star => {
                let Some(tank_id) = self.player_slots.get(slot_index).and_then(|slot| slot.tank)
                else {
                    return;
                };
                let Some(tank) = self.world.tanks.iter_mut().find(|tank| tank.id == tank_id) else {
                    return;
                };
                if tank.level == TankLevel::Armor {
                    self.add_score(players, slot_index, STAR_ARMOR_SCORE);
                } else {
                    tank.level = upgraded_level(tank.level);
                }
            }
            PowerUpName::Grenade => {
                let mut killed = Vec::new();
                for tank in &mut self.world.tanks {
                    if tank.side == TankSide::Bot && tank.alive {
                        tank.alive = false;
                        killed.push((tank.level, tank.x, tank.y));
                    }
                }
                for (level, x, y) in &killed {
                    self.count_kill(slot_index, *level);
                    self.world.spawn_explosion(
                        Point {
                            x: x + 8.0,
                            y: y + 8.0,
                        },
                        ExplosionKind::Big,
                    );
                    self.dying_bot_timers.push(BIG_EXPLOSION_DURATION);
                }
                audio.play(SoundName::Explosion1);
                tracing::debug!(killed = killed.len(), "grenade resolved");
            }
            PowerUpName::Timer => {
                self.bot_freeze_ticks = TIMER_FREEZE_TICKS;
            }
            PowerUpName::Helmet => {
                let Some(tank_id) = self.player_slots.get(slot_index).and_then(|slot| slot.tank)
                else {
                    return;
                };
                if let Some(tank) = self.world.tanks.iter_mut().find(|tank| tank.id == tank_id) {
                    apply_helmet(tank);
                }
            }
            PowerUpName::Shovel => self.start_shovel(),
        }
    }

    /// Decides the stage outcome once, while still playing.
    ///
    /// A destroyed eagle loses with priority, then every player being out of
    /// tanks, spawns, lives and respawn timers, and finally an empty bot
    /// roster with no spawn flickers and no alive bots wins.
    pub fn judge(&mut self, players: &[PlayerState]) {
        if self.status != StageStatus::Playing {
            return;
        }
        if self.world.terrain.eagle_broken() {
            self.status = StageStatus::Lost;
            self.lose_reason = Some(LoseReason::Eagle);
            tracing::debug!("stage lost: eagle destroyed");
            return;
        }
        let all_players_out = !self.player_slots.is_empty()
            && self.player_slots.iter().all(|slot| {
                slot.tank.is_none()
                    && slot.flicker.is_none()
                    && slot.respawn_timer <= 0.0
                    && players
                        .get(slot.player_index)
                        .is_none_or(|player| player.lives == 0)
            });
        if all_players_out {
            self.status = StageStatus::Lost;
            self.lose_reason = Some(LoseReason::Dead);
            tracing::debug!("stage lost: no players left");
            return;
        }
        if self.remaining_bots.is_empty()
            && self.bot_flickers.is_empty()
            && self.alive_bot_count() == 0
        {
            self.status = StageStatus::Won;
            tracing::debug!("stage won");
        }
    }

    /// Lender slot for a player that may borrow a life, if any.
    ///
    /// A player can borrow only when it has no placed tank, no spawning
    /// flicker and zero lives. The lender is the first other slot with at
    /// least one life, whether or not it has a tank.
    pub fn lender_of(&self, slot_index: usize, players: &[PlayerState]) -> Option<usize> {
        let slot = self.player_slots.get(slot_index)?;
        let state = players.get(slot.player_index)?;
        if slot.tank.is_some() || slot.flicker.is_some() || state.lives > 0 {
            return None;
        }
        self.player_slots
            .iter()
            .enumerate()
            .find_map(|(index, other)| {
                if index == slot_index {
                    return None;
                }
                let other_state = players.get(other.player_index)?;
                (other_state.lives > 0).then_some(index)
            })
    }

    /// Per-slot borrow availability for the UI.
    pub fn can_borrow_life(&self, players: &[PlayerState]) -> Vec<bool> {
        (0..self.player_slots.len())
            .map(|index| self.lender_of(index, players).is_some())
            .collect()
    }

    /// Lets out-of-tanks players borrow a life from a teammate on a fire
    /// edge.
    ///
    /// The lender loses one life, the borrower gains one, and the spawn that
    /// follows consumes it, so the borrower holds zero lives again while its
    /// tank spawns. A held key does not repeat because the edge is cleared by
    /// the input manager at the end of each tick.
    pub fn borrow_lives(&mut self, input: &dyn InputState, players: &mut [PlayerState]) {
        for slot_index in 0..self.player_slots.len() {
            let Some(lender_slot) = self.lender_of(slot_index, players) else {
                continue;
            };
            let borrower_index = self.player_slots[slot_index].player_index;
            let Some(control) = players.get(borrower_index).map(|player| player.control) else {
                continue;
            };
            if !input.fire_pressed(&control) {
                continue;
            }
            let lender_index = self.player_slots[lender_slot].player_index;
            if let Some(lender) = players.get_mut(lender_index) {
                lender.lives -= 1;
            }
            if let Some(borrower) = players.get_mut(borrower_index) {
                borrower.lives += 1;
            }
            self.spawn_player(slot_index, players);
            tracing::debug!(slot = slot_index, lender = lender_slot, "life borrowed");
        }
    }

    /// Advances spawn flickers and places finished tanks into the world.
    ///
    /// Player flickers are advanced in slot order, then bot flickers in
    /// array order and compacted. Bot brains are not created here yet: that
    /// needs the M3 brains.
    pub fn update_flickers(&mut self, delta: f64) {
        for slot_index in 0..self.player_slots.len() {
            let finished = self.player_slots[slot_index]
                .flicker
                .as_mut()
                .is_some_and(|flicker| {
                    flicker.advance(delta);
                    flicker.done
                });
            if !finished {
                continue;
            }
            if let Some(flicker) = self.player_slots[slot_index].flicker.take() {
                tracing::trace!(
                    tank_id = flicker.tank.id,
                    slot = slot_index,
                    "player tank placed"
                );
                self.player_slots[slot_index].tank = Some(flicker.tank.id);
                self.world.tanks.push(flicker.tank);
            }
        }

        for flicker in &mut self.bot_flickers {
            flicker.advance(delta);
        }
        let placed: Vec<Tank> = self
            .bot_flickers
            .iter()
            .filter(|flicker| flicker.done)
            .map(|flicker| flicker.tank.clone())
            .collect();
        self.bot_flickers.retain(|flicker| !flicker.done);
        for tank in placed {
            tracing::trace!(tank_id = tank.id, "bot tank placed");
            self.brains.insert(tank.id, Box::new(BotBrain::new()));
            self.world.tanks.push(tank);
        }
    }

    /// Drives one tank for a tick: movement, timers, fire.
    ///
    /// The tank is cloned out of the world because the AI context borrows the
    /// tank array; the controller sees the same values and the updated tank
    /// is written back for the controllers that run later in the tick. The
    /// fire decision runs while the context is alive, then the context is
    /// dropped before the bullet vector is mutated.
    pub fn drive(
        &mut self,
        tank_id: u64,
        controller: &mut dyn TankController,
        delta: f64,
        players: &mut [PlayerState],
        random: &mut SeededRng,
        audio: &mut dyn AudioPort,
    ) {
        let Some(index) = self.world.tanks.iter().position(|tank| tank.id == tank_id) else {
            return;
        };
        let mut tank = self.world.tanks[index].clone();

        let movement = {
            let mut context = self.ai_context(players, &mut *random);
            controller.movement(&tank, &mut context, delta)
        };
        if tank.side == TankSide::Player {
            apply_player_move(&self.world, &mut tank, movement, delta, audio);
        } else {
            apply_input(&self.world, &mut tank, movement, delta);
        }
        decay_tank_timers(&mut tank, self.time, delta);
        let fire = {
            let mut context = self.ai_context(players, &mut *random);
            controller.fire(&tank, &mut context, delta)
        };
        fire_tank(
            &mut tank,
            fire,
            delta,
            &mut self.world.bullets,
            &mut self.world.bullet_ids,
            audio,
        );
        self.intents.insert(tank_id, TankIntent { movement, fire });
        self.world.tanks[index] = tank;
        tracing::trace!(tank_id, ?movement, fire, "tank driven");
    }

    /// Resolves one bullet-tank hit.
    ///
    /// Dead targets are ignored. Player bullets first drop a carried power-up
    /// (even when the bot survives), then lose one HP and may destroy the bot;
    /// against another player they only freeze the target. Bot bullets kill
    /// the hit player.
    pub fn apply_hit(
        &mut self,
        hit: TankHit,
        players: &mut [PlayerState],
        random: &mut SeededRng,
        audio: &mut dyn AudioPort,
    ) {
        let Some(target_index) = self
            .world
            .tanks
            .iter()
            .position(|tank| tank.id == hit.tank_id)
        else {
            return;
        };
        if !self.world.tanks[target_index].alive {
            return;
        }
        if hit.side == TankSide::Player {
            if self.world.tanks[target_index].side == TankSide::Bot {
                let dropped = {
                    let target = &mut self.world.tanks[target_index];
                    if target.with_power_up {
                        target.with_power_up = false;
                        true
                    } else {
                        false
                    }
                };
                if dropped {
                    self.spawn_power_up(random, audio);
                }
                let destroyed = {
                    let target = &mut self.world.tanks[target_index];
                    target.hp = target.hp.saturating_sub(1);
                    target.hp == 0
                };
                if destroyed {
                    self.kill_bot(hit.tank_id, hit.shooter_id, players, audio);
                }
            } else if let Some(target) = self.world.tanks.get_mut(target_index) {
                target.frozen_timeout = FREEZE_DURATION;
            }
        } else if let Some(slot) = self.player_slot_of_tank(hit.tank_id) {
            self.kill_player(slot, audio);
        }
    }

    /// Spawns a power-up of a chosen kind at a valid position.
    ///
    /// The name chooser and the position each consume draws of the shared
    /// stream: one position draw when a valid position exists, otherwise two
    /// independent half-block draws for x and y.
    pub fn spawn_power_up(&mut self, random: &mut SeededRng, audio: &mut dyn AudioPort) {
        let player_tanks: Vec<&Tank> = self
            .player_slots
            .iter()
            .filter_map(|slot| slot.tank)
            .filter_map(|id| self.world.tanks.iter().find(|tank| tank.id == id))
            .collect();
        let name = determine_power_up_name(&self.world.terrain, &player_tanks, random);
        let positions = valid_power_up_positions(&self.world.terrain);
        let (x, y) = if positions.is_empty() {
            let x = (random.next_f64() * 25.0).floor() / 2.0 * BLOCK_SIZE;
            let y = (random.next_f64() * 25.0).floor() / 2.0 * BLOCK_SIZE;
            (x, y)
        } else {
            let index = (random.next_f64() * positions.len() as f64).floor() as usize;
            let position = positions[index];
            (position.x, position.y)
        };
        self.world.spawn_power_up(name, x, y);
        audio.play(SoundName::PowerupAppear);
        tracing::debug!(?name, x, y, "power-up spawned");
    }

    /// Advances the scene by one fixed step.
    ///
    /// The order follows the specification: drive players, drive bots unless
    /// frozen, decrement the freeze counter on a 64-frame boundary, resolve
    /// bullets and hits, animations, power-ups and shovel, then spawns,
    /// respawns, borrow, cleanup, judgement and finally the clock.
    pub fn step(
        &mut self,
        delta: f64,
        input: &dyn InputState,
        players: &mut [PlayerState],
        random: &mut SeededRng,
        audio: &mut dyn AudioPort,
    ) {
        for slot_index in 0..self.player_slots.len() {
            let Some(tank_id) = self.player_slots[slot_index].tank else {
                continue;
            };
            let Some(player_index) = self
                .player_slots
                .get(slot_index)
                .map(|slot| slot.player_index)
            else {
                continue;
            };
            let Some((pilot, controls)) = players
                .get(player_index)
                .map(|player| (player.pilot, player.control))
            else {
                continue;
            };
            match pilot {
                Pilot::Human => {
                    self.player_slots[slot_index].brain = None;
                    let mut controller = KeyboardController::new(input, &controls);
                    self.drive(tank_id, &mut controller, delta, players, random, audio);
                }
                Pilot::Autopilot => {
                    if self.player_slots[slot_index].brain.is_none() {
                        self.player_slots[slot_index].brain = Some(Box::new(TeammateBrain::new()));
                    }
                    if let Some(mut brain) = self.player_slots[slot_index].brain.take() {
                        self.drive(tank_id, &mut *brain, delta, players, random, audio);
                        self.player_slots[slot_index].brain = Some(brain);
                    }
                }
            }
        }

        let bots_frozen = self.bot_freeze_ticks > 0;
        let mut index = 0;
        while index < self.world.tanks.len() {
            let (side, alive, tank_id) = {
                let tank = &self.world.tanks[index];
                (tank.side, tank.alive, tank.id)
            };
            index += 1;
            if side != TankSide::Bot || !alive {
                continue;
            }
            if bots_frozen {
                self.world.tanks[index - 1].moving = false;
                self.intents.remove(&tank_id);
                tracing::debug!(tank_id, "frozen bot skipped");
                continue;
            }
            if let Some(mut brain) = self.brains.remove(&tank_id) {
                self.drive(tank_id, &mut *brain, delta, players, random, audio);
                self.brains.insert(tank_id, brain);
            }
        }
        let crossed = ((self.time + delta) / TIMER_FREEZE_TICK_MS).floor()
            > (self.time / TIMER_FREEZE_TICK_MS).floor();
        if self.bot_freeze_ticks > 0 && crossed {
            self.bot_freeze_ticks -= 1;
        }

        let outcome = self.world.update_bullets(delta, audio);
        for tank_id in outcome.base_hitters {
            if let Some(brain) = self.brains.get_mut(&tank_id) {
                brain.on_base_hit();
            }
        }
        for hit in outcome.tank_hits {
            self.apply_hit(hit, players, random, audio);
        }
        update_animations(&mut self.world.explosions, delta);
        update_animations(&mut self.world.score_popups, delta);

        update_power_ups(&mut self.world.power_ups, delta);
        self.handle_pickups(players, audio);
        self.update_shovel(delta);

        self.update_flickers(delta);
        self.update_dying_bots(delta);
        self.update_bot_spawn(delta);
        for slot_index in 0..self.player_slots.len() {
            if self.player_slots[slot_index].respawn_timer > 0.0 {
                self.player_slots[slot_index].respawn_timer -= delta;
                if self.player_slots[slot_index].respawn_timer <= 0.0 {
                    self.spawn_player(slot_index, players);
                }
            }
        }
        self.borrow_lives(input, players);

        self.cleanup_tanks();
        self.judge(players);

        self.time += delta;
    }
}

/// Next level of the tank upgrade table: basic → fast → power → armor.
///
/// Armor maps to itself; the star effect special-cases armor before using
/// this table.
pub fn upgraded_level(level: TankLevel) -> TankLevel {
    match level {
        TankLevel::Basic => TankLevel::Fast,
        TankLevel::Fast => TankLevel::Power,
        TankLevel::Power => TankLevel::Armor,
        TankLevel::Armor => TankLevel::Armor,
    }
}

#[cfg(test)]
mod tests {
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
        scene.player_slots[0].flicker =
            Some(Flicker::new(1, Tank::new(1, TankSide::Player, 0.0, 0.0)));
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
}
