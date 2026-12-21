//! Ошибки терминального интерфейса и коды выхода.

use std::fmt;

/// Всё прошло успешно.
pub const EXIT_OK: u8 = 0;
/// Общая ошибка.
pub const EXIT_FAILURE: u8 = 1;
/// Неверные аргументы.
pub const EXIT_USAGE: u8 = 2;
/// Объект не найден.
pub const EXIT_NOT_FOUND: u8 = 3;
/// Данные изменились: конфликт сохранения.
pub const EXIT_CONFLICT: u8 = 4;
/// Нет доступа к «Напоминаниям» или «Календарю».
pub const EXIT_ACCESS: u8 = 5;

/// Ошибка команды: машинный вид, текст для человека и код выхода.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError {
    /// Машинный вид: `usage`, `invalid`, `not_found`, `conflict`, `access`, `external`, `internal`.
    pub kind: &'static str,
    /// Текст на русском: что случилось и что делать.
    pub message: String,
    /// Код выхода процесса.
    pub code: u8,
}

/// Результат команды.
pub type Res<T> = Result<T, CliError>;

impl CliError {
    /// Ошибка с произвольным видом и кодом.
    pub fn new(kind: &'static str, message: impl Into<String>, code: u8) -> Self {
        Self {
            kind,
            message: message.into(),
            code,
        }
    }

    /// Неверная командная строка (разбор clap).
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new("usage", message, EXIT_USAGE)
    }

    /// Аргумент разобран, но значение недопустимо.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid", message, EXIT_USAGE)
    }

    /// Объект не найден.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("not_found", message, EXIT_NOT_FOUND)
    }

    /// Прочая ошибка.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("internal", message, EXIT_FAILURE)
    }

    /// JSON для stderr: `{"error":{"kind","message"}}`.
    pub fn to_json(&self) -> String {
        serde_json::json!({ "error": { "kind": self.kind, "message": self.message } }).to_string()
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}

impl From<verstak_core::Error> for CliError {
    fn from(error: verstak_core::Error) -> Self {
        use verstak_core::Error as E;
        let code = match &error {
            E::NotFound(_) => EXIT_NOT_FOUND,
            E::Conflict => EXIT_CONFLICT,
            E::Access(_) => EXIT_ACCESS,
            E::Invalid(_) => EXIT_USAGE,
            E::External(_) | E::Database(_) | E::Io(_) => EXIT_FAILURE,
        };
        Self::new(error.kind(), error.to_string(), code)
    }
}

impl From<std::io::Error> for CliError {
    fn from(error: std::io::Error) -> Self {
        Self::internal(format!("ошибка ввода-вывода: {error}"))
    }
}

impl From<serde_json::Error> for CliError {
    fn from(error: serde_json::Error) -> Self {
        Self::internal(format!("не удалось сформировать JSON: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_errors_map_to_exit_codes() {
        let code = |e: verstak_core::Error| CliError::from(e).code;
        assert_eq!(
            code(verstak_core::Error::NotFound("x".into())),
            EXIT_NOT_FOUND
        );
        assert_eq!(code(verstak_core::Error::Conflict), EXIT_CONFLICT);
        assert_eq!(code(verstak_core::Error::Access("x".into())), EXIT_ACCESS);
        assert_eq!(code(verstak_core::Error::Invalid("x".into())), EXIT_USAGE);
        assert_eq!(
            code(verstak_core::Error::External("x".into())),
            EXIT_FAILURE
        );
    }

    #[test]
    fn json_has_kind_and_message() {
        let json: serde_json::Value =
            serde_json::from_str(&CliError::not_found("нет").to_json()).unwrap();
        assert_eq!(json["error"]["kind"], "not_found");
        assert_eq!(json["error"]["message"], "нет");
    }
}
