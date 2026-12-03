-- Whether he asked for a first mate's reminder, such as "remind me after lunch", or the first mate set it for its own wake.
-- 1 for his, 0 for its own. Additive: a reminder kept before this reads as the first mate's own.
ALTER TABLE first_mate_reminders ADD COLUMN for_him INTEGER NOT NULL DEFAULT 0;
