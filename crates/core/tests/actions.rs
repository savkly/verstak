//! Создание задач: шаблоны, сроки на русском, задачи из встреч.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{NaiveDate, NaiveDateTime};
use verstak_core::actions::{create_task, create_task_from_event};
use verstak_core::checklist::parse;
use verstak_core::{
    CalendarEvent, ColumnId, Error, NewTemplate, Store, TemplateChoice, TemplateId,
};

fn now() -> NaiveDateTime {
    // Понедельник.
    NaiveDate::from_ymd_opt(2026, 12, 21)
        .unwrap()
        .and_hms_opt(9, 5, 0)
        .unwrap()
}

fn setup() -> (Store, ColumnId, verstak_core::BoardId) {
    let mut store = Store::open_in_memory().unwrap();
    let board = store.create_board("Работа", &[]).unwrap();
    let column = store.board_view(board.id).unwrap().columns[0].column.id;
    (store, column, board.id)
}

fn template(
    store: &mut Store,
    board: verstak_core::BoardId,
    body: &str,
    default: bool,
) -> TemplateId {
    store
        .create_template(&NewTemplate {
            board_id: board,
            name: format!("шаблон {body}"),
            body: body.into(),
            is_default: default,
        })
        .unwrap()
        .id
}

fn event() -> CalendarEvent {
    CalendarEvent {
        key: "ev-1@2026-12-25T15:00".into(),
        title: "  Планёрка  ".into(),
        start: NaiveDate::from_ymd_opt(2026, 12, 25)
            .unwrap()
            .and_hms_opt(15, 0, 0)
            .unwrap(),
        end: NaiveDate::from_ymd_opt(2026, 12, 25)
            .unwrap()
            .and_hms_opt(16, 0, 0)
            .unwrap(),
        all_day: false,
        location: Some("Офис".into()),
        url: None,
        notes: Some("- [ ] не задача @2026-12-30".into()),
        attendees: vec!["Аня".into()],
        calendar: "Работа".into(),
    }
}

#[test]
fn title_is_trimmed_and_must_not_be_empty() {
    let (mut store, column, _) = setup();
    let task = create_task(
        &mut store,
        column,
        "  Отчёт \n",
        TemplateChoice::Empty,
        now(),
    )
    .unwrap();
    assert_eq!(task.title, "Отчёт");
    assert_eq!(task.body, "");
    for bad in ["", "   ", "\n\t"] {
        let err = create_task(&mut store, column, bad, TemplateChoice::Empty, now()).unwrap_err();
        assert!(matches!(err, Error::Invalid(_)), "{bad:?}");
    }
}

#[test]
fn unknown_column_is_not_found() {
    let (mut store, _, _) = setup();
    let err =
        create_task(&mut store, ColumnId(999), "x", TemplateChoice::Empty, now()).unwrap_err();
    assert!(matches!(err, Error::NotFound(_)));
}

#[test]
fn default_template_is_rendered_and_dues_are_normalized() {
    let (mut store, column, board) = setup();
    template(
        &mut store,
        board,
        "# {{название}} ({{доска}})\n- [ ] Позвонить @{{дата+1}} 10:00\n- [ ] Проверить @завтра 15:00\n- [ ] Сдать @в пятницу\n",
        true,
    );
    let task = create_task(&mut store, column, "Отчёт", TemplateChoice::Default, now()).unwrap();
    assert_eq!(
        task.body,
        "# Отчёт (Работа)\n- [ ] Позвонить @2026-12-22 10:00\n- [ ] Проверить @2026-12-22 15:00\n- [ ] Сдать @2026-12-25\n"
    );
    assert_eq!(store.items(task.id).unwrap().len(), 3);
}

#[test]
fn default_without_default_template_and_empty_choice() {
    let (mut store, column, board) = setup();
    let plain = template(&mut store, board, "- [ ] из шаблона", false);
    let a = create_task(&mut store, column, "A", TemplateChoice::Default, now()).unwrap();
    assert_eq!(a.body, "");
    let b = create_task(
        &mut store,
        column,
        "B",
        TemplateChoice::Template(plain),
        now(),
    )
    .unwrap();
    assert_eq!(b.body, "- [ ] из шаблона");
    template(&mut store, board, "по умолчанию", true);
    let c = create_task(&mut store, column, "C", TemplateChoice::Empty, now()).unwrap();
    assert_eq!(c.body, "");
}

#[test]
fn missing_template_is_not_found() {
    let (mut store, column, _) = setup();
    let err = create_task(
        &mut store,
        column,
        "A",
        TemplateChoice::Template(TemplateId(42)),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, Error::NotFound(_)));
}

#[test]
fn event_task_uses_event_body_by_default() {
    let (mut store, column, _) = setup();
    let task = create_task_from_event(&mut store, column, &event(), TemplateChoice::Default, now())
        .unwrap();
    assert_eq!(task.title, "Планёрка");
    assert_eq!(task.event_key.as_deref(), Some("ev-1@2026-12-25T15:00"));
    let items = parse(&task.body);
    assert_eq!(
        items.len(),
        1,
        "описание не должно давать чекбоксов:\n{}",
        task.body
    );
    assert_eq!(items[0].due, Some("2026-12-25 15:00".parse().unwrap()));
}

#[test]
fn event_task_uses_default_template_with_event_fields() {
    let (mut store, column, board) = setup();
    template(
        &mut store,
        board,
        "Где: {{место}}\n- [ ] Итоги @{{дата+1}} {{время}}\n",
        true,
    );
    let task = create_task_from_event(&mut store, column, &event(), TemplateChoice::Default, now())
        .unwrap();
    assert_eq!(task.body, "Где: Офис\n- [ ] Итоги @2026-12-26 15:00\n");
}

#[test]
fn event_task_is_created_once() {
    let (mut store, column, _) = setup();
    let first =
        create_task_from_event(&mut store, column, &event(), TemplateChoice::Default, now())
            .unwrap();
    let again =
        create_task_from_event(&mut store, column, &event(), TemplateChoice::Empty, now()).unwrap();
    assert_eq!(first, again);
    assert_eq!(store.event_tasks().unwrap().len(), 1);
}

#[test]
fn event_task_empty_choice_and_blank_title() {
    let (mut store, column, _) = setup();
    let mut e = event();
    e.title = "  ".into();
    let task =
        create_task_from_event(&mut store, column, &e, TemplateChoice::Empty, now()).unwrap();
    assert_eq!(task.title, "Встреча");
    assert_eq!(task.body, "");
}
