//! Команды окна над базой. Имена и аргументы — по `ui/src/api/tauri.ts`; Tauri переводит
//! `board_id` в `boardId`.

use chrono::{Days, Local, NaiveDate};
use tauri::State;
use verstak_core::{
    AgendaItem, Board, BoardId, BoardView, CalendarEvent, Column, ColumnId, ColumnPatch, Due,
    ItemId, NewColumn, NewTemplate, SearchHit, Task, TaskId, TaskPatch, Template, TemplateChoice,
    TemplateId, TemplatePatch, actions, due,
};

use crate::error::CmdResult;
use crate::state::AppState;

/// Местное «сейчас»: часы читаем только здесь, ядро получает время параметром.
fn now() -> chrono::NaiveDateTime {
    Local::now().naive_local()
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

#[tauri::command]
pub(crate) async fn boards(state: State<'_, AppState>) -> CmdResult<Vec<Board>> {
    state.with_store(|store| store.boards())
}

#[tauri::command]
pub(crate) async fn create_board(
    state: State<'_, AppState>,
    name: String,
    columns: Vec<NewColumn>,
) -> CmdResult<Board> {
    state.with_store(|store| store.create_board(&name, &columns))
}

#[tauri::command]
pub(crate) async fn rename_board(
    state: State<'_, AppState>,
    id: BoardId,
    name: String,
) -> CmdResult<Board> {
    state.with_store(|store| store.rename_board(id, &name))
}

#[tauri::command]
pub(crate) async fn delete_board(state: State<'_, AppState>, id: BoardId) -> CmdResult<()> {
    state.with_store(|store| store.delete_board(id))
}

#[tauri::command]
pub(crate) async fn board_view(state: State<'_, AppState>, id: BoardId) -> CmdResult<BoardView> {
    state.with_store(|store| store.board_view(id))
}

#[tauri::command]
pub(crate) async fn create_column(
    state: State<'_, AppState>,
    board_id: BoardId,
    column: NewColumn,
) -> CmdResult<Column> {
    state.with_store(|store| store.create_column(board_id, &column))
}

#[tauri::command]
pub(crate) async fn update_column(
    state: State<'_, AppState>,
    id: ColumnId,
    patch: ColumnPatch,
) -> CmdResult<Column> {
    state.with_store(|store| store.update_column(id, &patch))
}

#[tauri::command]
pub(crate) async fn move_column(
    state: State<'_, AppState>,
    id: ColumnId,
    index: usize,
) -> CmdResult<()> {
    state.with_store(|store| store.move_column(id, index))
}

#[tauri::command]
pub(crate) async fn delete_column(state: State<'_, AppState>, id: ColumnId) -> CmdResult<()> {
    state.with_store(|store| store.delete_column(id))
}

#[tauri::command]
pub(crate) async fn create_task(
    state: State<'_, AppState>,
    column_id: ColumnId,
    title: String,
    template: TemplateChoice,
) -> CmdResult<Task> {
    state.with_store(|store| actions::create_task(store, column_id, &title, template, now()))
}

#[tauri::command]
pub(crate) async fn task(state: State<'_, AppState>, id: TaskId) -> CmdResult<Task> {
    state.with_store(|store| store.task(id))
}

#[tauri::command]
pub(crate) async fn update_task(
    state: State<'_, AppState>,
    id: TaskId,
    patch: TaskPatch,
    base_revision: i64,
) -> CmdResult<Task> {
    state.with_store(|store| store.update_task(id, &patch, Some(base_revision), now()))
}

#[tauri::command]
pub(crate) async fn move_task(
    state: State<'_, AppState>,
    id: TaskId,
    column_id: ColumnId,
    index: usize,
) -> CmdResult<()> {
    state.with_store(|store| store.move_task(id, column_id, index))
}

#[tauri::command]
pub(crate) async fn delete_task(state: State<'_, AppState>, id: TaskId) -> CmdResult<()> {
    state.with_store(|store| store.delete_task(id))
}

#[tauri::command]
pub(crate) async fn search(state: State<'_, AppState>, query: String) -> CmdResult<Vec<SearchHit>> {
    state.with_store(|store| store.search(&query))
}

#[tauri::command]
pub(crate) async fn set_item_done(
    state: State<'_, AppState>,
    id: ItemId,
    done: bool,
) -> CmdResult<Task> {
    state.with_store(|store| store.set_item_done(id, done, now()))
}

#[tauri::command]
pub(crate) async fn agenda(state: State<'_, AppState>, days: u32) -> CmdResult<Vec<AgendaItem>> {
    let until = today()
        .checked_add_days(Days::new(u64::from(days)))
        .unwrap_or(NaiveDate::MAX);
    state.with_store(|store| store.agenda(until))
}

#[tauri::command]
pub(crate) async fn parse_due(text: String) -> CmdResult<Option<Due>> {
    Ok(due::parse_human(&text, today()))
}

#[tauri::command]
pub(crate) async fn templates(
    state: State<'_, AppState>,
    board_id: BoardId,
) -> CmdResult<Vec<Template>> {
    state.with_store(|store| store.templates(board_id))
}

#[tauri::command]
pub(crate) async fn create_template(
    state: State<'_, AppState>,
    template: NewTemplate,
) -> CmdResult<Template> {
    state.with_store(|store| store.create_template(&template))
}

#[tauri::command]
pub(crate) async fn update_template(
    state: State<'_, AppState>,
    id: TemplateId,
    patch: TemplatePatch,
) -> CmdResult<Template> {
    state.with_store(|store| store.update_template(id, &patch))
}

#[tauri::command]
pub(crate) async fn delete_template(state: State<'_, AppState>, id: TemplateId) -> CmdResult<()> {
    state.with_store(|store| store.delete_template(id))
}

#[tauri::command]
pub(crate) async fn create_task_from_event(
    state: State<'_, AppState>,
    column_id: ColumnId,
    event: CalendarEvent,
    template: TemplateChoice,
) -> CmdResult<Task> {
    state.with_store(|store| {
        actions::create_task_from_event(store, column_id, &event, template, now())
    })
}
