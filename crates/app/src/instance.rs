//! Один экземпляр на базу: файловая блокировка рядом с файлом базы.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

/// Почему занять блокировку не удалось.
#[derive(Debug)]
pub(crate) enum LockError {
    /// Другой экземпляр уже держит блокировку.
    AlreadyRunning,
    /// Файл блокировки недоступен.
    Io(std::io::Error, PathBuf),
}

fn lock_path(db: &Path) -> PathBuf {
    let mut name = db.as_os_str().to_owned();
    name.push(".app-lock");
    PathBuf::from(name)
}

/// Занимает `<база>.app-lock`. Блокировка живёт, пока жив возвращённый файл, и снимается системой
/// при завершении процесса, как бы он ни завершился.
pub(crate) fn acquire(db: &Path) -> Result<File, LockError> {
    let path = lock_path(db);
    let open = || -> std::io::Result<File> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
    };
    let file = open().map_err(|error| LockError::Io(error, path.clone()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(LockError::AlreadyRunning),
        Err(TryLockError::Error(error)) => Err(LockError::Io(error, path)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_holder_is_refused_until_first_releases() {
        let dir = std::env::temp_dir().join(format!("verstak-lock-test-{}", std::process::id()));
        let db = dir.join("verstak.db");
        let first = acquire(&db).expect("первая блокировка");
        assert!(matches!(acquire(&db), Err(LockError::AlreadyRunning)));
        drop(first);
        assert!(acquire(&db).is_ok());
        // Временная папка теста: убираем за собой; сбой уборки на результат не влияет.
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lock_file_sits_next_to_db() {
        assert_eq!(
            lock_path(Path::new("/a/b/verstak.db")),
            PathBuf::from("/a/b/verstak.db.app-lock")
        );
    }
}
