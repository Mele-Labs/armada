-- The model an actual turn reported, apart from the model selected at launch.
CREATE TABLE session_effective_models (
    session_id TEXT NOT NULL,
    harness TEXT NOT NULL,
    model TEXT NOT NULL,
    PRIMARY KEY (session_id, harness)
) STRICT;
