//! Frame protocol of the LAN battle: the host encodes its battle scene and the
//! guest mirrors it.
//!
//! Only the static map layers are delta-compressed: a new scene sends the full
//! packed map, a terrain version change sends the brick and steel grids, and
//! the dynamic entity arrays are a complete snapshot every frame.

use bc_core::constants::{N_BRICK, N_FOREST, N_RIVER, N_SNOW, N_STEEL};
use bc_core::entities::flicker::FlickerShape;
use bc_core::entities::{Bullet, Explosion, Flicker, PowerUp, ScorePopup, Tank};
use bc_core::map::TerrainMap;
use bc_core::scene::BattleScene;
use bc_core::types::{
    Direction, ExplosionShape, Point, PowerUpName, SoundName, TankColor, TankLevel, TankSide,
};
use serde::{Deserialize, Serialize};

/// Rounds a coordinate to two decimals.
pub fn round_position(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Packs boolean cells four per lowercase hex digit, least significant bit
/// first.
pub fn pack_bits(cells: &[bool]) -> String {
    let mut out = String::new();
    for chunk in cells.chunks(4) {
        let mut value = 0u8;
        for (bit, cell) in chunk.iter().enumerate() {
            if *cell {
                value |= 1 << bit;
            }
        }
        out.push(char::from_digit(u32::from(value), 16).unwrap_or('0'));
    }
    out
}

/// Unpacks hex digits into the caller-provided cells, in place.
///
/// The length of `into` decides how many cells are decoded; a missing digit
/// reads as zero.
pub fn unpack_bits(hex: &str, into: &mut [bool]) {
    for (index, cell) in into.iter_mut().enumerate() {
        let digit = hex
            .as_bytes()
            .get(index >> 2)
            .and_then(|byte| (*byte as char).to_digit(16))
            .unwrap_or(0);
        *cell = digit & (1 << (index & 3)) != 0;
    }
}

/// One tank of a frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TankFrame {
    /// Tank identity.
    pub id: u64,
    /// Which side it fights for.
    pub side: TankSide,
    /// Strength class.
    pub level: TankLevel,
    /// Palette.
    pub color: TankColor,
    /// Facing.
    pub direction: Direction,
    /// Left edge, two decimals.
    pub x: f64,
    /// Top edge, two decimals.
    pub y: f64,
    /// Whether it moved this tick.
    pub moving: bool,
    /// Whether it is drawn.
    pub visible: bool,
    /// Whether the spawn shield is active.
    pub helmet: bool,
    /// Whether it carries a power-up.
    pub with_power_up: bool,
    /// Hit points.
    pub hp: u32,
    /// Spawn time, whole milliseconds.
    pub born_at: f64,
}

impl TankFrame {
    /// Encodes one tank.
    pub fn from_tank(tank: &Tank) -> Self {
        Self {
            id: tank.id,
            side: tank.side,
            level: tank.level,
            color: tank.color,
            direction: tank.direction,
            x: round_position(tank.x),
            y: round_position(tank.y),
            moving: tank.moving,
            visible: tank.visible,
            helmet: tank.helmet_duration > 0.0,
            with_power_up: tank.with_power_up,
            hp: tank.hp,
            born_at: tank.born_at.round(),
        }
    }

    /// Helmet duration the renderer expects: it only tests for a positive value.
    pub fn helmet_duration(&self) -> f64 {
        if self.helmet {
            1.0
        } else {
            0.0
        }
    }

    /// Rebuilds a live tank from the frame.
    pub fn to_tank(&self) -> Tank {
        let mut tank = Tank::new(self.id, self.side, self.x, self.y);
        tank.level = self.level;
        tank.color = self.color;
        tank.direction = self.direction;
        tank.moving = self.moving;
        tank.visible = self.visible;
        tank.helmet_duration = self.helmet_duration();
        tank.with_power_up = self.with_power_up;
        tank.hp = self.hp;
        tank.born_at = self.born_at;
        tank.alive = true;
        tank
    }
}

/// One bullet of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BulletFrame {
    /// Bullet identity.
    pub id: u64,
    /// Left edge, two decimals.
    pub x: f64,
    /// Top edge, two decimals.
    pub y: f64,
}

/// One explosion of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExplosionFrame {
    /// Explosion identity.
    pub id: u64,
    /// Horizontal center.
    pub cx: f64,
    /// Vertical center.
    pub cy: f64,
    /// Current shape.
    pub shape: ExplosionShape,
}

/// One power-up of a frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerUpFrame {
    /// Power-up identity.
    pub id: u64,
    /// Kind.
    pub name: PowerUpName,
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Whether it is drawn.
    pub visible: bool,
}

/// One spawn star of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FlickerFrame {
    /// Flicker identity.
    pub id: u64,
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Current shape.
    pub shape: FlickerShape,
}

/// One score popup of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScorePopupFrame {
    /// Popup identity.
    pub id: u64,
    /// Points shown.
    pub score: u32,
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Whether it is drawn.
    pub visible: bool,
}

impl BulletFrame {
    /// Encodes one bullet.
    pub fn from_bullet(bullet: &Bullet) -> Self {
        Self {
            id: bullet.id,
            x: round_position(bullet.x),
            y: round_position(bullet.y),
        }
    }
}

impl ExplosionFrame {
    /// Encodes one explosion.
    pub fn from_explosion(explosion: &Explosion) -> Self {
        Self {
            id: explosion.id,
            cx: round_position(explosion.cx),
            cy: round_position(explosion.cy),
            shape: explosion.shape(),
        }
    }
}

impl PowerUpFrame {
    /// Encodes one power-up.
    pub fn from_power_up(power_up: &PowerUp) -> Self {
        Self {
            id: power_up.id,
            name: power_up.name,
            x: round_position(power_up.x),
            y: round_position(power_up.y),
            visible: power_up.visible,
        }
    }
}

impl FlickerFrame {
    /// Encodes one spawn star.
    pub fn from_flicker(flicker: &Flicker) -> Self {
        Self {
            id: flicker.id,
            x: round_position(flicker.x()),
            y: round_position(flicker.y()),
            shape: flicker.shape(),
        }
    }
}

impl ScorePopupFrame {
    /// Encodes one score popup.
    pub fn from_score_popup(popup: &ScorePopup) -> Self {
        Self {
            id: popup.id,
            score: popup.score,
            x: round_position(popup.x),
            y: round_position(popup.y),
            visible: popup.visible(),
        }
    }
}

/// Full terrain of a stage, sent once per scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapFrame {
    /// Packed brick grid.
    pub bricks: String,
    /// Packed steel grid.
    pub steels: String,
    /// Packed river grid.
    pub rivers: String,
    /// Packed snow grid.
    pub snows: String,
    /// Packed forest grid.
    pub forests: String,
    /// Eagle position in pixels.
    pub eagle: Option<(i32, i32)>,
}

impl MapFrame {
    /// Encodes a terrain map.
    pub fn from_terrain(map: &TerrainMap) -> Self {
        Self {
            bricks: pack_bits(map.brick_cells()),
            steels: pack_bits(map.steel_cells()),
            rivers: pack_bits(map.river_cells()),
            snows: pack_bits(map.snow_cells()),
            forests: pack_bits(map.forest_cells()),
            eagle: map.eagle().map(|eagle| (eagle.x as i32, eagle.y as i32)),
        }
    }
}

/// Brick and steel change within a stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainDelta {
    /// Packed brick grid.
    pub bricks: String,
    /// Packed steel grid.
    pub steels: String,
}

/// Everything needed to draw one battle frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneFrame {
    /// Scene generation; a new battle scene increments it.
    pub id: u32,
    /// Scene clock, whole milliseconds.
    pub time: f64,
    /// Whether the eagle was destroyed.
    pub eagle_broken: bool,
    /// Full map, only on a new scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<MapFrame>,
    /// Terrain delta, only when bricks or steels changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<TerrainDelta>,
    /// Tanks on the field.
    pub tanks: Vec<TankFrame>,
    /// Bullets in flight.
    pub bullets: Vec<BulletFrame>,
    /// Explosions.
    pub explosions: Vec<ExplosionFrame>,
    /// Power-ups.
    pub power_ups: Vec<PowerUpFrame>,
    /// Spawn stars.
    pub flickers: Vec<FlickerFrame>,
    /// Score popups.
    pub score_popups: Vec<ScorePopupFrame>,
}

/// One broadcast frame.
///
/// The overlay view and the statistics snapshot are opaque RON texts owned by
/// the presentation layer: `view` absent means unchanged, `statistics` absent
/// means unchanged while `statistics: null` clears the result page.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct FrameMessage {
    /// Scene snapshot, always present as a key but possibly null.
    pub scene: Option<SceneFrame>,
    /// Overlay view, only when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// Statistics page, only when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statistics: Option<Option<String>>,
    /// Sounds played since the previous frame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<SoundName>,
}

/// Encodes a battle scene into frames, sending only what changed.
#[derive(Debug, Default)]
pub struct SceneEncoder {
    scene: Option<(usize, u32)>,
    scene_id: u32,
    terrain_version: Option<u32>,
}

impl SceneEncoder {
    /// Creates an encoder that has seen no scene.
    pub fn new() -> Self {
        Self::default()
    }

    /// Encodes the current scene, `None` when there is none.
    ///
    /// A different scene object increments the id and includes the full map;
    /// the same scene with a changed terrain version includes the brick and
    /// steel delta.
    pub fn encode(&mut self, scene: Option<&BattleScene>) -> Option<SceneFrame> {
        let scene = scene?;
        let map = &scene.world.terrain;
        let mut frame = SceneFrame {
            id: self.scene_id,
            time: scene.time.round(),
            eagle_broken: map.eagle_broken(),
            map: None,
            terrain: None,
            tanks: scene
                .world
                .tanks
                .iter()
                .filter(|tank| tank.alive)
                .map(TankFrame::from_tank)
                .collect(),
            bullets: scene
                .world
                .bullets
                .iter()
                .map(BulletFrame::from_bullet)
                .collect(),
            explosions: scene
                .world
                .explosions
                .iter()
                .map(ExplosionFrame::from_explosion)
                .collect(),
            power_ups: scene
                .world
                .power_ups
                .iter()
                .map(PowerUpFrame::from_power_up)
                .collect(),
            flickers: scene
                .flickers()
                .iter()
                .map(FlickerFrame::from_flicker)
                .collect(),
            score_popups: scene
                .world
                .score_popups
                .iter()
                .map(ScorePopupFrame::from_score_popup)
                .collect(),
        };
        let identity = (std::ptr::from_ref(scene) as usize, scene.stage_number);
        if self.scene != Some(identity) {
            self.scene = Some(identity);
            self.scene_id += 1;
            frame.id = self.scene_id;
            frame.map = Some(MapFrame::from_terrain(map));
            self.terrain_version = Some(map.version());
            tracing::debug!(id = self.scene_id, "full scene map encoded");
        } else if self.terrain_version != Some(map.version()) {
            frame.terrain = Some(TerrainDelta {
                bricks: pack_bits(map.brick_cells()),
                steels: pack_bits(map.steel_cells()),
            });
            self.terrain_version = Some(map.version());
            tracing::debug!(version = map.version(), "terrain delta encoded");
        }
        Some(frame)
    }
}

/// Guest-side reconstruction of a scene from frames.
#[derive(Debug, Default)]
pub struct SceneMirror {
    /// Adopted scene id.
    pub id: u32,
    /// Terrain, `None` until the first full map.
    pub map: Option<TerrainMap>,
    /// Scene clock.
    pub time: f64,
    /// Whether the eagle was destroyed.
    pub eagle_broken: bool,
    /// Tanks.
    pub tanks: Vec<TankFrame>,
    /// Bullets.
    pub bullets: Vec<BulletFrame>,
    /// Explosions.
    pub explosions: Vec<ExplosionFrame>,
    /// Power-ups.
    pub power_ups: Vec<PowerUpFrame>,
    /// Spawn stars.
    pub flickers: Vec<FlickerFrame>,
    /// Score popups.
    pub score_popups: Vec<ScorePopupFrame>,
}

impl SceneMirror {
    /// Applies one scene frame.
    ///
    /// A full map rebuilds the terrain and adopts the id. A frame of another
    /// id, or any frame before the first map, is dropped entirely. Terrain
    /// deltas bump the map version once, then the eagle flag, time and entity
    /// arrays are replaced.
    pub fn apply(&mut self, frame: Option<&SceneFrame>) {
        let Some(frame) = frame else {
            return;
        };
        if let Some(map) = &frame.map {
            let mut bricks = vec![false; N_BRICK * N_BRICK];
            let mut steels = vec![false; N_STEEL * N_STEEL];
            let mut rivers = vec![false; N_RIVER * N_RIVER];
            let mut snows = vec![false; N_SNOW * N_SNOW];
            let mut forests = vec![false; N_FOREST * N_FOREST];
            unpack_bits(&map.bricks, &mut bricks);
            unpack_bits(&map.steels, &mut steels);
            unpack_bits(&map.rivers, &mut rivers);
            unpack_bits(&map.snows, &mut snows);
            unpack_bits(&map.forests, &mut forests);
            let eagle = map.eagle.map(|(x, y)| Point {
                x: f64::from(x),
                y: f64::from(y),
            });
            self.map = Some(TerrainMap::from_layers(
                bricks, steels, rivers, snows, forests, eagle,
            ));
            self.id = frame.id;
        }
        let Some(map) = &mut self.map else {
            return;
        };
        if frame.id != self.id {
            tracing::debug!(id = frame.id, expected = self.id, "frame dropped");
            return;
        }
        if let Some(terrain) = &frame.terrain {
            let mut bricks = vec![false; N_BRICK * N_BRICK];
            let mut steels = vec![false; N_STEEL * N_STEEL];
            unpack_bits(&terrain.bricks, &mut bricks);
            unpack_bits(&terrain.steels, &mut steels);
            map.apply_dynamic_terrain(&bricks, &steels);
        }
        map.set_eagle_broken(frame.eagle_broken);
        self.eagle_broken = frame.eagle_broken;
        self.time = frame.time;
        self.tanks = frame.tanks.clone();
        self.bullets = frame.bullets.clone();
        self.explosions = frame.explosions.clone();
        self.power_ups = frame.power_ups.clone();
        self.flickers = frame.flickers.clone();
        self.score_popups = frame.score_popups.clone();
    }
}

/// Maximum sounds kept while waiting for playback.
pub const SOUND_BACKLOG: usize = 8;

/// Everything the guest has received, updated on arrival and read by the
/// render loop.
#[derive(Debug, Default)]
pub struct FrameMirror {
    /// Latest scene state.
    pub scene: SceneMirror,
    /// Overlay view, if one was sent.
    pub view: Option<String>,
    /// Statistics page, if one was sent.
    pub statistics: Option<String>,
    /// Pending sound names.
    pub sounds: Vec<SoundName>,
    /// Number of frames received, the dirty counter of the render loop.
    pub frames: u64,
}

impl FrameMirror {
    /// Applies one frame message.
    pub fn apply(&mut self, message: &FrameMessage) {
        self.frames += 1;
        self.scene.apply(message.scene.as_ref());
        if let Some(view) = &message.view {
            self.view = Some(view.clone());
        }
        if let Some(statistics) = &message.statistics {
            self.statistics = statistics.clone();
        }
        self.sounds.extend(message.sounds.iter().cloned());
        if self.sounds.len() > SOUND_BACKLOG {
            let excess = self.sounds.len() - SOUND_BACKLOG;
            self.sounds.drain(0..excess);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/frame.rs"]
mod tests;
