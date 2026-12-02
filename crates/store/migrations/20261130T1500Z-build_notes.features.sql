-- The slugs of the features a try serves, as the offer named them: a JSON list. A note kept before this
-- reads none. Additive: the column defaults to an empty list.
ALTER TABLE build_notes ADD COLUMN features TEXT NOT NULL DEFAULT '[]';
