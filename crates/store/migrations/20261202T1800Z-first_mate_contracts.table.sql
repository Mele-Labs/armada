-- Each project's first mate contract, one row a project: whether it is on, and the contract whole as the wire spells it
-- (`ipc::FirstMateContract`), which Fleet reads and writes and nothing here takes apart. Only the person's own route
-- writes it (`save_first_mate`), so the first mate cannot change its own switches. No foreign key. Additive.
-- .armada/documents/first-mate.html, *Its contract and how it learns*.
CREATE TABLE first_mate_contracts (
    project     TEXT PRIMARY KEY,
    switched_on INTEGER NOT NULL DEFAULT 0,
    contract    TEXT NOT NULL,
    saved_at    TEXT NOT NULL
) STRICT;
