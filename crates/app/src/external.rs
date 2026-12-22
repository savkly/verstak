//! Открытие ссылок системным приложением.

use std::process::Command;

use verstak_core::Error;

use crate::error::{CmdResult, CommandError};

const SCHEMES: [&str; 4] = ["http", "https", "mailto", "tel"];
const MAX_LEN: usize = 2048;

/// Пропускает только `http`, `https`, `mailto`, `tel`, без пробелов и управляющих символов.
fn validate(url: &str) -> Result<&str, Error> {
    let invalid =
        || Error::Invalid("Эту ссылку открыть нельзя: разрешены http, https, mailto и tel.".into());
    if url.is_empty() || url.len() > MAX_LEN {
        return Err(invalid());
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid());
    }
    let (scheme, rest) = url.split_once(':').ok_or_else(invalid)?;
    if !SCHEMES
        .iter()
        .any(|known| scheme.eq_ignore_ascii_case(known))
        || rest.is_empty()
    {
        return Err(invalid());
    }
    Ok(url)
}

#[tauri::command]
pub(crate) async fn open_external(url: String) -> CmdResult<()> {
    let url = validate(&url)?.to_owned();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        // Без shell: ссылка уходит единственным аргументом. Схема обязательна, так что аргумент
        // не может начаться с `-` и быть принят за ключ.
        Command::new("/usr/bin/open")
            .arg(&url)
            .status()
            .map_err(|error| Error::External(format!("Не удалось открыть ссылку: {error}")))
            .and_then(|status| {
                status
                    .success()
                    .then_some(())
                    .ok_or_else(|| Error::External("Система не смогла открыть ссылку.".into()))
            })
    })
    .await
    .map_err(|error| CommandError::internal(error.to_string()))?;
    outcome.map_err(CommandError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_allowed_schemes() {
        for url in [
            "https://example.com/a?b=c#d",
            "HTTP://example.com",
            "mailto:a@b.ru",
            "tel:+79990001122",
        ] {
            assert!(validate(url).is_ok(), "{url}");
        }
    }

    #[test]
    fn rejects_everything_else() {
        for url in [
            "",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "-a Calculator",
            "https://exa mple.com",
            "https://example.com\n",
            "https://example.com\u{0}",
            "https:",
            "example.com",
            "x-apple.systempreferences:com.apple.preference",
        ] {
            assert!(validate(url).is_err(), "{url:?}");
        }
    }
}
