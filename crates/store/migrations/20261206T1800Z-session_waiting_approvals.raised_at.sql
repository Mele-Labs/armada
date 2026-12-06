-- When the thing he approved was raised: an agent's item as it began to wait, a Ready to try card as the Job
-- offered it, a Keep as the card of the branch it kept. A `you_approved` gate closes on his Approve only when
-- what he approved was raised after the group opened (armada-u25a). An Approve kept before this reads NULL,
-- and a gate reads the time he pressed it. Additive: the column is NULL.
ALTER TABLE session_waiting_approvals ADD COLUMN raised_at TEXT;
