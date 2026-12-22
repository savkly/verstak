//! Чекбоксы внутри markdown. Всё, чего мы не меняем, сохраняется байт в байт.

use std::collections::HashSet;

use chrono::NaiveDate;
use pulldown_cmark::{Event, Options, Parser};

use crate::due::parse_human;
use crate::{Due, Error, Result};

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

/// Положение частей чекбокса в строке (без перевода строки), в байтах.
#[derive(Debug, Clone, Copy)]
struct Checkbox {
    /// Символ внутри скобок.
    mark: usize,
    /// Сразу после `]`.
    close: usize,
    /// Начало текста (после пробелов за `]`).
    body: usize,
}

/// Строка тела вместе с чекбоксом, если он в ней есть и не внутри блока кода.
struct Scanned<'a> {
    raw: &'a str,
    checkbox: Option<Checkbox>,
}

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// Делит строку на содержимое и перевод строки (`\n` или `\r\n`).
fn split_eol(raw: &str) -> (&str, &str) {
    let content = raw.strip_suffix('\n').unwrap_or(raw);
    let content = if content.len() < raw.len() {
        content.strip_suffix('\r').unwrap_or(content)
    } else {
        content
    };
    (content, &raw[content.len()..])
}

/// Разбирает `  - [x] текст`: отступ, маркер (`-`, `*`, `+`, `1.`, `1)`), скобки.
fn lex(content: &str) -> Option<Checkbox> {
    let b = content.as_bytes();
    let mut i = 0;
    while b.get(i).copied().is_some_and(is_blank) {
        i += 1;
    }
    match *b.get(i)? {
        b'-' | b'*' | b'+' => i += 1,
        b'0'..=b'9' => {
            let start = i;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            if i - start > 9 {
                return None;
            }
            match *b.get(i)? {
                b'.' | b')' => i += 1,
                _ => return None,
            }
        }
        _ => return None,
    }
    let gap = i;
    while b.get(i).copied().is_some_and(is_blank) {
        i += 1;
    }
    if i == gap || *b.get(i)? != b'[' {
        return None;
    }
    let mark = i + 1;
    if !matches!(*b.get(mark)?, b' ' | b'x' | b'X') || *b.get(mark + 1)? != b']' {
        return None;
    }
    let close = mark + 2;
    let mut body = close;
    match b.get(close).copied() {
        None => {}
        Some(c) if is_blank(c) => {
            while b.get(body).copied().is_some_and(is_blank) {
                body += 1;
            }
        }
        Some(_) => return None,
    }
    Some(Checkbox { mark, close, body })
}

/// Открывающее ограждение блока кода: символ и длина.
fn open_fence(trimmed: &str) -> Option<(u8, usize)> {
    let ch = *trimmed.as_bytes().first()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let len = trimmed.bytes().take_while(|b| *b == ch).count();
    if len < 3 || (ch == b'`' && trimmed[len..].contains('`')) {
        return None;
    }
    Some((ch, len))
}

/// Закрывающее ограждение: тот же символ, не короче открывающего, дальше только пробелы.
fn closes_fence(trimmed: &str, (ch, len): (u8, usize)) -> bool {
    let run = trimmed.bytes().take_while(|b| *b == ch).count();
    run >= len && trimmed[run..].trim().is_empty()
}

fn scan(body: &str) -> Vec<Scanned<'_>> {
    let mut fence: Option<(u8, usize)> = None;
    body.split_inclusive('\n')
        .map(|raw| {
            let (content, _) = split_eol(raw);
            let trimmed = content.trim_start_matches([' ', '\t']);
            let checkbox = match fence {
                Some(open) => {
                    if closes_fence(trimmed, open) {
                        fence = None;
                    }
                    None
                }
                None => match open_fence(trimmed) {
                    Some(open) => {
                        fence = Some(open);
                        None
                    }
                    None => lex(content),
                },
            };
            Scanned { raw, checkbox }
        })
        .collect()
}

/// Ищет срок в самом конце текста: `@ГГГГ-ММ-ДД` или `@ГГГГ-ММ-ДД ЧЧ:ММ`, перед `@` пробел
/// или начало. Возвращает позицию `@` и срок. `\@…` и `a@b.ru` сроком не считаются.
fn find_due(text: &str) -> Option<(usize, Due)> {
    let text = text.trim_end();
    let token_start = |s: &str| {
        s.char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i + c.len_utf8())
    };
    let last = token_start(text);
    let token = &text[last..];
    let is_time = token.len() == 5 && token.as_bytes().get(2) == Some(&b':');
    if is_time {
        let head = text[..last].trim_end();
        let at = token_start(head);
        let date = head[at..].strip_prefix('@')?;
        let due = format!("{date} {token}").parse::<Due>().ok()?;
        due.time?;
        return Some((at, due));
    }
    let due = token.strip_prefix('@')?.parse::<Due>().ok()?;
    Some((last, due))
}

fn item_of(line: usize, content: &str, cb: Checkbox) -> ParsedItem {
    let rest = &content[cb.body..];
    let (text, due) = match find_due(rest) {
        Some((at, due)) => (rest[..at].trim_end(), Some(due)),
        None => (rest.trim_end(), None),
    };
    ParsedItem {
        line,
        text: text.to_string(),
        done: content.as_bytes().get(cb.mark) != Some(&b' '),
        due,
    }
}

/// Находит чекбоксы (`-`, `*`, `+`, `1.`, любая вложенность), пропуская блоки кода.
pub fn parse(body: &str) -> Vec<ParsedItem> {
    scan(body)
        .into_iter()
        .enumerate()
        .filter_map(|(line, s)| {
            let cb = s.checkbox?;
            Some(item_of(line, split_eol(s.raw).0, cb))
        })
        .collect()
}

/// Дописывает markdown в конец тела, не меняя существующий текст.
///
/// Между старым и новым — одна граница: чекбокс после чекбокса без пустой строки, иначе с пустой.
/// Переводы строк берутся из тела (`\r\n`, если они там есть). Незакрытое ограждение кода
/// (` ``` ` или `~~~`) сначала закрывается тем же символом и длиной, иначе добавленный чекбокс
/// попал бы внутрь блока. Результат заканчивается переводом строки.
pub fn append_block(body: &str, addition: &str) -> String {
    let eol = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let addition = addition.replace("\r\n", "\n");
    let addition = addition.trim_end_matches('\n').replace('\n', eol);
    if body.is_empty() {
        return format!("{addition}{eol}");
    }
    let mut out = body.to_owned();
    if !out.ends_with('\n') {
        out.push_str(eol);
    }
    // Состояние ограждения после последней строки тела.
    let mut fence: Option<(u8, usize)> = None;
    for raw in body.split_inclusive('\n') {
        let (content, _) = split_eol(raw);
        let trimmed = content.trim_start_matches([' ', '\t']);
        match fence {
            Some(open) if closes_fence(trimmed, open) => fence = None,
            Some(_) => {}
            None => fence = open_fence(trimmed),
        }
    }
    let mut last_is_checkbox = false;
    if let Some((ch, len)) = fence {
        out.push_str(&String::from_utf8_lossy(&vec![ch; len]));
        out.push_str(eol);
    } else if let Some(raw) = out.split_inclusive('\n').next_back() {
        let (content, _) = split_eol(raw);
        last_is_checkbox = lex(content).is_some();
    }
    let first = addition.lines().next().unwrap_or("");
    let ends_blank = out
        .split_inclusive('\n')
        .next_back()
        .is_some_and(|l| split_eol(l).0.trim().is_empty());
    if !ends_blank && !(last_is_checkbox && lex(first).is_some()) {
        out.push_str(eol);
    }
    out.push_str(&addition);
    out.push_str(eol);
    out
}

/// Заменяет чекбокс в строке `item.line` на новое состояние, сохраняя отступ и маркер.
pub fn rewrite(body: &str, item: &ParsedItem) -> Result<String> {
    if item.text.contains(['\n', '\r']) {
        return Err(Error::Invalid(
            "текст чекбокса должен быть в одну строку".into(),
        ));
    }
    let no_checkbox = || {
        Error::Invalid(format!(
            "в строке {} нет чекбокса — обновите задачу и повторите",
            item.line + 1
        ))
    };
    let mut out = String::with_capacity(body.len() + 32);
    let mut found = false;
    for (n, raw) in body.split_inclusive('\n').enumerate() {
        if n != item.line {
            out.push_str(raw);
            continue;
        }
        found = true;
        let (content, eol) = split_eol(raw);
        let cb = lex(content).ok_or_else(no_checkbox)?;
        let current = item_of(n, content, cb);
        let old_mark = content.as_bytes().get(cb.mark).copied().unwrap_or(b' ');
        let mark = match (item.done, old_mark) {
            (false, _) => ' ',
            (true, b'X') => 'X',
            (true, _) => 'x',
        };
        out.push_str(&content[..cb.mark]);
        out.push(mark);
        if current.text == item.text && current.due == item.due {
            // Текст и срок те же: меняем только галочку, остальное сохраняем как есть.
            out.push_str(&content[cb.mark + 1..]);
        } else {
            out.push_str(&content[cb.mark + 1..cb.close]);
            let mut tail = item.text.clone();
            if let (None, Some((at, _))) = (item.due, find_due(&tail)) {
                // Иначе при следующем разборе хвост текста стал бы сроком.
                tail.insert(at, '\\');
            }
            if let Some(due) = item.due {
                if !tail.is_empty() {
                    tail.push(' ');
                }
                tail.push('@');
                tail.push_str(&due.to_string());
            }
            if !tail.is_empty() {
                let gap = &content[cb.close..cb.body];
                out.push_str(if gap.is_empty() { " " } else { gap });
                out.push_str(&tail);
            }
        }
        out.push_str(eol);
    }
    if found { Ok(out) } else { Err(no_checkbox()) }
}

/// Превращает сроки на русском в конце чекбоксов (`@завтра 15:00`) в формат хранения.
pub fn normalize_dues(body: &str, today: NaiveDate) -> String {
    let mut out = String::with_capacity(body.len());
    for line in scan(body) {
        let Some(cb) = line.checkbox else {
            out.push_str(line.raw);
            continue;
        };
        let (content, eol) = split_eol(line.raw);
        let region = &content[cb.body..];
        let text = region.trim_end();
        let replaced = if find_due(text).is_some() {
            None
        } else {
            text.char_indices()
                .filter(|&(i, c)| {
                    c == '@'
                        && text[..i]
                            .chars()
                            .next_back()
                            .is_none_or(char::is_whitespace)
                })
                .find_map(|(i, _)| Some((i, parse_human(&text[i + 1..], today)?)))
        };
        match replaced {
            Some((at, due)) => {
                out.push_str(&content[..cb.body]);
                out.push_str(&text[..at]);
                out.push('@');
                out.push_str(&due.to_string());
                out.push_str(&region[text.len()..]);
                out.push_str(eol);
            }
            None => out.push_str(line.raw),
        }
    }
    out
}

/// Убирает разметку: `**Позвонить** [Ане](tel:1)` → `Позвонить Ане`.
pub fn plain_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for event in Parser::new_ext(text, Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Text(t) | Event::Code(t) => out.push_str(&t),
            Event::SoftBreak | Event::HardBreak | Event::End(_) => out.push(' '),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Мера похожести двух текстов от 0 до 1: коэффициент Дайса по биграммам без учёта регистра.
fn similarity(a: &str, b: &str) -> f64 {
    let bigrams = |s: &str| -> Vec<(char, char)> {
        let chars: Vec<char> = s.to_lowercase().chars().collect();
        chars.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let (x, y) = (bigrams(a), bigrams(b));
    if x.is_empty() || y.is_empty() {
        return if a.to_lowercase() == b.to_lowercase() {
            1.0
        } else {
            0.0
        };
    }
    let mut pool = y.clone();
    let mut shared = 0usize;
    for g in &x {
        if let Some(pos) = pool.iter().position(|p| p == g) {
            pool.swap_remove(pos);
            shared += 1;
        }
    }
    (2 * shared) as f64 / (x.len() + y.len()) as f64
}

/// Порог, с которого два текста считаются правкой одного чекбокса.
const SIMILAR: f64 = 0.5;

/// Сопоставляет старые чекбоксы новым: для каждого нового — индекс старого или `None`.
///
/// Точное совпадение текста (дубликаты — по порядку) → похожий текст → та же позиция, если число
/// чекбоксов не изменилось. Каждый старый используется не больше одного раза.
pub fn reconcile(old: &[ParsedItem], new: &[ParsedItem]) -> Vec<Option<usize>> {
    let mut result: Vec<Option<usize>> = vec![None; new.len()];
    let mut taken: HashSet<usize> = HashSet::new();

    for (i, n) in new.iter().enumerate() {
        if let Some(j) = (0..old.len()).find(|j| !taken.contains(j) && old[*j].text == n.text) {
            taken.insert(j);
            result[i] = Some(j);
        }
    }

    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (i, n) in new.iter().enumerate().filter(|(i, _)| result[*i].is_none()) {
        for (j, o) in old.iter().enumerate().filter(|(j, _)| !taken.contains(j)) {
            let score = similarity(&plain_text(&o.text), &plain_text(&n.text));
            if score >= SIMILAR {
                pairs.push((score, i, j));
            }
        }
    }
    // Сначала самые похожие; при равенстве — ближайшие по позиции, затем по порядку.
    pairs.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(a.1.abs_diff(a.2).cmp(&b.1.abs_diff(b.2)))
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
    });
    for (_, i, j) in pairs {
        if result[i].is_none() && !taken.contains(&j) {
            taken.insert(j);
            result[i] = Some(j);
        }
    }

    if old.len() == new.len() {
        for (i, slot) in result.iter_mut().enumerate() {
            if slot.is_none() && taken.insert(i) {
                *slot = Some(i);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn due(s: &str) -> Option<Due> {
        Some(s.parse().unwrap())
    }
    fn item(text: &str) -> ParsedItem {
        ParsedItem {
            line: 0,
            text: text.into(),
            done: false,
            due: None,
        }
    }
    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
    }

    #[test]
    fn parses_markers_and_indents() {
        let body =
            "- [ ] a\n* [x] b\n+ [X] c\n1. [ ] d\n2) [ ] e\n  - [ ] f\n\t- [ ] g\n\t\t* [x] h\n";
        let items = parse(body);
        let texts: Vec<_> = items
            .iter()
            .map(|i| (i.line, i.text.as_str(), i.done))
            .collect();
        assert_eq!(
            texts,
            [
                (0, "a", false),
                (1, "b", true),
                (2, "c", true),
                (3, "d", false),
                (4, "e", false),
                (5, "f", false),
                (6, "g", false),
                (7, "h", true)
            ]
        );
    }

    #[test]
    fn rejects_non_checkboxes() {
        for s in [
            "- [] a",
            "- [-] a",
            "-[ ] a",
            "- [ ]a",
            "[ ] a",
            "text - [ ] a",
            "- [xx] a",
            "1.[ ] a",
            "- ",
            "# - [ ] a",
            "> - [ ] a",
        ] {
            assert!(parse(s).is_empty(), "{s:?}");
        }
    }

    #[test]
    fn empty_checkbox_is_allowed() {
        for s in ["- [ ]", "- [ ] ", "- [ ]\n", "- [ ]   \n"] {
            let items = parse(s);
            assert_eq!(items.len(), 1, "{s:?}");
            assert_eq!(items[0].text, "");
        }
    }

    #[test]
    fn parses_due_only_at_the_end() {
        let items = parse(
            "- [ ] a @2026-12-25\n\
             - [ ] b @2026-12-25 15:00\n\
             - [ ] c @2026-12-25 15:00  \n\
             - [ ] @2026-12-25\n\
             - [ ] d @2026-12-25 text\n\
             - [ ] e\\@2026-12-25\n\
             - [ ] f \\@2026-12-25\n\
             - [ ] a@b.ru\n\
             - [ ] ping @ник\n\
             - [ ] g@2026-12-25\n\
             - [ ] h @2026-02-30\n\
             - [ ] i (@2026-12-25)\n\
             - [ ] j @2026-12-25T10:00\n",
        );
        let got: Vec<_> = items.iter().map(|i| (i.text.as_str(), i.due)).collect();
        assert_eq!(
            got,
            [
                ("a", due("2026-12-25")),
                ("b", due("2026-12-25 15:00")),
                ("c", due("2026-12-25 15:00")),
                ("", due("2026-12-25")),
                ("d @2026-12-25 text", None),
                ("e\\@2026-12-25", None),
                ("f \\@2026-12-25", None),
                ("a@b.ru", None),
                ("ping @ник", None),
                ("g@2026-12-25", None),
                ("h @2026-02-30", None),
                ("i (@2026-12-25)", None),
                ("j", due("2026-12-25 10:00")),
            ]
        );
    }

    #[test]
    fn skips_code_fences() {
        let body = "- [ ] a\n```\n- [ ] no\n```\n- [ ] b\n~~~~\n- [ ] no\n~~~\n- [ ] still no\n~~~~\n- [ ] c\n````\n```\n- [ ] no\n````\n- [ ] d\n";
        let texts: Vec<_> = parse(body).into_iter().map(|i| i.text).collect();
        assert_eq!(texts, ["a", "b", "c", "d"]);
        // Незакрытое ограждение скрывает всё до конца.
        assert!(parse("```\n- [ ] x\n").is_empty());
    }

    #[test]
    fn crlf_is_preserved_by_rewrite() {
        let body = "# T\r\n- [ ] a @2026-12-25\r\n- [ ] b\r\n";
        let items = parse(body);
        assert_eq!(items[0].text, "a");
        let mut it = items[0].clone();
        it.done = true;
        assert_eq!(
            rewrite(body, &it).unwrap(),
            "# T\r\n- [x] a @2026-12-25\r\n- [ ] b\r\n"
        );
        it.text = "z".into();
        it.due = due("2026-12-26 09:00");
        assert_eq!(
            rewrite(body, &it).unwrap(),
            "# T\r\n- [x] z @2026-12-26 09:00\r\n- [ ] b\r\n"
        );
    }

    #[test]
    fn rewrite_changes_one_line_only() {
        let cases = [
            "- [ ] a\n- [ ] b\n- [ ] c\n",
            "- [ ] a\n- [ ] b\n- [ ] c",
            "intro\n\n  1. [ ]   b  @2026-12-25  \n\ntail\n",
            "- [ ] a\n\t* [X] b\n",
        ];
        for body in cases {
            for target in parse(body) {
                // Без изменений: ровно то же тело.
                assert_eq!(rewrite(body, &target).unwrap(), body);
                let mut changed = target.clone();
                changed.done = !changed.done;
                changed.text = "новый".into();
                changed.due = due("2027-01-02");
                let out = rewrite(body, &changed).unwrap();
                let before: Vec<_> = body.split_inclusive('\n').collect();
                let after: Vec<_> = out.split_inclusive('\n').collect();
                assert_eq!(before.len(), after.len());
                for (n, (b, a)) in before.iter().zip(&after).enumerate() {
                    if n != target.line {
                        assert_eq!(b, a);
                    } else {
                        assert_eq!(b.ends_with('\n'), a.ends_with('\n'));
                    }
                }
                let reparsed = parse(&out);
                let got = reparsed.iter().find(|i| i.line == target.line).unwrap();
                assert_eq!(got, &changed);
            }
        }
    }

    #[test]
    fn rewrite_keeps_indent_marker_and_x_case() {
        let body = "x\n\t2) [ ] a\n";
        let mut it = parse(body)[0].clone();
        it.done = true;
        assert_eq!(rewrite(body, &it).unwrap(), "x\n\t2) [x] a\n");
        let body = "- [X] a";
        let mut it = parse(body)[0].clone();
        it.text = "b".into();
        assert_eq!(rewrite(body, &it).unwrap(), "- [X] b");
        it.done = false;
        it.due = None;
        assert_eq!(rewrite(body, &it).unwrap(), "- [ ] b");
    }

    #[test]
    fn rewrite_removes_due_and_handles_empty() {
        let body = "- [ ] a @2026-12-25\n";
        let mut it = parse(body)[0].clone();
        it.due = None;
        assert_eq!(rewrite(body, &it).unwrap(), "- [ ] a\n");
        it.text = String::new();
        assert_eq!(rewrite(body, &it).unwrap(), "- [ ]\n");
        it.due = due("2026-12-25");
        assert_eq!(rewrite(body, &it).unwrap(), "- [ ] @2026-12-25\n");
    }

    #[test]
    fn rewrite_escapes_text_that_looks_like_due() {
        let body = "- [ ] a\n";
        let mut it = parse(body)[0].clone();
        it.text = "встреча @2026-12-25".into();
        let out = rewrite(body, &it).unwrap();
        assert_eq!(out, "- [ ] встреча \\@2026-12-25\n");
        assert_eq!(parse(&out)[0].due, None);
    }

    #[test]
    fn rewrite_errors() {
        let body = "text\n- [ ] a\n";
        let mut it = parse(body)[0].clone();
        it.line = 0;
        assert!(matches!(rewrite(body, &it), Err(Error::Invalid(_))));
        it.line = 9;
        assert!(matches!(rewrite(body, &it), Err(Error::Invalid(_))));
        it.line = 1;
        it.text = "a\nb".into();
        assert!(matches!(rewrite(body, &it), Err(Error::Invalid(_))));
    }

    #[test]
    fn normalize_converts_human_dues() {
        let body = "- [ ] a @завтра\n- [ ] b @завтра 15:00\n- [x] c @25 декабря в 15:00\n- [ ] d @в пятницу\n";
        assert_eq!(
            normalize_dues(body, today()),
            "- [ ] a @2026-12-22\n- [ ] b @2026-12-22 15:00\n- [x] c @2026-12-25 15:00\n- [ ] d @2026-12-25\n"
        );
    }

    #[test]
    fn normalize_leaves_the_rest_alone() {
        let body = "завтра @завтра\n- [ ] a @2026-12-25\n- [ ] @ник завтра\n- [ ] a@b.ru\n- [ ] b @завтра позвонить\n- [ ] \\@завтра\n```\n- [ ] x @завтра\n```\n- [ ] y @blah\n- [ ] z @";
        assert_eq!(normalize_dues(body, today()), body);
    }

    #[test]
    fn normalize_preserves_crlf_and_trailing_space() {
        let body = "- [ ] a @завтра  \r\n- [ ] b @сегодня";
        assert_eq!(
            normalize_dues(body, today()),
            "- [ ] a @2026-12-22  \r\n- [ ] b @2026-12-21"
        );
    }

    #[test]
    fn plain_text_strips_markup() {
        assert_eq!(plain_text("**Позвонить** [Ане](tel:1)"), "Позвонить Ане");
        assert_eq!(
            plain_text("`код` и *курсив* и ~~старое~~"),
            "код и курсив и старое"
        );
        assert_eq!(plain_text("![картинка](a.png) подпись"), "картинка подпись");
        assert_eq!(plain_text("a\n b"), "a b");
        assert_eq!(plain_text(""), "");
        assert_eq!(plain_text("  много   пробелов  "), "много пробелов");
    }

    #[test]
    fn plain_text_of_plain_text_is_identity() {
        for s in [
            "Позвонить Ане",
            "Купить 2 кг яблок, 3 шт. груш",
            "a@b.ru",
            "написать @ник",
            "x < y & z > w",
            "100% готово (почти)",
        ] {
            assert_eq!(plain_text(s), s);
        }
    }

    #[test]
    fn reconcile_exact_and_duplicates() {
        let old = [item("a"), item("b"), item("a")];
        let new = [item("b"), item("a"), item("a")];
        assert_eq!(reconcile(&old, &new), [Some(1), Some(0), Some(2)]);
    }

    #[test]
    fn reconcile_similar_text() {
        let old = [item("Позвонить Ане"), item("Купить молоко")];
        let new = [
            item("Купить молоко и хлеб"),
            item("Позвонить Ане завтра"),
            item("Совсем другое"),
        ];
        assert_eq!(reconcile(&old, &new), [Some(1), Some(0), None]);
    }

    #[test]
    fn reconcile_same_position_only_when_count_same() {
        assert_eq!(reconcile(&[item("alpha")], &[item("омега")]), [Some(0)]);
        // Строку удалили, остальные не похожи: чужой чекбокс не наследуется.
        let old = [item("alpha"), item("beta"), item("gamma")];
        let new = [item("alpha"), item("gamma")];
        assert_eq!(reconcile(&old, &new), [Some(0), Some(2)]);
        let new = [item("alpha"), item("Новый пункт")];
        assert_eq!(reconcile(&old, &new), [Some(0), None]);
    }

    #[test]
    fn reconcile_uses_each_old_once_and_handles_empty() {
        let old = [item("задача один")];
        let new = [item("задача один!"), item("задача один?")];
        let r = reconcile(&old, &new);
        assert_eq!(r.iter().flatten().count(), 1);
        assert_eq!(reconcile(&[], &new), [None, None]);
        assert!(reconcile(&old, &[]).is_empty());
        assert_eq!(reconcile(&[item("")], &[item("")]), [Some(0)]);
    }
}
