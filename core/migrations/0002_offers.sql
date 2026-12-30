-- What an offer needs besides the LV: who sends it, to whom, and under which conditions.

-- The own company, one row at most.
CREATE TABLE company (
    id      INTEGER PRIMARY KEY CHECK (id = 1),
    name    TEXT NOT NULL,
    address TEXT NOT NULL,
    contact TEXT NOT NULL,
    -- At the foot of every page: tax numbers, bank account, register.
    footer  TEXT NOT NULL,
    logo    BLOB                                    -- PNG or JPEG
) STRICT;

CREATE TABLE offers (
    boq_id      INTEGER PRIMARY KEY REFERENCES boqs(id) ON DELETE CASCADE,
    number      TEXT NOT NULL CHECK (length(number) >= 1),
    offer_date  TEXT NOT NULL CHECK (offer_date IS date(offer_date)),
    valid_until TEXT CHECK (valid_until IS date(valid_until)),
    client      TEXT NOT NULL,                      -- name and address as on the envelope
    intro       TEXT NOT NULL,
    closing     TEXT NOT NULL,
    long_texts  INTEGER NOT NULL CHECK (long_texts IN (0, 1))
) STRICT;
