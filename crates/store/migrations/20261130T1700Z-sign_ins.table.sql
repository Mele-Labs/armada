-- Each test-account sign-in a Job made or asked for, so Review lists every one and a login that
-- fails over and over does not hide behind the retries. Names and outcomes only, never a secret.
-- Additive. docs/concepts/requests.md, *Signing in*.
CREATE TABLE sign_ins (
    session_id  TEXT NOT NULL,
    environment TEXT NOT NULL,
    account     TEXT NOT NULL,
    -- `fleet`, `agent` or `person`.
    by          TEXT NOT NULL,
    -- `signed_in`, `failed`, `typed` or `asked`.
    outcome     TEXT NOT NULL,
    -- 1 where a session ended and this signed in again.
    again       INTEGER NOT NULL DEFAULT 0,
    -- Where it stopped and why, where it did not sign in. Empty otherwise.
    why         TEXT NOT NULL DEFAULT '',
    at          TEXT NOT NULL,
    -- When the person answered an `asked` one: its Needs you item stands while this is empty.
    settled_at  TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX sign_ins_by_session ON sign_ins (session_id, at);
