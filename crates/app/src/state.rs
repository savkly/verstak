//! Общее состояние приложения.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use verstak_core::{Result, Store};

use crate::error::{CmdResult, CommandError};
use crate::syncer::SyncHandle;

/// Состояние, которое Tauri отдаёт командам.
pub(crate) struct AppState {
    store: Mutex<Store>,
    /// Путь к базе: потоки с EventKit открывают собственные соединения.
    pub(crate) db_path: PathBuf,
    pub(crate) sync: Arc<SyncHandle>,
}

impl AppState {
    pub(crate) fn new(store: Store, db_path: PathBuf, sync: Arc<SyncHandle>) -> Self {
        Self {
            store: Mutex::new(store),
            db_path,
            sync,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Store> {
        // Паника в другой команде не должна ломать остальные: соединение SQLite цело, а
        // незавершённая транзакция откатывается при её удалении.
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Выполняет короткую операцию с базой. Мьютекс не держим во время ожидания чего-либо.
    pub(crate) fn with_store<T>(&self, op: impl FnOnce(&mut Store) -> Result<T>) -> CmdResult<T> {
        let mut store = self.lock();
        op(&mut store).map_err(CommandError::from)
    }
}
