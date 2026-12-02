//! Settings: an overlay over the app, 90% of the window, opened from the title bar's menu, the macOS menu and
//! ⌘,, and from the project switcher on that project. A port of Classic's System page.

pub mod catalogue;
pub(crate) mod change_band;
pub(crate) mod definition;
mod delete;
mod merge;
pub mod entries;
pub(crate) mod gateway;
mod judges;
mod keyboard;
pub(crate) mod limits;
pub(crate) mod placed;
pub(crate) mod rows;
mod tiles;
mod tuning;
mod sign_in_app;
mod store;
pub mod layout;
pub(crate) mod macs;
pub(crate) mod mock;
mod mock_store;
mod mock_account;
mod account;
mod store_login;
mod mock_workflows;
mod lifecycles;
mod models;
mod mods;
mod prefs;
pub mod overlay;
mod project;
mod review_offer;
mod review_rule;
pub mod screen;
mod theme;
pub mod time;
pub mod motion;
pub(crate) mod view;
pub mod walk;
pub mod ways;
pub(crate) mod wire;
pub(crate) mod workflow_detail;
mod workflows;
mod lanes;

pub use project::SettingsAt;
pub use screen::SettingsScreen;
