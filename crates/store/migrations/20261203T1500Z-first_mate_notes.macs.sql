-- A note that crosses between his Macs. `to_mac` is set on the Mac it was made on, naming the Mac whose first mate it was
-- sent to: the Mac holding the shared project. `from_mac` is set on that Mac, naming the Mac it was made on, so what its
-- first mate does with it crosses back. Both are empty for a note held for this Mac's own first mate. Additive.
ALTER TABLE first_mate_notes ADD COLUMN from_mac TEXT;
ALTER TABLE first_mate_notes ADD COLUMN to_mac TEXT;
