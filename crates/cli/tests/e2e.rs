//! Сквозные тесты бинарника `verstak`. База — во временной папке (`VERSTAK_DB`).
//! `calendar` и `sync` не запускаются: они вызвали бы системный запрос доступа.

// В тестах unwrap допустим: падение с сообщением — и есть результат.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use assert_cmd::Command;
use chrono::{Days, Local};
use serde_json::Value;
use tempfile::TempDir;

struct Sandbox {
    dir: TempDir,
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|e| panic!("stdout не JSON ({e}): {}", self.stdout))
    }

    fn error_json(&self) -> Value {
        serde_json::from_str(&self.stderr)
            .unwrap_or_else(|e| panic!("stderr не JSON ({e}): {}", self.stderr))
    }
}

impl Sandbox {
    fn new() -> Self {
        Self {
            dir: TempDir::new().unwrap(),
        }
    }

    fn command(&self) -> Command {
        let mut cmd = assert_cmd::cargo::cargo_bin_cmd!("verstak");
        cmd.env("VERSTAK_DB", self.dir.path().join("verstak.db"))
            .env_remove("VERSTAK_BOARD")
            .env_remove("EDITOR")
            .env_remove("VISUAL")
            .env_remove("NO_COLOR");
        cmd
    }

    fn run_with(&self, args: &[&str], envs: &[(&str, &str)], stdin: Option<&str>) -> Run {
        let mut cmd = self.command();
        cmd.args(args);
        for (key, value) in envs {
            cmd.env(key, value);
        }
        if let Some(text) = stdin {
            cmd.write_stdin(text.to_string());
        }
        let output = cmd.output().unwrap();
        Run {
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn run(&self, args: &[&str]) -> Run {
        self.run_with(args, &[], None)
    }

    /// Команда должна завершиться успехом; возвращает stdout.
    fn ok(&self, args: &[&str]) -> String {
        let run = self.run(args);
        assert_eq!(
            run.code, 0,
            "{args:?}\nstdout: {}\nstderr: {}",
            run.stdout, run.stderr
        );
        run.stdout
    }

    fn ok_json(&self, args: &[&str]) -> Value {
        let mut full = vec!["--json"];
        full.extend_from_slice(args);
        let run = self.run(&full);
        assert_eq!(run.code, 0, "{args:?}\nstderr: {}", run.stderr);
        run.json()
    }
}

fn iso_in(days: u64) -> String {
    Local::now()
        .date_naive()
        .checked_add_days(Days::new(days))
        .unwrap()
        .format("%Y-%m-%d")
        .to_string()
}

#[test]
fn main_scenario_board_task_due_item_today_search_json() {
    let sb = Sandbox::new();
    let created = sb.ok_json(&[
        "board",
        "create",
        "Работа",
        "--columns",
        "Идеи,В работе,Готово",
    ]);
    assert_eq!(created["name"], "Работа");

    let text = sb.ok(&["board", "list"]);
    assert!(text.contains("Работа"), "{text}");
    assert!(text.contains("0 задач"), "{text}");

    // Просроченный срок задан ISO, второй — по-русски.
    let task = sb.ok_json(&[
        "task",
        "add",
        "Позвонить Ане",
        "--due",
        "2000-01-01",
        "--body",
        "Про договор",
    ]);
    let id = task["id"].as_i64().unwrap().to_string();
    assert!(
        task["body"]
            .as_str()
            .unwrap()
            .contains("- [ ] Позвонить Ане @2000-01-01"),
        "{task}"
    );
    assert!(
        task["body"].as_str().unwrap().starts_with("Про договор"),
        "{task}"
    );

    sb.ok(&["task", "append", &id, "- [ ] Отправить отчёт @завтра 15:00"]);
    let shown = sb.ok_json(&["task", "show", &id]);
    let expected = format!("- [ ] Отправить отчёт @{} 15:00", iso_in(1));
    assert!(
        shown["body"].as_str().unwrap().contains(&expected),
        "{shown}"
    );
    let items = shown["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{shown}");

    // Сегодня: просроченный пункт помечен «!».
    let today = sb.ok(&["today"]);
    assert!(today.contains("Просрочено"), "{today}");
    assert!(today.contains("! "), "{today}");
    assert!(today.contains("Позвонить Ане"), "{today}");
    assert!(!today.contains("Отправить отчёт"), "{today}");
    assert!(!today.contains('\x1b'), "цвет не должен попадать в pipe");

    let week = sb.ok(&["today", "--days", "3"]);
    assert!(week.contains("Отправить отчёт"), "{week}");
    assert!(week.contains("Завтра"), "{week}");

    // Выполняем просроченный пункт.
    let overdue_item = items
        .iter()
        .find(|i| i["text"].as_str().unwrap().contains("Позвонить"))
        .unwrap()["id"]
        .as_i64()
        .unwrap()
        .to_string();
    let done = sb.ok_json(&["item", "done", &overdue_item]);
    assert_eq!(done["done"], true);
    let today = sb.ok(&["today"]);
    assert!(!today.contains("Позвонить Ане"), "{today}");
    assert!(today.contains("ничего нет"), "{today}");

    sb.ok(&["item", "undone", &overdue_item]);
    let json_today = sb.ok_json(&["today"]);
    assert_eq!(json_today.as_array().unwrap().len(), 1, "{json_today}");

    // Поиск без учёта регистра, в том числе кириллицы.
    let hits = sb.ok_json(&["search", "ПОЗВОНИТЬ"]);
    assert_eq!(hits.as_array().unwrap().len(), 1, "{hits}");
    assert_eq!(hits[0]["board_name"], "Работа");
    let text = sb.ok(&["search", "договор"]);
    assert!(text.contains("Позвонить Ане"), "{text}");
    assert!(
        sb.ok(&["search", "несуществующее"])
            .contains("ничего не найдено")
    );
}

#[test]
fn board_show_has_columns_cards_counter_and_due() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Дом", "--columns", "Сделать,Готово"]);
    sb.ok(&["task", "add", "Уборка", "--due", "2000-01-01"]);
    let id = "1";
    sb.ok(&["item", "add", id, "Пропылесосить"]);
    let shown = sb.ok(&["board", "show"]);
    assert!(shown.contains("1. Сделать"), "{shown}");
    assert!(shown.contains("2. Готово"), "{shown}");
    assert!(shown.contains("завершающая"), "{shown}");
    assert!(shown.contains("#1"), "{shown}");
    assert!(shown.contains("Уборка"), "{shown}");
    assert!(shown.contains("0/2"), "{shown}");
    assert!(
        shown.contains("! "),
        "просроченное должно быть помечено:\n{shown}"
    );
    assert!(shown.contains("1 задача"), "{shown}");
}

#[test]
fn russian_aliases_work() {
    let sb = Sandbox::new();
    sb.ok(&["доска", "создать", "Дом"]);
    sb.ok(&["задача", "добавить", "Купить хлеб", "--due", "2000-01-01"]);
    assert!(sb.ok(&["сегодня"]).contains("Купить хлеб"));
    assert!(sb.ok(&["поиск", "хлеб"]).contains("Купить хлеб"));
    assert!(sb.ok(&["доска", "список"]).contains("Дом"));
}

#[test]
fn exit_codes() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа"]);

    // 3 — не найдено; в JSON ошибка на stderr.
    let run = sb.run(&["--json", "task", "show", "999"]);
    assert_eq!(run.code, 3, "{}", run.stderr);
    assert_eq!(run.error_json()["error"]["kind"], "not_found");
    assert!(run.stdout.is_empty());
    let run = sb.run(&["task", "show", "999"]);
    assert_eq!(run.code, 3);
    assert!(run.stderr.starts_with("Ошибка:"), "{}", run.stderr);

    let run = sb.run(&["board", "show", "Нет такой"]);
    assert_eq!(run.code, 3, "{}", run.stderr);

    // 2 — неверные аргументы.
    for args in [
        vec!["task", "add"],
        vec!["task", "show", "abc"],
        vec!["nonsense"],
        vec!["task", "add", "X", "--bogus"],
        vec!["task", "add", "X", "--due", "когда-нибудь"],
        vec!["task", "add", "X", "--body", "a", "--body-file", "b"],
        vec!["column", "done", "Входящие"],
    ] {
        let run = sb.run(&args);
        assert_eq!(run.code, 2, "{args:?}: {}", run.stderr);
        assert!(run.stdout.is_empty(), "{args:?}");
    }
    let run = sb.run(&["--json", "task", "add"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.error_json()["error"]["kind"], "usage");

    // Справка и версия — успех.
    assert_eq!(sb.run(&["--help"]).code, 0);
    assert!(sb.run(&["task", "-h"]).stdout.contains("Использование:"));
    assert!(sb.run(&["-V"]).stdout.starts_with("verstak "));
    // Команда без подкоманды — справка и код 2.
    assert_eq!(sb.run(&["board"]).code, 2);
}

#[test]
fn clap_errors_are_russian() {
    let sb = Sandbox::new();
    let run = sb.run(&["tsk"]);
    assert!(
        run.stderr.contains("неизвестная команда «tsk»"),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains("«task»"), "{}", run.stderr);
    let run = sb.run(&["task", "add"]);
    assert!(
        run.stderr.contains("не хватает обязательных аргументов"),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains("<ЗАГОЛОВОК>"), "{}", run.stderr);
    let run = sb.run(&["task", "show", "abc"]);
    assert!(
        run.stderr.contains("неверное значение «abc»"),
        "{}",
        run.stderr
    );
    let run = sb.run(&["task", "add", "X", "--body", "a", "--body-file", "b"]);
    assert!(
        run.stderr.contains("нельзя указывать вместе"),
        "{}",
        run.stderr
    );
    let help = sb.run(&["task", "add", "--help"]).stdout;
    for english in ["Usage:", "Options:", "Arguments:", "Print help"] {
        assert!(!help.contains(english), "{english} в справке:\n{help}");
    }
}

#[test]
fn conflict_exit_code_with_revision() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа"]);
    let task = sb.ok_json(&["task", "add", "Спор", "--body", "первый"]);
    let id = task["id"].as_i64().unwrap().to_string();
    let rev = task["revision"].as_i64().unwrap().to_string();

    // Первый писатель проходит, второй с той же ревизией получает конфликт.
    let first = sb.run(&[
        "task",
        "edit",
        &id,
        "--body",
        "от первого",
        "--revision",
        &rev,
    ]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    let second = sb.run(&[
        "--json",
        "task",
        "edit",
        &id,
        "--body",
        "от второго",
        "--revision",
        &rev,
    ]);
    assert_eq!(second.code, 4, "{}", second.stderr);
    assert_eq!(second.error_json()["error"]["kind"], "conflict");
    let append = sb.run(&["task", "append", &id, "ещё", "--revision", &rev]);
    assert_eq!(append.code, 4);

    // Текст первого писателя цел.
    let shown = sb.ok_json(&["task", "show", &id]);
    assert_eq!(shown["body"], "от первого");

    // Без --revision правка идёт по свежей ревизии и проходит.
    sb.ok(&["task", "edit", &id, "--title", "Новый заголовок"]);
    assert_eq!(
        sb.ok_json(&["task", "show", &id])["title"],
        "Новый заголовок"
    );
}

#[test]
fn delete_nonempty_requires_yes_without_terminal() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа", "--columns", "Идеи,Готово"]);
    sb.ok(&["task", "add", "Дело", "--body", "текст"]);

    let run = sb.run(&["task", "delete", "1"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
    assert!(run.stderr.contains("--yes"), "{}", run.stderr);
    let run = sb.run(&["column", "delete", "Идеи"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
    let run = sb.run(&["board", "delete", "Работа"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
    // Ничего не удалено.
    assert_eq!(sb.ok_json(&["task", "list"]).as_array().unwrap().len(), 1);

    sb.ok(&["task", "delete", "1", "--yes"]);
    assert!(sb.ok(&["task", "list"]).contains("Задач нет"));
    // Пустую колонку и доску можно удалить без вопросов.
    sb.ok(&["column", "delete", "Идеи"]);
    sb.ok(&["board", "delete", "Работа", "-y"]);
    assert!(sb.ok(&["board", "list"]).contains("Досок пока нет"));
}

#[test]
fn board_and_column_resolution_by_name_prefix_number_and_env() {
    let sb = Sandbox::new();
    sb.ok(&[
        "board",
        "create",
        "Работа",
        "--columns",
        "Идеи,В работе,Готово",
    ]);
    sb.ok(&["board", "create", "Разное"]);

    // Две доски без --board и без переменной: ошибка со списком.
    let run = sb.run(&["task", "add", "X"]);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("«Работа»") && run.stderr.contains("«Разное»"),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains("VERSTAK_BOARD"), "{}", run.stderr);

    // Неоднозначный префикс.
    let run = sb.run(&["task", "add", "X", "--board", "Ра"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("нескольким"), "{}", run.stderr);

    // Имя без учёта регистра, префикс, номер, переменная.
    sb.ok(&[
        "task",
        "add",
        "Первая",
        "--board",
        "работа",
        "--column",
        "в раб",
    ]);
    sb.ok(&["task", "add", "Вторая", "--board", "Раб", "--column", "3"]);
    let run = sb.run_with(
        &["task", "add", "Третья", "--column", "1"],
        &[("VERSTAK_BOARD", "Работа")],
        None,
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    let cards = sb.ok_json(&["task", "list", "--board", "1"]);
    let cards = cards.as_array().unwrap();
    assert_eq!(cards.len(), 3);
    let titles: Vec<&str> = cards.iter().map(|c| c["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Третья", "Первая", "Вторая"]);

    let in_column = sb.ok(&["task", "list", "--board", "Работа", "--column", "В работе"]);
    assert!(
        in_column.contains("Первая") && !in_column.contains("Вторая"),
        "{in_column}"
    );

    // Номер доски, которой нет.
    assert_eq!(sb.run(&["task", "list", "--board", "99"]).code, 3);
}

#[test]
fn task_move_and_column_operations() {
    let sb = Sandbox::new();
    sb.ok(&[
        "board",
        "create",
        "Работа",
        "--columns",
        "Идеи,В работе,Готово",
    ]);
    sb.ok(&["task", "add", "А"]);
    sb.ok(&["task", "add", "Б"]);
    sb.ok(&["task", "add", "В", "--column", "В работе"]);

    sb.ok(&["task", "move", "1", "в работе", "--position", "1"]);
    let view = sb.ok_json(&["board", "show"]);
    let titles = |col: usize| -> Vec<String> {
        view["columns"][col]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(titles(0), ["Б"]);
    assert_eq!(titles(1), ["А", "В"]);
    sb.ok(&["task", "move", "1", "Готово"]);
    assert_eq!(
        sb.ok_json(&["task", "show", "1"])["column_id"],
        view["columns"][2]["column"]["id"]
    );

    sb.ok(&["column", "add", "Отложено", "--done"]);
    sb.ok(&["column", "rename", "Отложено", "Потом"]);
    sb.ok(&["column", "move", "Потом", "1"]);
    sb.ok(&["column", "done", "Потом", "--off"]);
    sb.ok(&["column", "done", "Идеи", "--on"]);
    let view = sb.ok_json(&["board", "show"]);
    assert_eq!(view["columns"][0]["column"]["name"], "Потом");
    assert_eq!(view["columns"][0]["column"]["is_done"], false);
    assert_eq!(view["columns"][1]["column"]["is_done"], true);

    sb.ok(&["board", "rename", "Работа", "Дела"]);
    assert!(sb.ok(&["board", "list"]).contains("Дела"));
}

#[test]
fn items_and_due_changes_go_through_markdown() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа"]);
    sb.ok(&["task", "add", "Проект", "--body", "Заметка в начале\n"]);
    let item = sb.ok_json(&["item", "add", "1", "Написать план", "--due", "послезавтра"]);
    let item_id = item["id"].as_i64().unwrap().to_string();
    assert_eq!(item["due"], iso_in(2));

    let body = sb.ok_json(&["task", "show", "1"])["body"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(body.starts_with("Заметка в начале"), "{body}");
    assert!(
        body.contains(&format!("- [ ] Написать план @{}", iso_in(2))),
        "{body}"
    );

    let updated = sb.ok_json(&["item", "due", &item_id, "2030-05-06 09:30"]);
    assert_eq!(updated["due"], "2030-05-06 09:30");
    let cleared = sb.ok_json(&["item", "due", &item_id, "--clear"]);
    assert!(cleared["due"].is_null(), "{cleared}");
    let body = sb.ok_json(&["task", "show", "1"])["body"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        body.contains("- [ ] Написать план") && !body.contains('@'),
        "{body}"
    );

    let list = sb.ok(&["item", "list", "1"]);
    assert!(
        list.contains("[ ]") && list.contains("Написать план"),
        "{list}"
    );
    sb.ok(&["item", "done", &item_id]);
    assert!(sb.ok(&["item", "list", "1"]).contains("[x]"));
    assert_eq!(sb.run(&["item", "done", "9999"]).code, 3);
}

#[test]
fn templates_are_used_by_task_add() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа"]);
    let template = sb.ok_json(&[
        "template",
        "create",
        "Встреча",
        "--body",
        "Повестка: {{название}}",
        "--default",
    ]);
    assert_eq!(template["is_default"], true);
    assert!(sb.ok(&["template", "list"]).contains("по умолчанию"));
    assert!(
        sb.ok(&["template", "show", "встреча"])
            .contains("{{название}}")
    );

    let task = sb.ok_json(&["task", "add", "Созвон"]);
    assert!(
        task["body"].as_str().unwrap().contains("Повестка: Созвон"),
        "{task}"
    );
    let plain = sb.ok_json(&["task", "add", "Пустая", "--no-template"]);
    assert_eq!(plain["body"], "");
    let by_name = sb.ok_json(&["task", "add", "По имени", "--template", "Встр"]);
    assert!(by_name["body"].as_str().unwrap().contains("По имени"));

    sb.ok(&["template", "default", "Встреча", "--off"]);
    assert_eq!(
        sb.ok_json(&["task", "add", "Без", "--no-template"])["body"],
        ""
    );
    sb.ok(&["template", "edit", "Встреча", "--body", "Новое"]);
    assert_eq!(
        sb.ok_json(&["template", "show", "Встреча"])["body"],
        "Новое"
    );
    sb.ok(&["template", "delete", "Встреча"]);
    assert_eq!(sb.run(&["template", "show", "Встреча"]).code, 3);
}

#[test]
fn body_from_file_and_stdin() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа"]);
    let file = sb.dir.path().join("body.md");
    std::fs::write(&file, "Из файла\n\n- [ ] пункт @2031-01-02\n").unwrap();
    let task = sb.ok_json(&["task", "add", "Файл", "--body-file", file.to_str().unwrap()]);
    assert!(task["body"].as_str().unwrap().contains("Из файла"));

    let run = sb.run_with(
        &["--json", "task", "add", "Ввод", "--body-file", "-"],
        &[],
        Some("Через stdin\n"),
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.json()["body"], "Через stdin\n");

    let run = sb.run_with(&["task", "append", "2", "-"], &[], Some("Дописано\n"));
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        sb.ok_json(&["task", "show", "2"])["body"],
        "Через stdin\n\nДописано\n"
    );

    assert_eq!(
        sb.run(&["task", "add", "Нет", "--body-file", "/нет/такого"])
            .code,
        3
    );
    // Без флагов правка требует терминал.
    assert_eq!(sb.run(&["task", "edit", "1"]).code, 2);
}

#[test]
fn info_reports_db_path() {
    let sb = Sandbox::new();
    let info = sb.ok_json(&["info"]);
    let expected = sb.dir.path().join("verstak.db");
    assert_eq!(info["db"], expected.to_str().unwrap());
    assert!(
        info["reminders"].is_string() && info["calendar"].is_string(),
        "{info}"
    );
    assert!(sb.ok(&["info"]).contains("База данных:"));
}

#[test]
fn closed_pipe_does_not_panic() {
    use std::process::Stdio;
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа"]);
    for n in 0..40 {
        sb.ok(&[
            "task",
            "add",
            &format!("Задача номер {n}"),
            "--due",
            "2000-01-01",
        ]);
    }
    let mut cmd = std::process::Command::new(assert_cmd::cargo::cargo_bin!("verstak"));
    cmd.args(["task", "list"])
        .env("VERSTAK_DB", sb.dir.path().join("verstak.db"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    // Паника даёт код 101; закрытый pipe — не ошибка.
    assert_ne!(output.status.code(), Some(101));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked"));
}

#[test]
fn append_after_unclosed_code_fence_and_item_add_returns_new_item() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа"]);
    sb.ok(&["task", "add", "Код", "--body", "```\nне закрыт\n"]);
    let item = sb.ok_json(&["item", "add", "1", "Новый пункт"]);
    assert_eq!(item["text"], "Новый пункт", "{item}");
    let items = sb.ok_json(&["item", "list", "1"]);
    assert_eq!(items.as_array().unwrap().len(), 1, "{items}");
}

#[test]
fn delete_nonempty_column_removes_its_tasks() {
    let sb = Sandbox::new();
    sb.ok(&["board", "create", "Работа", "--columns", "Идеи,Готово"]);
    sb.ok(&["task", "add", "Дело"]);
    sb.ok(&["column", "delete", "Идеи", "--yes"]);
    assert!(sb.ok(&["task", "list"]).contains("Задач нет"));
}

#[test]
fn info_shows_sync_state_and_sync_off_works() {
    let sb = Sandbox::new();
    let info = sb.ok_json(&["info"]);
    assert_eq!(info["sync_enabled"], false, "{info}");
    assert!(info["last_sync"].is_null());
    assert!(
        sb.ok(&["info"])
            .contains("Фоновая синхронизация: выключена")
    );
    // `sync off` ничего не запрашивает у системы, поэтому его можно запускать.
    sb.ok(&["sync", "off"]);
    assert_eq!(sb.ok_json(&["sync", "off"])["enabled"], false);
    assert!(sb.ok(&["sync", "--help"]).contains("on"));
}
