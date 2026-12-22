//! Команды `template`.

use serde_json::json;
use verstak_core::{NewTemplate, TemplatePatch};

use super::Ctx;
use crate::args::TemplateCmd;
use crate::error::{CliError, Res};
use crate::input::EditSession;
use crate::output::{TEMPLATES, count, table};
use crate::text::{clean_title, read_body};

/// Выполняет `template ...`.
pub fn run(ctx: &mut Ctx<'_>, cmd: TemplateCmd) -> Res<()> {
    match cmd {
        TemplateCmd::List { target } => list(ctx, target.board.as_deref()),
        TemplateCmd::Show { template, target } => show(ctx, &template, target.board.as_deref()),
        TemplateCmd::Create {
            name,
            body,
            body_file,
            default,
            target,
        } => create(
            ctx,
            &name,
            body,
            body_file,
            default,
            target.board.as_deref(),
        ),
        TemplateCmd::Edit {
            template,
            name,
            body,
            body_file,
            target,
        } => edit(
            ctx,
            &template,
            name,
            body,
            body_file,
            target.board.as_deref(),
        ),
        TemplateCmd::Default {
            template,
            off,
            target,
        } => set_default(ctx, &template, !off, target.board.as_deref()),
        TemplateCmd::Delete { template, target } => delete(ctx, &template, target.board.as_deref()),
    }
}

fn list(ctx: &mut Ctx<'_>, board: Option<&str>) -> Res<()> {
    let board = ctx.board(board)?;
    let templates = ctx.store.templates(board.id)?;
    if ctx.out.json {
        return ctx.out.json(&templates);
    }
    if templates.is_empty() {
        ctx.out.line(format!(
            "В доске «{}» нет шаблонов. Создайте: verstak template create \"Название\" --body \"...\"",
            board.name
        ));
        return Ok(());
    }
    let style = ctx.out.style;
    let rows: Vec<Vec<String>> = templates
        .iter()
        .map(|t| {
            vec![
                style.dim(&format!("№ {}", t.id)),
                t.name.clone(),
                if t.is_default {
                    style.green("по умолчанию")
                } else {
                    String::new()
                },
            ]
        })
        .collect();
    ctx.out.line(format!(
        "Доска «{}» — {}",
        board.name,
        count(templates.len() as i64, TEMPLATES)
    ));
    ctx.out.lines(table(&rows, 2));
    Ok(())
}

fn show(ctx: &mut Ctx<'_>, key: &str, board: Option<&str>) -> Res<()> {
    let template = ctx.template(key, board)?;
    if ctx.out.json {
        return ctx.out.json(&template);
    }
    let style = ctx.out.style;
    let default = if template.is_default {
        " · по умолчанию"
    } else {
        ""
    };
    ctx.out.line(format!(
        "{}  {}",
        style.bold(&template.name),
        style.dim(&format!("№ {}{default}", template.id))
    ));
    if !template.body.trim().is_empty() {
        ctx.out.blank();
        ctx.out.line(template.body.trim_end());
    }
    Ok(())
}

fn create(
    ctx: &mut Ctx<'_>,
    name: &str,
    body: Option<String>,
    body_file: Option<String>,
    default: bool,
    board: Option<&str>,
) -> Res<()> {
    let board = ctx.board(board)?;
    let body = read_body(body.as_deref(), body_file.as_deref())?.unwrap_or_default();
    let template = ctx.store.create_template(&NewTemplate {
        board_id: board.id,
        name: clean_title(name)?,
        body,
        is_default: default,
    })?;
    if ctx.out.json {
        return ctx.out.json(&template);
    }
    ctx.out.line(format!(
        "Создан шаблон «{}» (№ {}) в доске «{}».",
        template.name, template.id, board.name
    ));
    Ok(())
}

fn edit(
    ctx: &mut Ctx<'_>,
    key: &str,
    name: Option<String>,
    body: Option<String>,
    body_file: Option<String>,
    board: Option<&str>,
) -> Res<()> {
    let template = ctx.template(key, board)?;
    let name = name.as_deref().map(clean_title).transpose()?;
    let mut session = None;
    let new_body = match read_body(body.as_deref(), body_file.as_deref())? {
        Some(text) => Some(text),
        None if name.is_none() => {
            let (opened, text) = EditSession::run(ctx.env, &template.body, ".md")?;
            // Пустой текст после редактора — отмена, а не стирание шаблона.
            if text.trim().is_empty() {
                opened.discard();
                return Err(CliError::new(
                    "cancelled",
                    "Шаблон пуст — правка отменена, шаблон не изменён.",
                    crate::error::EXIT_FAILURE,
                ));
            }
            session = Some(opened);
            Some(text)
        }
        None => None,
    };
    let patch = TemplatePatch {
        name,
        body: new_body,
        is_default: None,
    };
    let updated = match ctx.store.update_template(template.id, &patch) {
        Ok(updated) => updated,
        Err(error) => {
            let error = CliError::from(error);
            return Err(session.map_or(error.clone(), |s| s.keep(error)));
        }
    };
    if let Some(session) = &session {
        session.discard();
    }
    if ctx.out.json {
        return ctx.out.json(&updated);
    }
    ctx.out.line(format!("Шаблон «{}» сохранён.", updated.name));
    Ok(())
}

fn set_default(ctx: &mut Ctx<'_>, key: &str, on: bool, board: Option<&str>) -> Res<()> {
    let template = ctx.template(key, board)?;
    let updated = ctx.store.update_template(
        template.id,
        &TemplatePatch {
            name: None,
            body: None,
            is_default: Some(on),
        },
    )?;
    if ctx.out.json {
        return ctx.out.json(&updated);
    }
    let text = if on {
        "теперь применяется к новым задачам доски сам"
    } else {
        "больше не шаблон по умолчанию"
    };
    ctx.out.line(format!("Шаблон «{}» {text}.", updated.name));
    Ok(())
}

fn delete(ctx: &mut Ctx<'_>, key: &str, board: Option<&str>) -> Res<()> {
    let template = ctx.template(key, board)?;
    ctx.store.delete_template(template.id)?;
    if ctx.out.json {
        return ctx.out.json(&json!({ "deleted": true, "id": template.id }));
    }
    ctx.out.line(format!("Шаблон «{}» удалён.", template.name));
    Ok(())
}
