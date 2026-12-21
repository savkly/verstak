//! Терминальный интерфейс «Верстака»: бинарник `verstak`.

mod args;
mod clap_ru;
mod commands;
mod error;
mod input;
mod output;
mod resolve;
mod text;

use std::io::{IsTerminal, Write};
use std::process::ExitCode;

use chrono::Local;

use clap_ru::Stop;
use error::{CliError, EXIT_FAILURE, EXIT_OK};
use input::Env;
use output::{Out, Style, color_enabled};

fn main() -> ExitCode {
    // «Сейчас» берём один раз и передаём вниз: так вывод и сроки согласованы.
    let now = Local::now().naive_local();
    let raw: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let json_requested = wants_json(&raw);

    let cli = match clap_ru::parse(raw) {
        Ok(cli) => cli,
        Err(Stop::Printed(code)) => return ExitCode::from(code),
        Err(Stop::Error(error)) => return fail(&error, json_requested),
    };

    let color = color_enabled(
        std::io::stdout().is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
    );
    let mut out = Out::new(cli.json, Style::new(color));
    let env = Env::detect();
    let result = commands::run(cli.command, now, &env, &mut out);
    let flushed = out.flush();
    match result {
        Ok(()) => match flushed {
            Ok(()) => ExitCode::from(EXIT_OK),
            Err(error) => fail(&CliError::from(error), json_requested),
        },
        Err(error) => fail(&error, json_requested),
    }
}

/// `--json` до разделителя `--`: нужен, чтобы ошибку разбора тоже вывести в JSON.
fn wants_json(args: &[std::ffi::OsString]) -> bool {
    args.iter()
        .skip(1)
        .take_while(|arg| *arg != "--")
        .any(|arg| arg == "--json")
}

/// Печатает ошибку в stderr и возвращает код выхода.
fn fail(error: &CliError, json: bool) -> ExitCode {
    let text = if json {
        error.to_json()
    } else {
        format!("Ошибка: {}", error.message)
    };
    // Если и stderr закрыт, сообщить уже некуда; код выхода всё равно вернём.
    let _ = writeln!(std::io::stderr(), "{text}");
    ExitCode::from(if error.code == 0 {
        EXIT_FAILURE
    } else {
        error.code
    })
}
