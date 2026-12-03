-- What Fleet has done for a project's first mate today, so it is done once a day: the daily retro it woke it for, and the
-- word that it is past its daily token cap. `day` is the local date it was done on, `YYYY-MM-DD`; a mark of another
-- day is not today's. One row per project and kind. No foreign key. Additive.
CREATE TABLE first_mate_day_marks (
    project TEXT NOT NULL,
    kind    TEXT NOT NULL,
    day     TEXT NOT NULL,
    PRIMARY KEY (project, kind)
) STRICT, WITHOUT ROWID;
