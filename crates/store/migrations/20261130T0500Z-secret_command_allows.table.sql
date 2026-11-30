-- The commands a Requests environment's secrets run, asked of the person or allowed by him, one row
-- per environment. An allow stands only for the commands as they read when he allowed them, so a
-- changed command asks again. Additive. docs/concepts/requests.md, *Command secrets*.
CREATE TABLE secret_command_allows (
    -- The repository's key, `owner--name`, as a secret's Keychain account starts.
    repository  TEXT NOT NULL,
    environment TEXT NOT NULL,
    -- Each command as he is shown it, one a line, in the order the environment writes them.
    commands    TEXT NOT NULL,
    -- `asked` or `allowed`.
    state       TEXT NOT NULL,
    -- The Job whose send asked: the one whose Needs you holds the ask.
    session_id  TEXT NOT NULL,
    raised_at   TEXT NOT NULL,
    allowed_at  TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (repository, environment)
) STRICT;
