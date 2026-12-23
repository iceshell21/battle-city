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

    /// Spawn-star flickers on the field: player slots first, then bots.
    pub fn flickers(&self) -> Vec<Flicker> {
        let mut flickers = Vec::new();
        for slot in &self.player_slots {
            if let Some(flicker) = &slot.flicker {
                flickers.push(flicker.clone());
            }
        }
        flickers.extend(self.bot_flickers.iter().cloned());
        flickers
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
#[path = "../../tests/unit/scene/mod.rs"]
mod tests;
