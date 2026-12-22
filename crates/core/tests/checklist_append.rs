//! `checklist::append_block`: дописывание markdown в конец тела.

use verstak_core::checklist::{append_block, parse};

#[test]
fn empty_body_becomes_addition_with_trailing_newline() {
    assert_eq!(append_block("", "- [ ] a"), "- [ ] a\n");
    assert_eq!(append_block("", "- [ ] a\n"), "- [ ] a\n");
}

#[test]
fn checkbox_after_checkbox_has_no_blank_line() {
    assert_eq!(append_block("- [ ] a\n", "- [ ] b"), "- [ ] a\n- [ ] b\n");
    assert_eq!(append_block("- [x] a", "- [ ] b"), "- [x] a\n- [ ] b\n");
}

#[test]
fn other_text_is_separated_by_one_blank_line() {
    assert_eq!(append_block("Текст", "- [ ] b"), "Текст\n\n- [ ] b\n");
    assert_eq!(append_block("Текст\n\n", "- [ ] b"), "Текст\n\n- [ ] b\n");
    assert_eq!(append_block("- [ ] a\n", "Заметка"), "- [ ] a\n\nЗаметка\n");
}

#[test]
fn crlf_is_preserved() {
    assert_eq!(
        append_block("- [ ] a\r\n", "- [ ] b\n- [ ] c"),
        "- [ ] a\r\n- [ ] b\r\n- [ ] c\r\n"
    );
    assert_eq!(
        append_block("Текст\r\n", "- [ ] b"),
        "Текст\r\n\r\n- [ ] b\r\n"
    );
}

#[test]
fn unclosed_fence_is_closed_with_same_marker() {
    assert_eq!(
        append_block("```rust\nlet a = 1;\n", "- [ ] b"),
        "```rust\nlet a = 1;\n```\n\n- [ ] b\n"
    );
    assert_eq!(
        append_block("~~~~\ncode", "- [ ] b"),
        "~~~~\ncode\n~~~~\n\n- [ ] b\n"
    );
    // Закрытый блок не трогаем.
    assert_eq!(
        append_block("```\nx\n```\n", "- [ ] b"),
        "```\nx\n```\n\n- [ ] b\n"
    );
}

#[test]
fn appended_checkbox_is_always_found_and_old_text_is_kept() {
    let bodies = [
        "",
        "Текст",
        "- [ ] a",
        "- [ ] a\n",
        "- [x] a\r\n- [ ] b\r\n",
        "```\n- [ ] в коде\n",
        "~~~md\n- [ ] в коде\n~~~\n",
        "````\n```\n- [ ] в коде\n",
        "> цитата\n",
        "    отступ\n",
        "1. [ ] нумерованный\n",
        "Текст\n\n\n",
    ];
    for body in bodies {
        let before = parse(body).len();
        let out = append_block(body, "- [ ] новый");
        let items = parse(&out);
        assert_eq!(items.len(), before + 1, "{body:?} -> {out:?}");
        assert_eq!(items.last().map(|i| i.text.as_str()), Some("новый"));
        assert!(out.ends_with('\n'), "{out:?}");
        assert!(out.starts_with(body), "{body:?} -> {out:?}");
    }
}
