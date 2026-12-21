//! Хранилище на SQLite. Единственное место в проекте, где есть SQL.

mod boards;
mod items;
mod sync;
mod tasks;
mod templates;
mod util;

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior, params};

use crate::gateway::ReminderState;
use crate::*;

/// Миграции по порядку; номер версии — `PRAGMA user_version`. Только дописываем в конец.
const MIGRATIONS: &[&str] = &[include_str!("schema.sql")];

/// База «Верстака». Одно соединение; для другого потока откройте второе.
#[derive(Debug)]
pub struct Store {
    conn: Connection,
    /// Путь к файлу базы; `None` для базы в памяти.
    path: Option<PathBuf>,
}

/// Право на синхронизацию; освобождается при удалении значения.
#[derive(Debug)]
pub struct SyncLock {
    _file: Option<std::fs::File>,
}

/// Чекбокс глазами синхронизации.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncItem {
    /// Чекбокс.
    pub id: ItemId,
    /// Текущее состояние; заголовок уже без разметки.
    pub local: ReminderState,
    /// Связь с напоминанием, если есть.
    pub link: Option<ReminderLink>,
    /// Срок, при котором пользователь удалил напоминание.
    pub suppressed_due: Option<Due>,
    /// Заметка для нового напоминания: «Доска → Задача (№ 12)».
    pub notes: String,
}

/// Связь чекбокса с напоминанием.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderLink {
    /// Идентификатор напоминания.
    pub reminder_id: String,
    /// Последнее согласованное состояние.
    pub synced: ReminderState,
}

impl Store {
    /// Путь к базе: `VERSTAK_DB` или `~/Library/Application Support/Verstak/verstak.db`.
    pub fn default_path() -> Result<PathBuf> {
        path_from_env(std::env::var_os("VERSTAK_DB"), std::env::var_os("HOME"))
    }

    /// Открывает базу, создаёт каталог, применяет миграции. WAL, внешние ключи, busy_timeout 5 с.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        configure(&conn)?;
        enable_wal(&conn)?;
        Self::migrated(conn, Some(path.to_path_buf()))
    }

    /// База в памяти — для тестов.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        configure(&conn)?;
        Self::migrated(conn, None)
    }

    fn migrated(mut conn: Connection, path: Option<PathBuf>) -> Result<Self> {
        migrate(&mut conn)?;
        Ok(Self { conn, path })
    }

    /// Меняется, когда базу изменило другое соединение.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("PRAGMA data_version", [], |r| r.get(0))?)
    }

    /// Захватывает право на синхронизацию; `None` — она уже идёт в другом процессе или соединении.
    pub fn try_sync_lock(&self) -> Result<Option<SyncLock>> {
        let Some(path) = &self.path else {
            return Ok(Some(SyncLock { _file: None }));
        };
        let mut lock_path = path.clone().into_os_string();
        lock_path.push(".sync-lock");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(lock_path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(SyncLock { _file: Some(file) })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => Err(e.into()),
        }
    }

    /// Настройка по ключу.
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query([key])?;
        match rows.next()? {
            Some(row) => Ok(Some(row.get(0)?)),
            None => Ok(None),
        }
    }

    /// Записывает настройку.
    pub fn set_setting(&mut self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Транзакция записи: сразу берёт блокировку, чтобы чтение-потом-запись не упиралось в `BUSY`.
    fn write_tx(&mut self) -> Result<Transaction<'_>> {
        Ok(self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?)
    }
}

/// Чистая часть [`Store::default_path`]: пустое значение считается незаданным.
fn path_from_env(verstak_db: Option<OsString>, home: Option<OsString>) -> Result<PathBuf> {
    if let Some(path) = verstak_db.filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    let home = home.filter(|h| !h.is_empty()).ok_or_else(|| {
        Error::Invalid(
            "Не удалось определить домашний каталог. Задайте путь к базе в переменной VERSTAK_DB."
                .into(),
        )
    })?;
    Ok(PathBuf::from(home).join("Library/Application Support/Verstak/verstak.db"))
}

fn configure(conn: &Connection) -> Result<()> {
    conn.busy_timeout(Duration::from_millis(5000))?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

/// Переключение в WAL берёт эксклюзивную блокировку, на которую `busy_timeout` не всегда
/// распространяется, поэтому при гонке двух процессов повторяем попытку.
fn enable_wal(conn: &Connection) -> Result<()> {
    let mut attempt = 0;
    loop {
        let result =
            conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0));
        match result {
            Ok(_) => return Ok(()),
            Err(rusqlite::Error::SqliteFailure(e, _))
                if matches!(e.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
                    && attempt < 100 =>
            {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

fn user_version(conn: &Connection) -> Result<usize> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    Ok(usize::try_from(version).unwrap_or(usize::MAX))
}

fn too_new(found: usize) -> Error {
    Error::Invalid(format!(
        "База создана более новой версией «Верстака» (схема {found}, эта версия знает схему {}). \
         Обновите программу.",
        MIGRATIONS.len()
    ))
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let latest = MIGRATIONS.len();
    let found = user_version(conn)?;
    if found > latest {
        return Err(too_new(found));
    }
    if found == latest {
        return Ok(());
    }
    // Два процесса могли дойти сюда одновременно: версию проверяем заново под блокировкой.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found = user_version(&tx)?;
    if found > latest {
        return Err(too_new(found));
    }
    for sql in &MIGRATIONS[found..] {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", latest as i64)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_verstak_db_is_unset() {
        let path = path_from_env(Some("".into()), Some("/home/u".into())).unwrap();
        assert_eq!(
            path,
            PathBuf::from("/home/u/Library/Application Support/Verstak/verstak.db")
        );
        let custom = path_from_env(Some("/tmp/x.db".into()), None).unwrap();
        assert_eq!(custom, PathBuf::from("/tmp/x.db"));
        assert!(path_from_env(None, Some("".into())).is_err());
    }
}
