//! Stable destinations shared by the rail, workspace routes, and fixtures.

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Page {
    Projects,
    Design,
    Plugins,
    Pacing,
    Notifications,
    AppSettings,
    Shortcuts,
}

impl Page {
    pub const ALL: [Self; 7] = [
        Self::Projects, Self::Design, Self::Plugins, Self::Pacing, Self::Notifications,
        Self::AppSettings, Self::Shortcuts,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Projects => "projects",
            Self::Design => "design",
            Self::Plugins => "plugins",
            Self::Pacing => "pacing",
            Self::Notifications => "notifications",
            Self::AppSettings => "app-settings",
            Self::Shortcuts => "shortcuts",
        }
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Self::Projects => "foundation.projects",
            Self::Design => "foundation.design",
            Self::Plugins => "foundation.plugins",
            Self::Pacing => "foundation.pacing",
            Self::Notifications => "foundation.notifications",
            Self::AppSettings => "foundation.app_settings",
            Self::Shortcuts => "foundation.shortcuts",
        }
    }

    pub fn rail(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Projects => Some(("Projects", "folder-tree")),
            Self::Design => Some(("Design", "layers")),
            Self::Plugins => Some(("Plugins", "plug")),
            Self::Pacing => Some(("Pacing", "gauge")),
            Self::Notifications => Some(("Notifications", "bell")),
            Self::AppSettings => Some(("App settings", "settings")),
            Self::Shortcuts => None,
        }
    }
}
