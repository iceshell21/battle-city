//! Screens of the UI shell.
//!
//! The native app dispatches screens from an in-process route state instead
//! of a browser URL; the route table, defaults and canonical redirects follow
//! the original.

pub mod battle;
pub mod choose;
pub mod editor;
pub mod gallery;
pub mod gameover;
pub mod options;
pub mod pause;
pub mod route;
pub mod stage_list;
pub mod statistics;
pub mod title;

use bevy::prelude::*;

pub use route::{Route, RouteHistory, ScreenKind};

/// Screen currently displayed.
#[derive(Resource, Debug, PartialEq, Eq)]
pub struct CurrentScreen(pub ScreenKind);

impl Default for CurrentScreen {
    fn default() -> Self {
        Self(ScreenKind::Title)
    }
}

/// Keeps the current screen in sync with the navigation history.
fn sync_current_screen(history: Res<RouteHistory>, mut screen: ResMut<CurrentScreen>) {
    let Some(route) = history.current() else {
        return;
    };
    let next = route.screen();
    if screen.0 != next {
        bevy::log::debug!(?next, "screen changed");
        screen.0 = next;
    }
}

/// Navigation state of the UI shell.
#[derive(Debug, Clone, Copy, Default)]
pub struct NavigationPlugin;

impl Plugin for NavigationPlugin {
    fn build(&self, app: &mut App) {
        let deep_link = std::env::var("BC_ROUTE").ok();
        app.insert_resource(RouteHistory::new(route::initial_route(
            deep_link.as_deref(),
        )))
        .init_resource::<CurrentScreen>()
        .add_systems(Update, sync_current_screen);
    }
}
