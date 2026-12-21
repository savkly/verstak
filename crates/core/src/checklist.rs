//! Чекбоксы внутри markdown. Всё, чего мы не меняем, сохраняется байт в байт.

use chrono::NaiveDate;

use crate::{Due, Result};

/// Чекбокс, найденный в тексте.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedItem {
    /// Номер строки с нуля.
    pub line: usize,
    /// Текст без срока, с разметкой.
    pub text: String,
    /// Выполнен ли.
    pub done: bool,
    /// Срок.
    pub due: Option<Due>,
}

/// Находит чекбоксы (`-`, `*`, `+`, `1.`, любая вложенность), пропуская блоки кода.
pub fn parse(body: &str) -> Vec<ParsedItem> {
    todo!("{body}")
}

/// Заменяет чекбокс в строке `item.line` на новое состояние, сохраняя отступ и маркер.
pub fn rewrite(body: &str, item: &ParsedItem) -> Result<String> {
    todo!("{body} {item:?}")
}

/// Превращает сроки на русском в конце чекбоксов (`@завтра 15:00`) в формат хранения.
pub fn normalize_dues(body: &str, today: NaiveDate) -> String {
    todo!("{body} {today}")
}

/// Убирает разметку: `**Позвонить** [Ане](tel:1)` → `Позвонить Ане`.
pub fn plain_text(text: &str) -> String {
    todo!("{text}")
}

/// Сопоставляет старые чекбоксы новым: для каждого нового — индекс старого или `None`.
///
/// Точное совпадение текста → похожий текст → та же позиция среди оставшихся. Каждый старый
/// используется не больше одного раза.
pub fn reconcile(old: &[ParsedItem], new: &[ParsedItem]) -> Vec<Option<usize>> {
    todo!("{old:?} {new:?}")
}
