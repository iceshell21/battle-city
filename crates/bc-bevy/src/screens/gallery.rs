//! Gallery screen: tab model and per-tab pixel content.
//!
//! Every tab is a small showcase of already rendered game elements. Switching
//! tabs remounts the tab content, so the statistics animation and any other
//! per-tab state start over.

use bc_core::demo::FireDemo;
use bc_core::entities::Tank;
use bc_core::statistics::{LevelCounts, StatisticsAnimation};
use bc_core::types::{Direction, TankColor, TankLevel, TankSide};
use bevy::prelude::*;

use crate::render::atlas::{MissingTexture, SpriteAtlas};
use crate::render::draw::PixelCanvas;
use crate::render::effects::{explosion_key, flicker_key};
use crate::render::hud::{render_hud, BlinkState, HudView};
use crate::render::preview::render_terrain_layers;
use crate::render::tank::{tank_color, TankIcon};
use crate::render::text::{draw_text, draw_text_half, draw_wrapped_text, DEFAULT_LINE_SPACING};
use crate::render::ui::{draw_editor_grid, TextButton};
use crate::screens::gameover::render_gameover;
use crate::screens::pause::{bound_key_label, MenuKey};
use crate::screens::route::GalleryTab;
use crate::screens::statistics::{render_statistics, StatisticsView};
use crate::screens::title::{
    about_build, about_version, render_title_content, TitleView, GRAY_TEXT, PROJECT_URL,
};
use crate::store::{GameResult, LastGame, UiStore};

/// Pink of the tab titles.
const TITLE_PINK: Color = Color::srgb_u8(0xdd, 0x26, 0x64);
/// Orange of the text specimen.
const SPECIMEN_ORANGE: Color = Color::srgb_u8(0xfe, 0xac, 0x4e);
/// Gray of the tab labels.
const TAB_GRAY: Color = Color::srgb_u8(0x99, 0x99, 0x99);
/// Dim gray of the inactive tab labels.
const TAB_DIM: Color = Color::srgb_u8(0x44, 0x44, 0x44);
/// Green of the repository button.
const GITHUB_GREEN: Color = Color::srgb_u8(0x9e, 0xd0, 0x46);
/// NES gray of the HUD panel.
const PANEL_GRAY: Color = Color::srgb_u8(0x75, 0x75, 0x75);
/// First line of the info tab.
const INFO_FIRST: &str = "this remake version is coded";
/// Byline before the repository button.
const INFO_BYLINE: &str = "by contributors on ";
/// Welcome line of the info tab.
const INFO_WELCOME: &str = "welcome fork and star.";
/// Power-up atlas keys in display order.
const POWER_UP_KEYS: [&str; 6] = [
    "powerup/tank",
    "powerup/star",
    "powerup/grenade",
    "powerup/timer",
    "powerup/helmet",
    "powerup/shovel",
];
/// Score atlas keys in display order.
const SCORE_KEYS: [&str; 5] = [
    "score/100",
    "score/200",
    "score/300",
    "score/400",
    "score/500",
];

/// X of a tab label in the half-scale bottom navigation.
pub fn nav_x(tab: GalleryTab) -> i32 {
    match tab {
        GalleryTab::Tanks => 0,
        GalleryTab::Texts => 24,
        GalleryTab::Fire => 48,
        GalleryTab::Misc => 68,
        GalleryTab::TitleScene => 88,
        GalleryTab::Statistics => 136,
        GalleryTab::Gameover => 180,
        GalleryTab::Info => 216,
    }
}

/// One header button of the gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderButton {
    /// Label text.
    pub label: &'static str,
    /// X relative to the header origin (64, 8).
    pub x: i32,
    /// Whether the button reacts.
    pub enabled: bool,
}

/// Header buttons: previous, next and back.
pub fn header_buttons(tab: GalleryTab) -> [HeaderButton; 3] {
    let index = GalleryTab::ALL
        .iter()
        .position(|candidate| *candidate == tab)
        .unwrap_or(0);
    [
        HeaderButton {
            label: "prev",
            x: 0,
            enabled: index > 0,
        },
        HeaderButton {
            label: "next",
            x: 40,
            enabled: index + 1 < GalleryTab::ALL.len(),
        },
        HeaderButton {
            label: "back",
            x: 80,
            enabled: true,
        },
    ]
}

/// What a gallery key asks the caller to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GalleryAction {
    /// Nothing to do.
    #[default]
    None,
    /// Show another tab.
    Tab(GalleryTab),
    /// Leave the gallery.
    Back,
}

/// Gallery state of one visit.
pub struct Gallery {
    tab: GalleryTab,
    statistics: Option<StatisticsAnimation>,
    fire: Option<FireDemo>,
}

impl Gallery {
    /// Creates the gallery on a tab with freshly mounted content.
    pub fn new(tab: GalleryTab) -> Self {
        let mut gallery = Self {
            tab,
            statistics: None,
            fire: None,
        };
        gallery.remount();
        gallery
    }

    /// Current tab.
    pub fn tab(&self) -> GalleryTab {
        self.tab
    }

    /// Previous tab, if any.
    pub fn previous(&self) -> Option<GalleryTab> {
        let index = GalleryTab::ALL
            .iter()
            .position(|candidate| *candidate == self.tab)?;
        index.checked_sub(1).map(|index| GalleryTab::ALL[index])
    }

    /// Next tab, if any.
    pub fn next(&self) -> Option<GalleryTab> {
        let index = GalleryTab::ALL
            .iter()
            .position(|candidate| *candidate == self.tab)?;
        GalleryTab::ALL.get(index + 1).copied()
    }

    /// Switches tabs, remounting the content; false when unchanged.
    pub fn switch(&mut self, tab: GalleryTab) -> bool {
        if self.tab == tab {
            return false;
        }
        self.tab = tab;
        self.remount();
        bevy::log::debug!(?tab, "gallery tab switched");
        true
    }

    /// Rebuilds the per-tab state, resetting demos and animations.
    fn remount(&mut self) {
        self.statistics = (self.tab == GalleryTab::Statistics).then(statistics_animation);
        self.fire = (self.tab == GalleryTab::Fire).then(FireDemo::new);
    }

    /// Statistics animation of the statistics tab.
    pub fn statistics(&self) -> Option<&StatisticsAnimation> {
        self.statistics.as_ref()
    }

    /// Fire demo of the fire tab.
    pub fn fire(&self) -> Option<&FireDemo> {
        self.fire.as_ref()
    }

    /// Advances the per-tab animations.
    pub fn advance(&mut self, delta: f64) {
        if let Some(animation) = &mut self.statistics {
            animation.advance(delta, || {});
        }
        if let Some(demo) = &mut self.fire {
            demo.step(delta);
        }
    }

    /// Key handling: the fire tab toggles its demo on confirm, then left/right
    /// switch tabs and back leaves.
    pub fn handle_key(&mut self, key: MenuKey) -> GalleryAction {
        if key == MenuKey::Confirm {
            if let Some(demo) = &mut self.fire {
                demo.toggle_pause();
            }
            return GalleryAction::None;
        }
        match key {
            MenuKey::Left => self
                .previous()
                .map_or(GalleryAction::None, GalleryAction::Tab),
            MenuKey::Right => self.next().map_or(GalleryAction::None, GalleryAction::Tab),
            MenuKey::Back => GalleryAction::Back,
            _ => GalleryAction::None,
        }
    }
}

/// Statistics animation shown by the statistics tab.
fn statistics_animation() -> StatisticsAnimation {
    StatisticsAnimation::new(
        String::from("gallery"),
        &[
            LevelCounts {
                basic: 10,
                fast: 4,
                power: 0,
                armor: 1,
            },
            LevelCounts {
                basic: 4,
                fast: 0,
                power: 2,
                armor: 1,
            },
        ],
        vec![false, true],
    )
}

/// One sample tank for the gallery rows.
fn sample_tank(
    side: TankSide,
    level: TankLevel,
    color: TankColor,
    hp: u32,
    with_power_up: bool,
) -> Tank {
    let mut tank = Tank::new(1, side, 0.0, 0.0);
    tank.level = level;
    tank.color = color;
    tank.hp = hp;
    tank.with_power_up = with_power_up;
    tank
}

/// Draws one 2x tank of a row with its time-based color.
fn draw_tank_2x(canvas: &mut PixelCanvas, tank: &Tank, time: f64, x: i32, y: i32) {
    let mut sprite = PixelCanvas::new(16, 16);
    TankIcon {
        side: tank.side,
        level: tank.level,
        color: tank_color(tank, time),
        direction: Direction::Up,
        shape: 0,
    }
    .draw(&mut sprite, 0, 0);
    canvas.blit_upscaled(&sprite, x, y, 2);
}

/// Tanks tab: the four player tanks, four bot tanks, armor hp and power-up.
fn draw_tanks(canvas: &mut PixelCanvas, time: f64) {
    let row = |canvas: &mut PixelCanvas,
               y: i32,
               labels: &[&str],
               side: TankSide,
               color: TankColor,
               hp: u32,
               with_power_up: bool| {
        for (index, label) in labels.iter().enumerate() {
            draw_text(canvas, label, 8, y + 8 + 12 * index as i32, GRAY_TEXT);
        }
        for (index, level) in TankLevel::ALL.into_iter().enumerate() {
            let tank = sample_tank(side, level, color, hp, with_power_up);
            draw_tank_2x(canvas, &tank, time, 64 + 48 * index as i32, y);
        }
    };
    row(
        canvas,
        32,
        &["player", "tanks"],
        TankSide::Player,
        TankColor::Yellow,
        1,
        false,
    );
    row(
        canvas,
        80,
        &["bot", "tanks"],
        TankSide::Bot,
        TankColor::Silver,
        1,
        false,
    );
    for (index, hp) in (1..=4).enumerate() {
        let tank = sample_tank(
            TankSide::Bot,
            TankLevel::Armor,
            TankColor::Silver,
            hp,
            false,
        );
        draw_tank_2x(canvas, &tank, time, 64 + 48 * index as i32, 128);
    }
    for (index, label) in ["armor", "tank", "hp 1-4"].iter().enumerate() {
        draw_text(canvas, label, 8, 128 + 12 * index as i32, GRAY_TEXT);
    }
    row(
        canvas,
        176,
        &["tank", "with", "powerup"],
        TankSide::Bot,
        TankColor::Silver,
        1,
        true,
    );
}

/// Gray of the demo bullets.
const BULLET_GRAY: Color = Color::srgb_u8(0xad, 0xad, 0xad);
/// Red of the paused label.
const PAUSED_RED: Color = Color::srgb_u8(0xdb, 0x2b, 0x00);

/// Fire tab: the demo world shown through two clipped lanes at double size.
fn draw_fire(
    canvas: &mut PixelCanvas,
    gallery: &Gallery,
    atlas: &SpriteAtlas,
    store: &UiStore,
) -> Result<(), MissingTexture> {
    let Some(demo) = gallery.fire() else {
        return Ok(());
    };
    let mut field = PixelCanvas::new(208, 208);
    field.rect(0, 0, 208, 208, Color::BLACK);
    let layers = render_terrain_layers(&demo.world.terrain, atlas)?;
    field.blit(&layers.ground, 0, 0);
    for bullet in demo.world.bullets.iter().filter(|bullet| !bullet.dead) {
        field.rect(
            bullet.x.round() as i32,
            bullet.y.round() as i32,
            3,
            3,
            BULLET_GRAY,
        );
    }
    for tank in &demo.world.tanks {
        TankIcon {
            side: tank.side,
            level: tank.level,
            color: tank_color(tank, demo.time),
            direction: tank.direction,
            shape: 0,
        }
        .draw(&mut field, tank.x.round() as i32, tank.y.round() as i32);
    }
    field.blit(&layers.forest, 0, 0);
    for explosion in &demo.world.explosions {
        if explosion.done {
            continue;
        }
        let sprite = atlas.canvas(explosion_key(explosion.shape()))?;
        let size = sprite.width() as i32;
        field.blit(
            sprite,
            explosion.cx.round() as i32 - size / 2,
            explosion.cy.round() as i32 - size / 2,
        );
    }
    for flicker in &demo.world.flickers {
        let sprite = atlas.canvas(flicker_key(flicker.shape()))?;
        field.blit(
            sprite,
            flicker.x().round() as i32,
            flicker.y().round() as i32,
        );
    }
    for (source_y, screen_y) in [(0, 40), (48, 136)] {
        let mut lane = PixelCanvas::new(112, 32);
        lane.blit_region(&field, 0, 0, (0, source_y, 112, 32));
        canvas.blit_upscaled(&lane, 16, screen_y, 2);
    }
    if demo.paused {
        draw_text(canvas, "paused", 16, 40, PAUSED_RED);
        draw_text(canvas, "paused", 16, 136, PAUSED_RED);
    }
    let hint = format!(
        "Hint: Press {} to pause",
        bound_key_label(store.bindings.players[0].fire)
    );
    draw_text_half(canvas, &hint, 8, 216, GRAY_TEXT);
    bevy::log::debug!(paused = demo.paused, "fire demo drawn");
    Ok(())
}

/// Texts tab: the font specimen at double size.
fn draw_texts(canvas: &mut PixelCanvas) {
    let mut block = PixelCanvas::new(120, 32);
    draw_text(&mut block, "abcdefg", 0, 0, SPECIMEN_ORANGE);
    draw_text(&mut block, "hijklmn", 64, 0, SPECIMEN_ORANGE);
    draw_text(&mut block, "opq rst", 0, 12, SPECIMEN_ORANGE);
    draw_text(&mut block, "uvw xyz", 64, 12, SPECIMEN_ORANGE);
    draw_text(&mut block, "Ⅰ Ⅱ ←-→", 0, 24, SPECIMEN_ORANGE);
    draw_text(&mut block, ":+- .©?", 62, 24, SPECIMEN_ORANGE);
    canvas.blit_upscaled(&block, 8, 64, 2);
}

/// Misc tab: the battle HUD panel, every power-up and every score sprite.
fn draw_misc(canvas: &mut PixelCanvas, atlas: &SpriteAtlas) -> Result<(), MissingTexture> {
    draw_text(canvas, "HUD", 16, 32, GRAY_TEXT);
    draw_text_half(canvas, "head up display", 16, 42, GRAY_TEXT);
    canvas.rect(16, 48, 20, 132, PANEL_GRAY);
    let view = HudView {
        hud_visible: true,
        remaining_bots: 17,
        lives: vec![3, 1],
        autopilot: vec![false, true],
        ..HudView::default()
    };
    let overlay = render_hud(&view, BlinkState::ALL_VISIBLE);
    canvas.blit_region(&overlay, 16, 48, (232, 24, 16, 112));

    draw_text(canvas, "powerups", 96, 32, GRAY_TEXT);
    for (index, key) in POWER_UP_KEYS.iter().enumerate() {
        let icon = atlas.canvas(key)?;
        canvas.blit_resampled(icon, 96, 48 + 24 * index as i32, 1.5);
    }
    draw_text(canvas, "scores", 176, 32, GRAY_TEXT);
    for (index, key) in SCORE_KEYS.iter().enumerate() {
        let icon = atlas.canvas(key)?;
        canvas.blit_resampled(icon, 176, 48 + 24 * index as i32, 1.5);
    }
    Ok(())
}

/// Title-scene tab: the title content at 0.8 scale.
fn draw_title_scene(
    canvas: &mut PixelCanvas,
    atlas: &SpriteAtlas,
    store: &UiStore,
) -> Result<(), MissingTexture> {
    let title = render_title_content(&TitleView::default(), store, atlas)?;
    canvas.blit_resampled(&title, 25, 32, 0.8);
    Ok(())
}

/// Statistics tab: the animated statistics scene at 0.8 scale.
fn draw_statistics_tab(
    canvas: &mut PixelCanvas,
    gallery: &Gallery,
    atlas: &SpriteAtlas,
) -> Result<(), MissingTexture> {
    let Some(animation) = gallery.statistics() else {
        return Ok(());
    };
    let view = StatisticsView::from_core(animation.view(), vec![1000, 12345], 20000);
    let screen = render_statistics(&view, atlas)?;
    canvas.blit_resampled(&screen, 25, 32, 0.8);
    Ok(())
}

/// Gameover tab: a lost and a cleared game-over panel at 0.45 scale.
fn draw_gameover_tab(
    canvas: &mut PixelCanvas,
    atlas: &SpriteAtlas,
    time: f64,
) -> Result<(), MissingTexture> {
    let samples = [
        (
            8,
            LastGame {
                result: GameResult {
                    stage_name: String::from("12"),
                    scores: vec![12300, 4500],
                    cleared: false,
                    autopilot: vec![false, true],
                },
                new_hi_score: false,
            },
            20000,
        ),
        (
            132,
            LastGame {
                result: GameResult {
                    stage_name: String::from("35"),
                    scores: vec![23400],
                    cleared: true,
                    autopilot: vec![false],
                },
                new_hi_score: true,
            },
            23400,
        ),
    ];
    for (x, sample, hi_score) in samples {
        let screen = render_gameover(&sample, hi_score, time, atlas)?;
        canvas.blit_resampled(&screen, x, 48, 0.45);
    }
    Ok(())
}

/// Info tab: neutral credits, the repository button and the version lines.
fn draw_info(canvas: &mut PixelCanvas) {
    draw_wrapped_text(
        canvas,
        INFO_FIRST,
        8,
        64,
        28,
        DEFAULT_LINE_SPACING,
        Color::WHITE,
    );
    draw_text(canvas, INFO_BYLINE, 8, 76, Color::WHITE);
    draw_text(
        canvas,
        "github.",
        8 + crate::render::text::text_width(INFO_BYLINE),
        76,
        GITHUB_GREEN,
    );
    draw_wrapped_text(
        canvas,
        INFO_WELCOME,
        8,
        104,
        28,
        DEFAULT_LINE_SPACING,
        Color::WHITE,
    );
    draw_text(
        canvas,
        &format!("version {}", about_version()),
        8,
        136,
        GRAY_TEXT,
    );
    draw_text(
        canvas,
        &format!("build {}", about_build()),
        8,
        148,
        GRAY_TEXT,
    );
    bevy::log::debug!(url = PROJECT_URL, "info tab drawn");
}

/// Renders the whole gallery screen.
pub fn render_gallery(
    gallery: &Gallery,
    atlas: &SpriteAtlas,
    store: &UiStore,
    time: f64,
) -> Result<PixelCanvas, MissingTexture> {
    let mut canvas = PixelCanvas::new(256, 240);
    canvas.rect(0, 0, 256, 240, Color::srgb_u8(0x33, 0x33, 0x33));
    draw_editor_grid(&mut canvas, None);
    for button in header_buttons(gallery.tab()) {
        let mut text = TextButton::new(button.label, 64 + button.x, 8);
        text.disabled = !button.enabled;
        text.draw(&mut canvas);
    }
    draw_text(&mut canvas, gallery.tab().name(), 8, 8, TITLE_PINK);
    match gallery.tab() {
        GalleryTab::Tanks => draw_tanks(&mut canvas, time),
        GalleryTab::Texts => draw_texts(&mut canvas),
        GalleryTab::Fire => draw_fire(&mut canvas, gallery, atlas, store)?,
        GalleryTab::Misc => draw_misc(&mut canvas, atlas)?,
        GalleryTab::TitleScene => draw_title_scene(&mut canvas, atlas, store)?,
        GalleryTab::Statistics => draw_statistics_tab(&mut canvas, gallery, atlas)?,
        GalleryTab::Gameover => draw_gameover_tab(&mut canvas, atlas, time)?,
        GalleryTab::Info => draw_info(&mut canvas),
    }
    for tab in GalleryTab::ALL {
        let color = if tab == gallery.tab() {
            TAB_GRAY
        } else {
            TAB_DIM
        };
        draw_text_half(&mut canvas, tab.name(), 8 + nav_x(tab) / 2, 232, color);
    }
    bevy::log::debug!(tab = ?gallery.tab(), "gallery rendered");
    Ok(canvas)
}

#[cfg(test)]
#[path = "../../tests/unit/gallery.rs"]
mod tests;
