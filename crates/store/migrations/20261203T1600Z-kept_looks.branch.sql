-- The branch a look was approved on, so a pull request is compared only with the looks of its own branch.
-- Empty for a look kept before, and for one whose build's commit no branch of the slot held. Additive.
ALTER TABLE kept_looks ADD COLUMN branch TEXT;
