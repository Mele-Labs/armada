-- The first mate's reading of an agent's item, kept with the item: its one-line read, the Jobs it is about as ids one a
-- line, and the feature catalog area it judged the item in, each empty where the item names none. Kept on the open item
-- and on the closed one, so a restart and a reopen keep them. Additive: a row kept before this reads as naming none.
-- docs/concepts/session/waiting-on-the-person.md.
ALTER TABLE session_waiting ADD COLUMN reading TEXT NOT NULL DEFAULT '';
ALTER TABLE session_waiting ADD COLUMN about_jobs TEXT NOT NULL DEFAULT '';
ALTER TABLE session_waiting ADD COLUMN area TEXT NOT NULL DEFAULT '';
ALTER TABLE session_waiting_dismissed ADD COLUMN reading TEXT NOT NULL DEFAULT '';
ALTER TABLE session_waiting_dismissed ADD COLUMN about_jobs TEXT NOT NULL DEFAULT '';
ALTER TABLE session_waiting_dismissed ADD COLUMN area TEXT NOT NULL DEFAULT '';
