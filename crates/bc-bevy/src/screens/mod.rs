//! Screens of the UI shell.
//!
//! The native app dispatches screens from an in-process route state instead
//! of a browser URL; the route table, defaults and canonical redirects follow
//! the original.

pub mod choose;
pub mod route;
pub mod title;

use bevy::prelude::*;

pub use route::{Route, RouteHistory};

/// Navigation state of the UI shell.
#[derive(Debug, Clone, Copy, Default)]
pub struct NavigationPlugin;

impl Plugin for NavigationPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(RouteHistory::default());
    }
}
