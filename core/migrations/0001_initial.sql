-- OpenAVA schema, version 1 (tracked in PRAGMA user_version).
--
-- Numbers that take part in price calculation are stored as scaled integers so
-- that no binary floating point is ever involved:
--   quantity_milli    1 = 0.001 units   (GAEB: 11 digits, 3 decimals)
--   unit_price_milli  1 = 0.001 EUR     (GAEB: 2 or 3 decimals)
--   vat_basis_points  1 = 0.01 %
-- Totals (GP, title sums) are always derived and never stored.
--
-- Length limits mirror the GAEB DA XML 3.2/3.3 schemas. guid columns provide
-- identifiers that stay stable across repeated exports.

CREATE TABLE projects (
    id          INTEGER PRIMARY KEY,
    guid        TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    name        TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 60),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 100),
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

-- Leistungsverzeichnis (LV)
CREATE TABLE boqs (
    id               INTEGER PRIMARY KEY,
    guid             TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    project_id       INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name             TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 20),
    title            TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 60),
    -- Ordnungszahl layout: digits per hierarchy level and per position number.
    level_digits     INTEGER NOT NULL DEFAULT 2 CHECK (level_digits BETWEEN 1 AND 4),
    item_digits      INTEGER NOT NULL DEFAULT 4 CHECK (item_digits BETWEEN 1 AND 9),
    vat_basis_points INTEGER NOT NULL DEFAULT 1900 CHECK (vat_basis_points BETWEEN 0 AND 10000),
    created_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (project_id, name)
) STRICT;

-- Los / Titel. A section holds either child sections or items, never both.
CREATE TABLE sections (
    id        INTEGER PRIMARY KEY,
    guid      TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    boq_id    INTEGER NOT NULL REFERENCES boqs(id) ON DELETE CASCADE,
    parent_id INTEGER,
    kind      TEXT NOT NULL CHECK (kind IN ('lot', 'title')),
    number    TEXT NOT NULL CHECK (length(number) BETWEEN 1 AND 14),
    title     TEXT NOT NULL,
    UNIQUE (id, boq_id),
    -- The composite key guarantees that a parent belongs to the same LV.
    FOREIGN KEY (parent_id, boq_id) REFERENCES sections(id, boq_id) ON DELETE CASCADE,
    CHECK (kind = 'title' OR parent_id IS NULL)
) STRICT;
CREATE UNIQUE INDEX sections_number ON sections (boq_id, coalesce(parent_id, 0), number);
CREATE INDEX sections_parent ON sections (parent_id, boq_id);

-- Leistungskatalog: reusable texts. Prices are kept apart, with their history.
CREATE TABLE catalog_entries (
    id         INTEGER PRIMARY KEY,
    guid       TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    short_text TEXT NOT NULL CHECK (length(short_text) >= 1),
    long_text  TEXT NOT NULL DEFAULT '',
    unit       TEXT NOT NULL CHECK (length(unit) BETWEEN 1 AND 4),
    trade      TEXT NOT NULL DEFAULT '',            -- Gewerk
    cost_group INTEGER CHECK (cost_group BETWEEN 100 AND 899),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE TABLE catalog_prices (
    id               INTEGER PRIMARY KEY,
    entry_id         INTEGER NOT NULL REFERENCES catalog_entries(id) ON DELETE CASCADE,
    unit_price_milli INTEGER NOT NULL,
    -- IS instead of =, because a CHECK accepts NULL: date('nonsense') is NULL.
    valid_from       TEXT NOT NULL CHECK (valid_from IS date(valid_from)),
    source           TEXT NOT NULL CHECK (source IN ('calculation', 'supplier', 'offer', 'other')),
    note             TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX catalog_prices_entry ON catalog_prices (entry_id, valid_from);

-- Position (Teilleistung)
CREATE TABLE items (
    id               INTEGER PRIMARY KEY,
    guid             TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    section_id       INTEGER NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
    number           TEXT NOT NULL CHECK (length(number) BETWEEN 1 AND 14),
    short_text       TEXT NOT NULL DEFAULT '',
    long_text        TEXT NOT NULL DEFAULT '',
    quantity_milli   INTEGER NOT NULL DEFAULT 0
                     CHECK (quantity_milli BETWEEN 0 AND 99999999999),
    unit             TEXT NOT NULL DEFAULT '' CHECK (length(unit) <= 4),
    unit_price_milli INTEGER,                       -- NULL = not priced yet
    cost_group       INTEGER CHECK (cost_group BETWEEN 100 AND 899),  -- DIN 276, optional
    -- Where the position came from, and the catalogue price at that moment.
    catalog_entry_id    INTEGER REFERENCES catalog_entries(id) ON DELETE SET NULL,
    catalog_price_milli INTEGER,
    UNIQUE (section_id, number)
) STRICT;
CREATE INDEX items_catalog_entry ON items (catalog_entry_id);
