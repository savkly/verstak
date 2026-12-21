//! Ошибки ядра. Текст показывается пользователю, поэтому он на русском.

/// Результат операций ядра.
pub type Result<T> = std::result::Result<T, Error>;

/// Ошибка ядра.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Объект не найден: «задача 12 не найдена».
    #[error("{0}")]
    NotFound(String),
    /// Данные изменились с момента чтения.
    #[error("задача изменилась в другом месте — обновите её и повторите")]
    Conflict,
    /// Недопустимые входные данные.
    #[error("{0}")]
    Invalid(String),
    /// Нет доступа к «Напоминаниям» или «Календарю».
    #[error("{0}")]
    Access(String),
    /// Ошибка системного сервиса (EventKit).
    #[error("{0}")]
    External(String),
    /// Ошибка базы данных.
    #[error("ошибка базы данных: {0}")]
    Database(#[from] rusqlite::Error),
    /// Ошибка файловой системы.
    #[error("ошибка файловой системы: {0}")]
    Io(#[from] std::io::Error),
}

impl Error {
    /// Машинный код ошибки для IPC и `--json`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::Conflict => "conflict",
            Self::Invalid(_) => "invalid",
            Self::Access(_) => "access",
            Self::External(_) => "external",
            Self::Database(_) | Self::Io(_) => "internal",
        }
    }
}
