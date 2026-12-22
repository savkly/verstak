//! Меню, закрытие окна и завершение приложения, защита от ухода окна со своей страницы.
//!
//! Закрытие окна проходит через JS-обработчик `onCloseRequested`: он может отказаться, чтобы не
//! потерять несохранённый текст. ⌘Q и «Завершить» в Dock мимо этого обработчика завершили бы
//! приложение, поэтому «Завершить» в меню — наш пункт, который закрывает окно обычным путём, а
//! запрос завершения из Dock перехватывается в `RunEvent::ExitRequested`.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, RunEvent, Runtime, Url};

const MAIN_WINDOW: &str = "main";
const QUIT_ID: &str = "quit";
/// Повторное «Завершить» раньше этого срока считается случайным дублем.
const FORCE_AFTER: Duration = Duration::from_secs(2);
/// После этого срока прежний запрос закрытия забыт, и следующий — снова обычный.
const FORCE_UNTIL: Duration = Duration::from_secs(30);

/// Что делать с запросом завершения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuitAction {
    /// Закрыть окно обычным путём: страница может отказаться.
    CloseWindow,
    /// Страница не ответила — завершить принудительно.
    Force,
}

/// Помнит, был ли недавно запрос завершения, на который окно ещё не ответило.
#[derive(Debug, Default)]
pub(crate) struct QuitGate {
    pending_since: Option<Instant>,
}

impl QuitGate {
    pub(crate) fn request(&mut self, now: Instant) -> QuitAction {
        match self.pending_since {
            Some(since) if now.duration_since(since) >= FORCE_UNTIL => {
                self.pending_since = Some(now);
                QuitAction::CloseWindow
            }
            Some(since) if now.duration_since(since) >= FORCE_AFTER => QuitAction::Force,
            // Слишком частый дубль: срок по-прежнему отсчитываем от первого запроса.
            Some(_) => QuitAction::CloseWindow,
            None => {
                self.pending_since = Some(now);
                QuitAction::CloseWindow
            }
        }
    }
}

/// Состояние для Tauri.
#[derive(Debug, Default)]
pub(crate) struct QuitState(Mutex<QuitGate>);

/// Обрабатывает запрос завершения из меню или Dock.
pub(crate) fn quit<R: Runtime>(app: &AppHandle<R>) {
    let action = match app.try_state::<QuitState>() {
        Some(state) => state
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .request(Instant::now()),
        None => QuitAction::Force,
    };
    let closed = match (action, app.get_webview_window(MAIN_WINDOW)) {
        (QuitAction::CloseWindow, Some(window)) => window.close().is_ok(),
        _ => false,
    };
    if !closed {
        app.exit(0);
    }
}

/// Обработчик событий приложения.
pub(crate) fn on_run_event<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    if let RunEvent::ExitRequested {
        api, code: None, ..
    } = event
    {
        // Окон не осталось — это закрытие последнего окна, выходим. Иначе просят завершить
        // приложение целиком (Dock): отправляем тем же путём, что и «Завершить» в меню.
        if !app.webview_windows().is_empty() {
            api.prevent_exit();
            quit(app);
        }
    }
}

/// Главное меню на русском.
pub(crate) fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let quit = MenuItem::with_id(app, QUIT_ID, "Завершить Верстак", true, Some("CmdOrCtrl+Q"))?;
    let app_menu = Submenu::with_items(
        app,
        "Верстак",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("О программе Верстак"), None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some("Скрыть Верстак"))?,
            &PredefinedMenuItem::hide_others(app, Some("Скрыть остальные"))?,
            &PredefinedMenuItem::show_all(app, Some("Показать все"))?,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Правка",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("Отменить"))?,
            &PredefinedMenuItem::redo(app, Some("Повторить"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some("Вырезать"))?,
            &PredefinedMenuItem::copy(app, Some("Копировать"))?,
            &PredefinedMenuItem::paste(app, Some("Вставить"))?,
            &PredefinedMenuItem::select_all(app, Some("Выбрать все"))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Окно",
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some("Свернуть"))?,
            &PredefinedMenuItem::close_window(app, Some("Закрыть"))?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit, &window])
}

/// Нажатие пункта меню.
pub(crate) fn on_menu_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if id == QUIT_ID {
        quit(app);
    }
}

/// Можно ли окну перейти на этот адрес: только свой интерфейс (в разработке — dev-сервер).
pub(crate) fn navigation_allowed(url: &Url, dev: bool) -> bool {
    let own = url.scheme() == "tauri" && url.host_str() == Some("localhost");
    let dev_server = dev
        && url.scheme() == "http"
        && url.host_str() == Some("localhost")
        && url.port() == Some(5173);
    own || dev_server
}

/// Плагин, запрещающий окну уходить со своей страницы (ссылки открываются через `open_external`).
pub(crate) fn navigation_guard<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("navigation-guard")
        .on_navigation(|_, url| navigation_allowed(url, tauri::is_dev()))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        text.parse().expect("адрес")
    }

    #[test]
    fn own_pages_only() {
        assert!(navigation_allowed(
            &url("tauri://localhost/index.html"),
            false
        ));
        assert!(!navigation_allowed(&url("https://example.com"), false));
        assert!(!navigation_allowed(&url("http://localhost:5173/"), false));
        assert!(navigation_allowed(&url("http://localhost:5173/x"), true));
        assert!(!navigation_allowed(&url("http://localhost:8080/"), true));
        assert!(!navigation_allowed(&url("tauri://evil.example"), true));
        assert!(!navigation_allowed(&url("file:///etc/passwd"), true));
    }

    #[test]
    fn quit_gate_forces_only_on_a_slow_repeat() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut gate = QuitGate::default();
        assert_eq!(gate.request(at(0)), QuitAction::CloseWindow);
        // Дубль в первые секунды — не принудительно.
        assert_eq!(gate.request(at(1)), QuitAction::CloseWindow);
        assert_eq!(gate.request(at(5)), QuitAction::Force);
        // Давний запрос забыт: снова обычное закрытие.
        let mut gate = QuitGate::default();
        assert_eq!(gate.request(at(0)), QuitAction::CloseWindow);
        assert_eq!(gate.request(at(100)), QuitAction::CloseWindow);
        assert_eq!(gate.request(at(105)), QuitAction::Force);
    }
}
