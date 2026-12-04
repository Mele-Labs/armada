-- The first mate's record kept its permission hook's calls, which carry every read it makes, and its talk joins as acts,
-- with the call's JSON as their words, until Fleet stopped keeping them (record.rs NOT_ACTS). Those kept before change
-- nothing, so they are dropped: a retro read them as moves he could have undone.
DELETE FROM first_mate_acts WHERE operation IN ('ask_the_person', 'join_talk');
