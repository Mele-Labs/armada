//! A project's catalog moved whole to another project, or the part of it that is another repository's taken out. Fleet
//! decides which; this keeps the rows. `docs/concepts/feature-catalog.md`, *Whose features they are*.

use std::collections::BTreeSet;

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// Every table that keeps part of a project's catalog under its `project` column.
const CATALOG: [&str; 19] = [
    "feature_areas",
    "features",
    "feature_aliases",
    "feature_proposals",
    "feature_pictures",
    "feature_doc_drift",
    "feature_doc_gone",
    "feature_upkeep",
    "catalog_rules",
    "glossary_terms",
    "glossary_seeded",
    "librarian_runs",
    "librarian_check_calls",
    "librarian_ask_calls",
    "system_librarian",
    "system_additions",
    "sub_projects",
    "test_cases",
    "uat_rounds",
];

/// What a feature's id keys, taken out with it.
const OF_FEATURE: [&str; 8] =
    ["feature_paths", "feature_sections", "feature_links", "feature_job_files", "feature_job_named", "feature_doc_checks", "feature_handoffs", "feature_pictures"];

/// The `armada_meta` key that says the one repair of the catalog ran, and when.
const REPAIRED: &str = "catalog_repaired_at";

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

impl Store {
    /// Every id a feature, an area or a glossary term is kept under.
    pub fn catalog_projects(&self) -> Result<Vec<String>, WriteError> {
        let doing = "reading the projects that hold a catalog";
        let mut statement = self
            .conn
            .prepare("SELECT project FROM features UNION SELECT project FROM feature_areas UNION SELECT project FROM glossary_terms ORDER BY 1")
            .map_err(failed(doing))?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0)).map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// `from`'s whole catalog moved to `to`, **only where `to` holds no feature**; answers whether it moved. A row `to`
    /// already keeps under the same key stays `to`'s, and the one under `from` is left where it was.
    pub fn catalog_moved(&mut self, from: &str, to: &str) -> Result<bool, WriteError> {
        let doing = "moving a project's catalog";
        if from == to {
            return Ok(false);
        }
        let tx = self.conn.transaction().map_err(failed(doing))?;
        let held = tx.query_row("SELECT 1 FROM features WHERE project = ?1 LIMIT 1", [to], |_| Ok(())).optional().map_err(failed(doing))?;
        if held.is_some() {
            return Ok(false);
        }
        for table in CATALOG {
            tx.execute(&format!("UPDATE OR IGNORE {table} SET project = ?2 WHERE project = ?1"), params![from, to]).map_err(failed(doing))?;
        }
        tx.commit().map_err(failed(doing))?;
        Ok(true)
    }

    /// Features `ids` taken out of `project`'s catalog with what each keeps, and each area one of them was in that holds
    /// no feature after. Answers how many features and areas went; an id `project` does not hold is passed over.
    pub fn features_removed(&mut self, project: &str, ids: &[String]) -> Result<(usize, usize), WriteError> {
        let doing = "taking features out of a project's catalog";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        let mut areas = BTreeSet::new();
        let mut features = 0;
        for id in ids {
            let found: Option<(String, String)> = tx
                .query_row("SELECT slug, area FROM features WHERE id = ?1 AND project = ?2", params![id, project], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()
                .map_err(failed(doing))?;
            let Some((slug, area)) = found else { continue };
            for table in OF_FEATURE {
                tx.execute(&format!("DELETE FROM {table} WHERE feature_id = ?1"), [id]).map_err(failed(doing))?;
            }
            for table in ["feature_upkeep", "feature_proposals", "feature_aliases"] {
                tx.execute(&format!("DELETE FROM {table} WHERE project = ?1 AND slug = ?2"), params![project, slug]).map_err(failed(doing))?;
            }
            tx.execute(
                "DELETE FROM story_ask_features WHERE slug = ?2 AND ask_id IN (SELECT ask_id FROM story_asks WHERE project = ?1)",
                params![project, slug],
            )
            .map_err(failed(doing))?;
            tx.execute("DELETE FROM features WHERE id = ?1", [id]).map_err(failed(doing))?;
            features += 1;
            areas.insert(area);
        }
        let mut emptied = 0;
        for area in &areas {
            emptied += tx
                .execute(
                    "DELETE FROM feature_areas WHERE project = ?1 AND slug = ?2 AND NOT EXISTS (SELECT 1 FROM features WHERE project = ?1 AND area = ?2)",
                    params![project, area],
                )
                .map_err(failed(doing))?;
        }
        tx.commit().map_err(failed(doing))?;
        Ok((features, emptied))
    }

    /// The glossary terms a seed kept for `project`, and the mark that it was seeded, taken out. A term a Job wrote stays.
    /// Answers how many terms went.
    pub fn glossary_seed_removed(&mut self, project: &str) -> Result<usize, WriteError> {
        let doing = "taking a project's glossary seed out";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        let terms = tx
            .execute("DELETE FROM glossary_terms WHERE project = ?1 AND job = ?2", params![project, crate::glossary::SEED_JOB])
            .map_err(failed(doing))?;
        tx.execute("DELETE FROM glossary_seeded WHERE project = ?1", [project]).map_err(failed(doing))?;
        tx.commit().map_err(failed(doing))?;
        Ok(terms)
    }

    /// Whether the one repair of the catalog ran on this store.
    pub fn catalog_repaired(&self) -> Result<bool, WriteError> {
        self.conn
            .query_row("SELECT 1 FROM armada_meta WHERE key = ?1", [REPAIRED], |_| Ok(()))
            .optional()
            .map(|found| found.is_some())
            .map_err(failed("reading whether the catalog was repaired"))
    }

    /// Keep that the one repair of the catalog ran, at `at`. A second keep changes nothing.
    pub fn keep_catalog_repaired(&mut self, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute("INSERT OR IGNORE INTO armada_meta (key, value) VALUES (?1, ?2)", params![REPAIRED, at])
            .map(drop)
            .map_err(failed("keeping that the catalog was repaired"))
    }
}
