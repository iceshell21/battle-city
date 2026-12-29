//! Application bootstrap: plugins, window and fixed-step clock.

use bevy::prelude::*;
use bevy::window::WindowResolution;

use crate::audio::SoundPlugin;
use crate::input::InputPlugin;
use crate::lan::runtime::LanRuntimePlugin;
use crate::render::{stage, RenderPlugin, FIELD_COLOR, WINDOW_HEIGHT, WINDOW_TITLE, WINDOW_WIDTH};
use crate::screens::battle::BattlePlugin;
use crate::screens::title::TitlePlugin;
use crate::screens::NavigationPlugin;
use crate::store::StorePlugin;

/// Builds and runs the presentation application.
pub fn run() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: String::from(WINDOW_TITLE),
                        resolution: WindowResolution::new(WINDOW_WIDTH, WINDOW_HEIGHT),
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        .insert_resource(ClearColor(FIELD_COLOR))
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .add_systems(Startup, stage::preview_stage)
        .add_plugins((
            RenderPlugin,
            InputPlugin,
            SoundPlugin,
            NavigationPlugin,
            StorePlugin,
            BattlePlugin,
            TitlePlugin,
            LanRuntimePlugin,
            crate::render::ui::UiPlugin,
        ))
        .run();
}
