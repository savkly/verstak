#!/usr/bin/env bash
# Собирает «Верстак.app» и CLI `verstak` в dist/. Работает из любой папки.
# Уважает CARGO_TARGET_DIR.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST="$ROOT/dist"
APP_NAME="Верстак.app"

cd "$ROOT"

if [[ ! -x "$ROOT/ui/node_modules/.bin/tauri" ]]; then
  echo "==> Устанавливаю зависимости интерфейса"
  npm --prefix "$ROOT/ui" ci
fi

echo "==> Собираю интерфейс"
npm --prefix "$ROOT/ui" run build

echo "==> Собираю приложение"
# Интерфейс уже собран выше, поэтому beforeBuildCommand из конфига отключаем.
# Запуск из crates/app: там лежат tauri.conf.json, Info.plist и capabilities.
(
  cd "$ROOT/crates/app"
  "$ROOT/ui/node_modules/.bin/tauri" build --bundles app \
    --config '{"build":{"beforeBuildCommand":""}}'
)

echo "==> Собираю CLI"
cargo build --release -p verstak-cli

# Каталог результатов cargo: CARGO_TARGET_DIR или target/ рядом с Cargo.toml.
TARGET_DIR="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
BUNDLE="$TARGET_DIR/release/bundle/macos/$APP_NAME"
CLI="$TARGET_DIR/release/verstak"

[[ -d "$BUNDLE" ]] || { echo "Не нашёл $BUNDLE" >&2; exit 1; }
[[ -x "$CLI" ]] || { echo "Не нашёл $CLI" >&2; exit 1; }

# Без этого ключа macOS молча отказывает в доступе к «Календарю»: нет ни запроса, ни строки
# в настройках конфиденциальности. Проверяем подпись, чтобы такая сборка не ушла в dist.
if ! codesign -d --entitlements - "$BUNDLE" 2>/dev/null \
  | grep -q "com.apple.security.personal-information.calendars"; then
  echo "В подписи $APP_NAME нет доступа к «Календарю» (crates/app/Entitlements.plist)." >&2
  exit 1
fi

mkdir -p "$DIST"
rm -rf "$DIST/$APP_NAME" "$DIST/verstak"
# ditto сохраняет подпись и расширенные атрибуты бандла.
ditto "$BUNDLE" "$DIST/$APP_NAME"
cp "$CLI" "$DIST/verstak"

echo
echo "Готово:"
echo "  $DIST/$APP_NAME"
echo "  $DIST/verstak"
echo
echo "Подпись локальная: после пересборки macOS может снова спросить доступ к Напоминаниям и Календарю."
