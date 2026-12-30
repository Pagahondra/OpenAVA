-- Zuschlagspositionen: a percentage on the amounts of other positions of a client's LV.

-- On what: on the positions marked for it since the Zuschlagsposition before, on all positions
-- before it in the same title, or on the listed ones.
ALTER TABLE items ADD COLUMN surcharge TEXT CHECK (surcharge IN ('marked', 'preceding', 'listed'));
-- The bidder's percentage, in millionths of a percent. NULL until it is filled in.
ALTER TABLE items ADD COLUMN surcharge_percent INTEGER;
-- The client has marked the position for a surcharge.
ALTER TABLE items ADD COLUMN marked INTEGER NOT NULL DEFAULT 0 CHECK (marked IN (0, 1));

-- What a surcharge of the kind 'listed' applies to. Without a quantity it is the whole position.
CREATE TABLE surcharge_items (
    item_id        INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    position       INTEGER NOT NULL,
    target_id      INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    quantity_milli INTEGER,
    PRIMARY KEY (item_id, position)
) STRICT;
CREATE INDEX surcharge_items_target ON surcharge_items (target_id);
