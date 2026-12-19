CREATE TABLE workspace (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    revision INTEGER NOT NULL CHECK (revision >= 1)
) STRICT;
INSERT INTO workspace VALUES (1, 1);

CREATE TABLE objects (
    id TEXT PRIMARY KEY CHECK (length(id) > 0),
    data TEXT NOT NULL CHECK (json_valid(data) AND json_extract(data, '$.id') IS id),
    parent TEXT GENERATED ALWAYS AS (json_extract(data, '$.parent'))
        REFERENCES objects(id) DEFERRABLE INITIALLY DEFERRED,
    CHECK (parent IS NOT id)
) STRICT;
CREATE INDEX children ON objects(parent);

CREATE TABLE events (
    revision INTEGER PRIMARY KEY CHECK (revision > 1),
    op_id TEXT NOT NULL UNIQUE,
    data TEXT NOT NULL CHECK (json_valid(data))
) STRICT;

CREATE TABLE receipts (
    actor TEXT NOT NULL,
    key TEXT NOT NULL,
    request TEXT NOT NULL CHECK (json_valid(request)),
    response TEXT NOT NULL CHECK (json_valid(response)),
    op_id TEXT NOT NULL REFERENCES events(op_id),
    PRIMARY KEY (actor, key)
) STRICT;

CREATE TABLE snapshots (
    baseline TEXT NOT NULL,
    object_id TEXT NOT NULL,
    data TEXT NOT NULL CHECK (json_valid(data)),
    PRIMARY KEY (baseline, object_id)
) STRICT;
CREATE TRIGGER immutable_snapshot BEFORE UPDATE ON snapshots
BEGIN SELECT RAISE(ABORT, 'immutable snapshot'); END;
CREATE TRIGGER keep_snapshot BEFORE DELETE ON snapshots
BEGIN SELECT RAISE(ABORT, 'immutable snapshot'); END;

PRAGMA user_version = 1;
