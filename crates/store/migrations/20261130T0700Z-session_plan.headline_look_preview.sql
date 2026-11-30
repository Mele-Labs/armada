-- A plan's one-sentence headline and its one line of what the person will see, a group's line of what he
-- will look at when it stops for him, whether its you_approved gate is the Ready to try preview, and how
-- many times the Job offered its branch for the preview while that group was the first open one. A plan
-- kept before this reads none of them. Additive: the text columns are NULL and the others default to 0.
ALTER TABLE session_plan ADD COLUMN headline TEXT;
ALTER TABLE session_plan ADD COLUMN you_see TEXT;
ALTER TABLE session_plan_groups ADD COLUMN look TEXT;
ALTER TABLE session_plan_groups ADD COLUMN preview INTEGER NOT NULL DEFAULT 0;
ALTER TABLE session_plan_groups ADD COLUMN rounds INTEGER NOT NULL DEFAULT 0;
