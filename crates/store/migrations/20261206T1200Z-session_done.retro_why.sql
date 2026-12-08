-- Fleet's words for why the retro a done claim started was not kept, beside `retro` = `failed`. NULL on a retro
-- that is pending or written, and on a claim kept before this. It goes with the row when the claim stops standing.
-- Additive.
ALTER TABLE session_done ADD COLUMN retro_why TEXT;
