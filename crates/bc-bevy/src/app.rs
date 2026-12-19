//! Application bootstrap: plugins, window and fixed-step clock.

use bevy::prelude::*;
use bevy::window::WindowResolution;

use crate::render::{RenderPlugin, FIELD_COLOR, WINDOW_HEIGHT, WINDOW_TITLE, WINDOW_WIDTH};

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
        .add_plugins(RenderPlugin)
        .run();
}
