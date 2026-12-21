CREATE TABLE boards (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    name     TEXT NOT NULL,
    position INTEGER NOT NULL
) STRICT;

CREATE TABLE columns (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    board_id INTEGER NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    name     TEXT NOT NULL,
    is_done  INTEGER NOT NULL DEFAULT 0 CHECK (is_done IN (0, 1)),
    position INTEGER NOT NULL
) STRICT;
CREATE INDEX columns_board ON columns(board_id, position);

CREATE TABLE tasks (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    column_id  INTEGER NOT NULL REFERENCES columns(id) ON DELETE CASCADE,
    title      TEXT NOT NULL,
    body       TEXT NOT NULL DEFAULT '',
    -- Заголовок и тело в нижнем регистре: LIKE в SQLite не умеет кириллицу без учёта регистра.
    search     TEXT NOT NULL DEFAULT '',
    position   INTEGER NOT NULL,
    revision   INTEGER NOT NULL DEFAULT 1,
    event_key  TEXT UNIQUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;
CREATE INDEX tasks_column ON tasks(column_id, position);

CREATE TABLE items (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id        INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    line           INTEGER NOT NULL,
    text           TEXT NOT NULL,
    done           INTEGER NOT NULL CHECK (done IN (0, 1)),
    due_date       TEXT,
    due_time       TEXT,
    reminder_id    TEXT,
    -- Снимок последнего согласованного с «Напоминаниями» состояния.
    synced_title   TEXT,
    synced_due     TEXT,
    synced_done    INTEGER,
    -- Срок, при котором пользователь удалил напоминание: пока он тот же, не создаём снова.
    suppressed_due TEXT
) STRICT;
CREATE INDEX items_task ON items(task_id, line);
CREATE INDEX items_due ON items(due_date) WHERE done = 0;

CREATE TABLE tombstones (
    reminder_id TEXT PRIMARY KEY
) STRICT, WITHOUT ROWID;

-- Срабатывает и при каскадном удалении задачи, колонки или доски.
CREATE TRIGGER items_tombstone AFTER DELETE ON items WHEN OLD.reminder_id IS NOT NULL
BEGIN
    INSERT OR IGNORE INTO tombstones(reminder_id) VALUES (OLD.reminder_id);
END;

CREATE TABLE templates (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    board_id   INTEGER NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    body       TEXT NOT NULL,
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1))
) STRICT;
CREATE UNIQUE INDEX templates_default ON templates(board_id) WHERE is_default = 1;

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
