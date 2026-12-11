-- The findings the owner dismissed from a card of what the review tools left, each in the set it stands in. A
-- dismissed finding is not on the card again while that set stands; a re-run's set finds it afresh. Fleet tells
-- the Job nothing and keeps the merge hold as it was. Additive. docs/concepts/pull-review.md, *Agent runs*.
CREATE TABLE check_finding_dismissals (
    set_id       INTEGER NOT NULL,
    finding      TEXT    NOT NULL,
    dismissed_at TEXT    NOT NULL,
    PRIMARY KEY (set_id, finding)
) STRICT;
