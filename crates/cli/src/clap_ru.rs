//! Русификация clap: справка, заголовки, сообщения об ошибках разбора.

use std::ffi::OsString;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, ArgAction, Command, CommandFactory, FromArgMatches};

use crate::args::Cli;
use crate::error::{CliError, EXIT_OK, EXIT_USAGE};

/// Шаблон справки: заголовки на русском.
const HELP_TEMPLATE: &str =
    "{about-with-newline}\nИспользование: {usage}\n\n{all-args}{after-help}";

/// Чем кончился разбор аргументов, если запускать команду не нужно.
#[derive(Debug)]
pub enum Stop {
    /// Справка или версия уже напечатаны.
    Printed(u8),
    /// Ошибка в командной строке.
    Error(CliError),
}

/// Команда со всеми русскими подписями.
pub fn command() -> Command {
    localize(Cli::command(), "verstak", true)
}

/// Разбирает аргументы; справка и версия печатаются здесь.
pub fn parse<I>(args: I) -> Result<Cli, Stop>
where
    I: IntoIterator<Item = OsString>,
{
    let args: Vec<OsString> = args.into_iter().collect();
    let cmd = command();
    let matches = match cmd.clone().try_get_matches_from(&args) {
        Ok(matches) => matches,
        Err(error) => return Err(stop(&error, &cmd, &args)),
    };
    Cli::from_arg_matches(&matches).map_err(|error| stop(&error, &cmd, &args))
}

fn stop(error: &clap::Error, cmd: &Command, args: &[OsString]) -> Stop {
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            print_text(&russian_markers(&error.render().to_string()), false);
            Stop::Printed(EXIT_OK)
        }
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            print_text(&russian_markers(&error.render().to_string()), true);
            Stop::Printed(EXIT_USAGE)
        }
        _ => {
            let path = command_path(cmd, args);
            let mut message = translate(error);
            message.push_str(&format!("\nСправка: {path} --help"));
            Stop::Error(CliError::usage(message))
        }
    }
}

fn print_text(text: &str, to_stderr: bool) {
    use std::io::Write;
    // Закрытый pipe при печати справки не должен ронять процесс; ошибку записи игнорируем.
    let _ = if to_stderr {
        write!(std::io::stderr(), "{text}")
    } else {
        write!(std::io::stdout(), "{text}")
    };
}

/// Подменяет английские пометки, которые clap вставляет в справку сам.
fn russian_markers(text: &str) -> String {
    text.replace("[aliases: ", "[синоним: ")
        .replace("[alias: ", "[синоним: ")
        .replace("[possible values: ", "[допустимые значения: ")
        .replace("[default: ", "[по умолчанию: ")
        .replace("[env: ", "[переменная: ")
}

/// «verstak task add» — путь команды, на которой остановился разбор.
fn command_path(root: &Command, args: &[OsString]) -> String {
    let mut path = vec![root.get_name().to_string()];
    let mut current = root;
    for arg in args.iter().skip(1) {
        let Some(arg) = arg.to_str() else { break };
        if arg.starts_with('-') {
            continue;
        }
        match current.find_subcommand(arg) {
            Some(next) => {
                path.push(next.get_name().to_string());
                current = next;
            }
            None if current.has_subcommands() => break,
            // Позиционные значения и значения параметров пропускаем.
            None => continue,
        }
    }
    path.join(" ")
}

fn context_text(error: &clap::Error, kind: ContextKind) -> Option<String> {
    match error.get(kind)? {
        ContextValue::String(text) => Some(text.clone()),
        ContextValue::Strings(items) => Some(items.join(", ")),
        ContextValue::StyledStr(text) => Some(text.to_string()),
        ContextValue::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Сообщение об ошибке разбора на русском.
fn translate(error: &clap::Error) -> String {
    let arg = || context_text(error, ContextKind::InvalidArg).unwrap_or_default();
    let value = || context_text(error, ContextKind::InvalidValue).unwrap_or_default();
    let hint = |kind: ContextKind, text: &str| {
        context_text(error, kind)
            .map(|found| format!("\n{text} «{}»?", found.trim_matches('\'')))
            .unwrap_or_default()
    };
    match error.kind() {
        ErrorKind::InvalidSubcommand => format!(
            "неизвестная команда «{}».{}",
            context_text(error, ContextKind::InvalidSubcommand).unwrap_or_else(arg),
            hint(
                ContextKind::SuggestedSubcommand,
                "Возможно, вы имели в виду"
            )
        ),
        ErrorKind::UnknownArgument => format!(
            "неизвестный параметр или лишний аргумент «{}».{}",
            arg(),
            hint(ContextKind::SuggestedArg, "Возможно, вы имели в виду")
        ),
        ErrorKind::MissingRequiredArgument => {
            format!("не хватает обязательных аргументов: {}.", arg())
        }
        ErrorKind::MissingSubcommand => "не указана команда.".to_string(),
        ErrorKind::InvalidValue => {
            let valid = context_text(error, ContextKind::ValidValue);
            match valid {
                Some(valid) => {
                    format!(
                        "неверное значение «{}» для {}. Допустимо: {valid}.",
                        value(),
                        arg()
                    )
                }
                None => format!("неверное значение «{}» для {}.", value(), arg()),
            }
        }
        ErrorKind::ValueValidation => {
            let reason = std::error::Error::source(error)
                .map(|source| format!(": {source}"))
                .unwrap_or_default();
            format!("неверное значение «{}» для {}{reason}.", value(), arg())
        }
        ErrorKind::ArgumentConflict => {
            let prior = context_text(error, ContextKind::PriorArg).unwrap_or_default();
            format!("{} нельзя указывать вместе с {prior}.", arg())
        }
        ErrorKind::NoEquals => format!("для {} нужно значение через «=».", arg()),
        ErrorKind::WrongNumberOfValues | ErrorKind::TooFewValues | ErrorKind::TooManyValues => {
            format!("неверное число значений для {}.", arg())
        }
        ErrorKind::InvalidUtf8 => "аргумент не в кодировке UTF-8.".to_string(),
        _ => {
            let raw = error.to_string();
            let first = raw
                .lines()
                .next()
                .unwrap_or("")
                .trim_start_matches("error: ");
            format!("неверные аргументы: {first}")
        }
    }
}

/// Подписи на русском для команды и всех подкоманд.
fn localize(cmd: Command, path: &str, root: bool) -> Command {
    let mut cmd = cmd
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .help_template(HELP_TEMPLATE)
        .subcommand_help_heading("Команды")
        .subcommand_value_name("КОМАНДА")
        .arg(
            Arg::new("help")
                .short('h')
                .long("help")
                .action(ArgAction::Help)
                .help("Показать справку"),
        );
    if root {
        cmd = cmd.arg(
            Arg::new("version")
                .short('V')
                .long("version")
                .action(ArgAction::Version)
                .help("Показать версию"),
        );
    }
    if cmd.is_subcommand_required_set() {
        cmd = cmd.arg_required_else_help(true);
    }
    let usage = usage_line(&cmd, path);
    let mut cmd = cmd.override_usage(usage).mut_args(|arg| {
        if arg.get_help_heading().is_some() {
            return arg;
        }
        let heading = if arg.is_positional() {
            "Аргументы"
        } else {
            "Параметры"
        };
        arg.help_heading(heading)
    });
    let names: Vec<String> = cmd
        .get_subcommands()
        .map(|sub| sub.get_name().to_string())
        .collect();
    for name in names {
        let child_path = format!("{path} {name}");
        cmd = cmd.mut_subcommand(&name, |sub| localize(sub, &child_path, false));
    }
    cmd
}

/// Строка «Использование» с русскими словами вместо `[OPTIONS]` и `<COMMAND>`.
fn usage_line(cmd: &Command, path: &str) -> String {
    let mut parts = vec![path.to_string()];
    if cmd.has_subcommands() {
        let sub = if cmd.is_subcommand_required_set() {
            "<КОМАНДА>"
        } else {
            "[КОМАНДА]"
        };
        parts.push(sub.to_string());
        parts.push("[ПАРАМЕТРЫ]".to_string());
        return parts.join(" ");
    }
    if cmd
        .get_arguments()
        .any(|a| !a.is_positional() && !is_builtin(a))
    {
        parts.push("[ПАРАМЕТРЫ]".to_string());
    }
    for arg in cmd.get_positionals() {
        let name = arg
            .get_value_names()
            .and_then(|names| names.first())
            .map_or_else(|| arg.get_id().to_string(), ToString::to_string);
        let many = matches!(arg.get_action(), ArgAction::Append);
        let dots = if many { "..." } else { "" };
        parts.push(if arg.is_required_set() {
            format!("<{name}>{dots}")
        } else {
            format!("[{name}]{dots}")
        });
    }
    parts.join(" ")
}

fn is_builtin(arg: &Arg) -> bool {
    matches!(arg.get_id().as_str(), "help" | "version")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Cli, Stop> {
        parse(args.iter().map(OsString::from))
    }

    fn message(args: &[&str]) -> String {
        match run(args) {
            Err(Stop::Error(error)) => error.message,
            Err(Stop::Printed(code)) => format!("напечатано, код {code}"),
            Ok(_) => "разобрано".to_string(),
        }
    }

    #[test]
    fn command_tree_is_valid() {
        command().debug_assert();
    }

    #[test]
    fn russian_aliases_work() {
        assert!(run(&["verstak", "доска", "список"]).is_ok());
        assert!(run(&["verstak", "задача", "добавить", "Купить хлеб"]).is_ok());
        assert!(run(&["verstak", "сегодня"]).is_ok());
    }

    #[test]
    fn unknown_command_gets_suggestion() {
        let text = message(&["verstak", "tsk"]);
        assert!(text.contains("неизвестная команда «tsk»"), "{text}");
        assert!(text.contains("Возможно, вы имели в виду"), "{text}");
        assert!(text.contains("verstak --help"), "{text}");
    }

    #[test]
    fn missing_argument_is_reported_in_russian() {
        let text = message(&["verstak", "task", "add"]);
        assert!(
            text.contains("не хватает обязательных аргументов"),
            "{text}"
        );
        assert!(text.contains("ЗАГОЛОВОК"), "{text}");
        assert!(text.contains("verstak task add --help"), "{text}");
    }

    #[test]
    fn bad_value_and_conflict_are_translated() {
        let bad = message(&["verstak", "task", "show", "abc"]);
        assert!(bad.contains("неверное значение «abc»"), "{bad}");
        assert!(bad.contains("не номер"), "{bad}");

        let conflict = message(&[
            "verstak",
            "task",
            "add",
            "X",
            "--body",
            "a",
            "--body-file",
            "b",
        ]);
        assert!(conflict.contains("нельзя указывать вместе"), "{conflict}");
    }

    #[test]
    fn unknown_option_is_translated() {
        let text = message(&["verstak", "task", "add", "X", "--bogus"]);
        assert!(text.contains("неизвестный параметр"), "{text}");
        assert!(text.contains("--bogus"), "{text}");
    }

    #[test]
    fn help_has_russian_headings() {
        let mut cmd = command();
        let help = russian_markers(&cmd.render_long_help().to_string());
        for word in [
            "Использование:",
            "Команды:",
            "Параметры:",
            "[синоним: доска]",
        ] {
            assert!(help.contains(word), "нет «{word}» в справке:\n{help}");
        }
        for english in ["Usage:", "Commands:", "Options:", "Arguments:", "[aliases:"] {
            assert!(!help.contains(english), "осталось «{english}»:\n{help}");
        }
        let mut add = command()
            .find_subcommand("task")
            .and_then(|t| t.find_subcommand("add"))
            .cloned()
            .unwrap();
        let help = russian_markers(&add.render_long_help().to_string());
        assert!(help.contains("Аргументы:"), "{help}");
        assert!(
            help.contains("verstak task add [ПАРАМЕТРЫ] <ЗАГОЛОВОК>"),
            "{help}"
        );
    }
}
