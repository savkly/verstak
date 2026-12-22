//! Команды: каждая принимает общий контекст и печатает результат в `Out`.

mod agenda;
mod board;
mod column;
mod item;
mod mac;
mod task;
mod template;

use chrono::{NaiveDate, NaiveDateTime};
use verstak_core::{
    Board, BoardId, BoardView, Column, ColumnView, Store, Template, TemplateChoice,
};

use crate::args::Command;
use crate::error::{CliError, Res};
use crate::input::Env;
use crate::output::Out;
use crate::resolve;

/// Всё, что нужно команде: база, «сейчас», окружение и вывод.
pub struct Ctx<'a> {
    /// Открытая база.
    pub store: Store,
    /// «Сейчас» — берётся один раз в `main`.
    pub now: NaiveDateTime,
    /// Окружение процесса.
    pub env: &'a Env,
    /// Куда печатать.
    pub out: &'a mut Out,
}

impl Ctx<'_> {
    /// Сегодняшний день.
    pub fn today(&self) -> NaiveDate {
        self.now.date()
    }

    /// Доска по правилам: `--board`, единственная или `VERSTAK_BOARD`.
    pub fn board(&self, explicit: Option<&str>) -> Res<Board> {
        let boards = self.store.boards()?;
        resolve::board(&boards, explicit, self.env.board.as_deref()).cloned()
    }

    /// Доска вместе с колонками и карточками.
    pub fn board_view(&self, explicit: Option<&str>) -> Res<BoardView> {
        let board = self.board(explicit)?;
        Ok(self.store.board_view(board.id)?)
    }

    /// Колонка доски по ключу; без ключа — первая.
    pub fn column<'v>(&self, view: &'v BoardView, key: Option<&str>) -> Res<&'v ColumnView> {
        let columns: Vec<Column> = view.columns.iter().map(|c| c.column.clone()).collect();
        let found = resolve::column(&columns, key)?;
        view.columns
            .iter()
            .find(|c| c.column.id == found.id)
            .ok_or_else(|| CliError::internal("Колонка пропала из доски."))
    }

    /// Шаблон по названию (в доске) или номеру.
    pub fn template(&self, key: &str, board: Option<&str>) -> Res<Template> {
        if let Ok(number) = key.trim_start_matches('#').parse::<i64>()
            && let Ok(found) = self.store.template(verstak_core::TemplateId(number))
        {
            return Ok(found);
        }
        let board = self.board(board)?;
        let templates = self.store.templates(board.id)?;
        resolve::template(&templates, key).cloned()
    }

    /// Каким шаблоном наполнить новую задачу доски `board_id`.
    pub fn template_choice(
        &self,
        board_id: BoardId,
        template: Option<&str>,
        none: bool,
    ) -> Res<TemplateChoice> {
        if none {
            return Ok(TemplateChoice::Empty);
        }
        let Some(key) = template else {
            return Ok(TemplateChoice::Default);
        };
        let templates = self.store.templates(board_id)?;
        if let Ok(number) = key.trim_start_matches('#').parse::<i64>()
            && let Some(found) = templates.iter().find(|t| t.id.0 == number)
        {
            return Ok(TemplateChoice::Template(found.id));
        }
        Ok(TemplateChoice::Template(
            resolve::template(&templates, key)?.id,
        ))
    }
}

/// Число карточек доски.
pub fn card_count(view: &BoardView) -> i64 {
    view.columns.iter().map(|c| c.cards.len() as i64).sum()
}

/// Выполняет команду.
pub fn run(command: Command, now: NaiveDateTime, env: &Env, out: &mut Out) -> Res<()> {
    let path = Store::default_path()?;
    if matches!(command, Command::Info) {
        // `info` — диагностика: она должна ответить, даже если база не открывается.
        return mac::info(out, &path, &Store::open(&path).map_err(CliError::from));
    }
    let store = Store::open(&path)?;
    let mut ctx = Ctx {
        store,
        now,
        env,
        out,
    };
    match command {
        Command::Board { cmd } => board::run(&mut ctx, cmd),
        Command::Column { cmd } => column::run(&mut ctx, cmd),
        Command::Task { cmd } => task::run(&mut ctx, cmd),
        Command::Item { cmd } => item::run(&mut ctx, cmd),
        Command::Template { cmd } => template::run(&mut ctx, cmd),
        Command::Today { days } => agenda::today(&mut ctx, days),
        Command::Search { query } => agenda::search(&mut ctx, &query.join(" ")),
        Command::Calendar { cmd } => mac::calendar(&mut ctx, cmd),
        Command::Sync { cmd } => mac::sync(&mut ctx, cmd),
        Command::Info => Ok(()),
    }
}
