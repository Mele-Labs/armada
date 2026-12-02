//! Armada's own catalog, kept by Fleet itself. **The seed is a data file Fleet carries**, `seed/armada.toml`: the
//! areas and features the owner approved on 16 Nov 2026 with their path prefixes and entry points. Fleet applies it through
//! `features_upserted`, so each feature's `added_at` is the moment it was kept and is never rewritten; the earliest across a
//! project is when its library was seeded. `docs/concepts/feature-catalog.md`, *How the catalog grows*.
//!
//! **Once per project, and only for Armada's repository.** Fleet keeps it on its own tick, with the Operator on or off; the Operator's `seed_features` is the same act on his word. A project that holds any feature is refused, and so is one none of
//! whose repositories holds the seed's marker paths. A path the repositories do not hold is left out and named.


use ipc::{AreaSeed, FeatureSeed};


pub const ARMADA: &str = include_str!("seed/armada.toml");

pub const SEEDED: &str = "fleet.feature_seeded";
pub const NOT_FOR: &str = "fleet.seed_not_for_project";
pub const PROJECT: &str = "fleet.feature_project";

/// A seed as its file holds it.
#[derive(Debug, serde::Deserialize)]
pub struct Seed {
    /// Paths that tell a repository is the one this seed describes. All of them are in one repository, or the seed is not for
    /// the project.
    pub marker: Vec<String>,
    #[serde(default)]
    pub areas: Vec<AreaSeed>,
    #[serde(default)]
    pub features: Vec<FeatureSeed>,
    #[serde(default)]
    pub glossary: Vec<GlossarySeed>,
}

/// A term of the seed's glossary, as its file holds it.
#[derive(Debug, serde::Deserialize)]
pub struct GlossarySeed {
    pub term: String,
    pub meaning: String,
    #[serde(default)]
    pub not: Vec<String>,
}

impl Seed {
    /// Armada's own, read from the file compiled in.
    pub fn armada() -> Result<Seed, toml::de::Error> {
        toml::from_str(ARMADA)
    }
}

/// The path of an entry point: `path` or `path:line`.
pub fn path_of(entry: &str) -> &str {
    entry.split(':').next().unwrap_or(entry)
}

