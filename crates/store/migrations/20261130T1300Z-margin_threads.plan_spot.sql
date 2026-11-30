-- A margin thread on a line of the Job's plan names the line by the plan's version it was selected in, the group's
-- id (absent for the headline and the You'll see line), the field (headline, you_see, gives, task or look) and a
-- task's title. A page's thread has none: plan_field is NULL. Additive. docs/concepts/document.md, *Margin threads*.
ALTER TABLE margin_threads ADD COLUMN plan_version INTEGER;
ALTER TABLE margin_threads ADD COLUMN plan_group TEXT;
ALTER TABLE margin_threads ADD COLUMN plan_field TEXT;
ALTER TABLE margin_threads ADD COLUMN plan_task TEXT;
