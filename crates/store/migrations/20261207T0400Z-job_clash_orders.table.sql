-- Two Jobs that write the same files keep an order for each file, not one for the pair: a pair that agreed one order
-- for some files and another for others kept only the last (armada-y9u6). A row is one order between the pair, keyed by
-- `ord`: the session id that lands first, `both` where both go on, `waiting` while it waits on the person. A file is in
-- one row of its pair. `job_clashes` is left as it was, for a build before this one, and its rows are copied here.
-- Additive. docs/concepts/fleet.md, *Claims a Job holds*.
CREATE TABLE job_clash_orders (
    pair_a      TEXT NOT NULL,
    pair_b      TEXT NOT NULL,
    ord         TEXT NOT NULL,
    recorded_by TEXT NOT NULL,
    a_title     TEXT NOT NULL,
    b_title     TEXT NOT NULL,
    files       TEXT NOT NULL,
    standing    TEXT NOT NULL,
    first       TEXT,
    why         TEXT NOT NULL,
    at          TEXT NOT NULL,
    PRIMARY KEY (pair_a, pair_b, ord)
) STRICT;
CREATE INDEX job_clash_orders_by_b ON job_clash_orders (pair_b);
INSERT INTO job_clash_orders (pair_a, pair_b, ord, recorded_by, a_title, b_title, files, standing, first, why, at)
SELECT pair_a, pair_b, CASE WHEN standing = 'waiting' THEN 'waiting' WHEN first IS NULL THEN 'both' ELSE first END,
       recorded_by, a_title, b_title, files, standing, first, why, at
FROM job_clashes;
