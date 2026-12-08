-- The held start a first mate's `settle_start` act settled, by id, so his Undo of a fold, a drop or a queue holds that start
-- again. Empty for every other act. Additive: an act kept before this names no start.
ALTER TABLE first_mate_acts ADD COLUMN start TEXT;
