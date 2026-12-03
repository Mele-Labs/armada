-- The one line the agent signed off with when it called `all_done`, NULL for a claim kept without one. It goes with
-- the row when the claim stops standing. Additive.
ALTER TABLE session_done ADD COLUMN sign_off TEXT;
