//! Встраивает Info.plist в бинарник: без него macOS не покажет запрос доступа к
//! «Напоминаниям» и «Календарю» у процесса, запущенного из терминала.

use std::path::PathBuf;
use std::{env, fs, process};

const INFO_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key>
	<string>ru.verstak.cli</string>
	<key>CFBundleName</key>
	<string>verstak</string>
	<key>CFBundleDisplayName</key>
	<string>Верстак</string>
	<key>CFBundleExecutable</key>
	<string>verstak</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleShortVersionString</key>
	<string>__VERSION__</string>
	<key>CFBundleVersion</key>
	<string>__VERSION__</string>
	<key>NSRemindersFullAccessUsageDescription</key>
	<string>Верстак переносит чекбоксы со сроком в список «Верстак» в «Напоминаниях» и забирает оттуда отметки о выполнении.</string>
	<key>NSRemindersUsageDescription</key>
	<string>Верстак переносит чекбоксы со сроком в список «Верстак» в «Напоминаниях» и забирает оттуда отметки о выполнении.</string>
	<key>NSCalendarsFullAccessUsageDescription</key>
	<string>Верстак показывает ближайшие встречи из «Календаря» и превращает их в задачи. Календарь только читается.</string>
	<key>NSCalendarsUsageDescription</key>
	<string>Верстак показывает ближайшие встречи из «Календаря» и превращает их в задачи. Календарь только читается.</string>
</dict>
</plist>
"#;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return Ok(());
    }
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("не задан OUT_DIR")?);
    let version = env::var("CARGO_PKG_VERSION")?;
    let plist = out_dir.join("Info.plist");
    fs::write(&plist, INFO_PLIST.replace("__VERSION__", &version))?;
    // Каждый аргумент отдельно через -Xlinker: пробелы и запятые в пути не ломают командную строку.
    for arg in ["-sectcreate", "__TEXT", "__info_plist"] {
        println!("cargo:rustc-link-arg-bins=-Xlinker");
        println!("cargo:rustc-link-arg-bins={arg}");
    }
    println!("cargo:rustc-link-arg-bins=-Xlinker");
    println!("cargo:rustc-link-arg-bins={}", plist.display());
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("build.rs: {error}");
        process::exit(1);
    }
}
