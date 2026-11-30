//! The migrations after the first, run forward over a file an earlier build
//! left behind.
//!
//! A version 1 file is built here the way the world would produce one — by
//! running the first migration and nothing else. The Job tables stay in the
//! schema and nothing reads them, so what is held here is that a file at an
//! old version reaches the current one, and that a table a later migration
//! added works once it has.

use rusqlite::Connection;

use crate::migrations::{MIGRATIONS, SCHEMA_VERSION_KEY};
use crate::tests::{at, TempDir};
use crate::{PortClaim, PortClaimant, Store, KNOWN_SCHEMA_VERSION};

/// A file at version 1 and nothing later.
fn version_one(dir: &TempDir) {
    let conn = Connection::open(dir.db()).expect("a file to put version 1 in");
    conn.execute_batch(MIGRATIONS[0].sql)
        .expect("the first migration is the whole of version 1");
    conn.execute(
        "INSERT INTO armada_meta (key, value) VALUES (?1, '1')",
        (SCHEMA_VERSION_KEY,),
    )
    .expect("recorded as version 1");
}

#[test]
fn a_version_one_file_is_brought_forward_rather_than_refused() {
    let dir = TempDir::new();
    version_one(&dir);

    let store = Store::open(&dir.db()).expect("a version 1 file opens and is migrated");
    assert_eq!(recorded_version(&store), KNOWN_SCHEMA_VERSION.to_string());
}

/// How many names the file has applied, as a string so it compares with
/// [`KNOWN_SCHEMA_VERSION`].
pub(super) fn recorded_version(store: &Store) -> String {
    store
        .conn
        .query_row("SELECT count(*) FROM armada_migrations", [], |row| {
            row.get::<_, i64>(0)
        })
        .expect("the applied names")
        .to_string()
}

/// A file at version 44, `main`'s shipped schema before `port_claims`. A file
/// already migrated to 44 by an earlier build must still find its next
/// migration where it left off, not have one inserted underneath it.
fn version_forty_four(dir: &TempDir) {
    let conn = Connection::open(dir.db()).expect("a file to put version 44 in");
    for migration in &MIGRATIONS[..44] {
        conn.execute_batch(migration.sql).expect("a migration");
    }
    conn.execute(
        "INSERT INTO armada_meta (key, value) VALUES (?1, '44')",
        (SCHEMA_VERSION_KEY,),
    )
    .expect("recorded as version 44");
}

/// A store already at `main`'s shipped schema version migrates forward to
/// include `port_claims`, and the table it adds works once it has.
#[test]
fn a_store_at_version_forty_four_migrates_forward_to_port_claims() {
    let dir = TempDir::new();
    version_forty_four(&dir);

    let mut store = Store::open(&dir.db()).expect("a version 44 file opens and is migrated");
    assert_eq!(
        recorded_version(&store),
        KNOWN_SCHEMA_VERSION.to_string(),
        "migrated all the way, not stopped at 44"
    );

    let claim = PortClaim {
        claimant: PortClaimant::Checkout(String::from("/repos/one")),
        base: 41_000,
        width: 8,
        claimed_at: at("2026-08-26T09:00:00.000Z"),
    };
    store.claim_port_span(&claim).expect("port_claims exists");
    assert_eq!(
        store
            .port_span_for_checkout("/repos/one")
            .expect("the read succeeds"),
        Some(claim)
    );
}

const FROM_SAVED: &str = "limit_changes_from_saved.table";

/// A current file with `from_saved`'s migration taken off the record, and the
/// column dropped too unless `keep_column`.
fn without_from_saved_recorded(dir: &TempDir, keep_column: bool) {
    drop(Store::open(&dir.db()).expect("a fresh store"));
    let conn = Connection::open(dir.db()).expect("the file");
    conn.execute("DELETE FROM armada_migrations WHERE name = ?1", (FROM_SAVED,))
        .expect("the record removed");
    if !keep_column {
        conn.execute_batch("ALTER TABLE limit_changes DROP COLUMN from_saved")
            .expect("the column dropped");
    }
}

fn has_from_saved(store: &Store) -> bool {
    store
        .conn
        .query_row(
            "SELECT count(*) FROM pragma_table_info('limit_changes') WHERE name = 'from_saved'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .expect("the columns")
        == 1
}

/// The vitals migration briefly made `from_saved` itself, so a file that ran
/// it has the column without the migration that adds it on record.
#[test]
fn a_store_that_already_has_from_saved_opens_and_records_its_migration() {
    let dir = TempDir::new();
    without_from_saved_recorded(&dir, true);

    let store = Store::open(&dir.db()).expect("the column already there is not a refusal");
    assert!(has_from_saved(&store));
    assert_eq!(recorded_version(&store), KNOWN_SCHEMA_VERSION.to_string());
}

#[test]
fn a_store_without_from_saved_still_gets_it() {
    let dir = TempDir::new();
    without_from_saved_recorded(&dir, false);

    let store = Store::open(&dir.db()).expect("the column is added");
    assert!(has_from_saved(&store));
    assert_eq!(recorded_version(&store), KNOWN_SCHEMA_VERSION.to_string());
}

#[test]
fn only_a_migration_of_nothing_but_added_columns_is_read_as_one() {
    use crate::migrations::added_columns;
    let pair = |t: &str, c: &str| (t.to_string(), c.to_string());
    assert_eq!(
        added_columns("-- why\nALTER TABLE t ADD COLUMN a INTEGER;\nalter table \"u\" add b TEXT;"),
        Some(vec![pair("t", "a"), pair("u", "b")])
    );
    assert_eq!(
        added_columns("ALTER TABLE t ADD COLUMN a INTEGER; CREATE TABLE v (x INTEGER);"),
        None
    );
    assert_eq!(added_columns("ALTER TABLE t RENAME COLUMN a TO b;"), None);
    assert_eq!(added_columns("-- nothing"), None);
}
