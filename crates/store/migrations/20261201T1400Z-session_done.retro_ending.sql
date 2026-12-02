-- What Fleet keeps of a Job's done claim beside its instant and summary. `retro` is where the retro the
-- claim started stands: `pending`, `written` or `failed`, NULL on a claim kept before claims asked for one.
-- `ending` is when the person answered Yes while a pull request of the Job was still open: the Job ends
-- once none is. Both go with the row when the claim stops standing. Additive: both are NULL.
ALTER TABLE session_done ADD COLUMN retro TEXT;
ALTER TABLE session_done ADD COLUMN ending TEXT;
