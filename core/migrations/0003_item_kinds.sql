-- Bedarfs- and Alternativpositionen: priced, but not part of the sum.

ALTER TABLE items ADD COLUMN kind TEXT NOT NULL DEFAULT 'normal'
    CHECK (kind IN ('normal', 'optional', 'optional_counted', 'alternative'));

-- The GAEB Zuordnungszahl. A position and its alternatives share the group; the position itself
-- has serial 0, the alternatives count from 1.
ALTER TABLE items ADD COLUMN alternative_group INTEGER CHECK (alternative_group BETWEEN 0 AND 999);
ALTER TABLE items ADD COLUMN alternative_serial INTEGER CHECK (alternative_serial BETWEEN 0 AND 9);
