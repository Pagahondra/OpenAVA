-- LVs that came from a client's GAEB file. Such an LV is locked: the bidder fills in prices,
-- open quantities and gaps in the text, everything else must come back as it was sent.

CREATE TABLE tenders (
    boq_id         INTEGER PRIMARY KEY REFERENCES boqs(id) ON DELETE CASCADE,
    award_number   TEXT NOT NULL,                    -- Vergabenummer
    client         TEXT NOT NULL,                    -- name and address as on the envelope
    opening        TEXT CHECK (opening IS date(opening)),  -- Eröffnungstermin
    opening_time   TEXT,
    price_decimals INTEGER NOT NULL CHECK (price_decimals IN (2, 3)),
    -- The file as it was received, because the X84 has to refer to it. Large, therefore last.
    file           BLOB NOT NULL
) STRICT;

-- What the file contains but OpenAVA shows differently or not at all.
CREATE TABLE tender_notices (
    boq_id   INTEGER NOT NULL REFERENCES boqs(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    code     TEXT NOT NULL,
    oz       TEXT NOT NULL,
    detail   TEXT NOT NULL,
    PRIMARY KEY (boq_id, position)
) STRICT;

-- Vorbemerkungen and other texts between the titles and positions. Without a section they
-- belong to the LV as a whole.
CREATE TABLE notes (
    id         INTEGER PRIMARY KEY,
    boq_id     INTEGER NOT NULL REFERENCES boqs(id) ON DELETE CASCADE,
    section_id INTEGER REFERENCES sections(id) ON DELETE CASCADE,
    rank       INTEGER NOT NULL,
    title      TEXT NOT NULL,
    text       TEXT NOT NULL
) STRICT;
CREATE INDEX notes_boq ON notes (boq_id);
CREATE INDEX notes_section ON notes (section_id);

-- The order of the file, which need not be that of the numbers. 0 in LVs of one's own.
ALTER TABLE sections ADD COLUMN rank INTEGER NOT NULL DEFAULT 0;
ALTER TABLE items ADD COLUMN rank INTEGER NOT NULL DEFAULT 0;
-- Around the positions of an LV without titles; it has no number to show.
ALTER TABLE sections ADD COLUMN implied INTEGER NOT NULL DEFAULT 0 CHECK (implied IN (0, 1));
-- The bidder names the quantity.
ALTER TABLE items ADD COLUMN quantity_open INTEGER NOT NULL DEFAULT 0 CHECK (quantity_open IN (0, 1));

-- Gaps in the text of a position that the bidder fills in, such as the make.
CREATE TABLE bidder_texts (
    item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    mark    INTEGER NOT NULL,                        -- the number of the gap in the text
    caption TEXT NOT NULL,
    value   TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (item_id, mark)
) STRICT;
