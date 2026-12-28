<p align="center"><img src="ui/public/reuzplay.png" width="112" alt="ReuzPlay"></p>

<h1 align="center">ReuzPlay</h1>

<p align="center">
  <b>Экран в стиле автомобильной мультимедиа для грузовиков Euro Truck Simulator 2 и American Truck Simulator.</b><br>
  Карта, музыка, YouTube и маршрут прямо на штатном экране кабины.
</p>

ReuzPlay основан на [WestPlay 2.4.1](https://github.com/enes-less/WestPlay/tree/v2.4.1) (GPL-3.0-or-later) и его
облегчённой версии. Он не связан с автором WestPlay. Что изменено по сравнению с оригиналом: [FORK-NOTES.md](FORK-NOTES.md)
и [CHANGELOG.md](CHANGELOG.md). Описание возможностей оригинала: [docs/WESTPLAY-README.md](docs/WESTPLAY-README.md).

## Установка

Скачайте `ReuzPlay_<версия>_x64-setup.exe` со страницы [Releases](../../releases/latest) и запустите. Нужны
Windows 10 или 11 (64 бит). Дальше ReuzPlay сам проверяет обновления (через 30 секунд после запуска и каждые 6 часов)
и предлагает установить новую версию в окне программы. Ставится она при закрытой игре.

## Настройки экрана

- **Частота кадров** (Настройки › Оформление): 30 или 60 кадров в секунду для экрана в кабине. 60 плавнее, 30 меньше
  нагружает видеокарту. По умолчанию 30.

## Сборка

Нужны Rust (stable, edition 2024), Node.js 22, WebView2 Runtime и [зависимости Tauri 2](https://v2.tauri.app/start/prerequisites/).

```powershell
npm install                 # корень и ui/
npm run build:parts         # плагин для игры, probe и сборщик карт (cargo, release)
npm run build               # установщик: target/release/bundle/nsis/ReuzPlay_<версия>_x64-setup.exe
```

Для подписи обновлений при локальной сборке задайте `TAURI_SIGNING_PRIVATE_KEY` (текст или путь к закрытому ключу
обновлений) и, если у ключа есть пароль, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Без ключа установщик собирается, но
без файла подписи для автообновления.

Разработка интерфейса: `npm --prefix ui run dev`, затем `http://localhost:5173/cabin.html` (экран в кабине) и
`http://localhost:5173/` (окно программы).

## Релиз

1. `powershell -ExecutionPolicy Bypass -File tools/release/version.ps1 1.0.1`: версия в Cargo.toml,
   app/tauri.conf.json и ui/package.json, плюс раздел в CHANGELOG.md, который надо заполнить.
2. Закоммитить, поставить тег и отправить его: `git tag v1.0.1`, `git push origin main v1.0.1`.
3. GitHub Actions ([.github/workflows/release.yml](.github/workflows/release.yml)) соберёт установщик, подпишет его и
   опубликует релиз с `latest.json`. Установленные копии увидят его и предложат обновиться. Текст из CHANGELOG
   показывается как «что нового».

В репозитории должен быть секрет `TAURI_SIGNING_PRIVATE_KEY` с закрытым ключом обновлений. Открытый ключ записан в
`app/tauri.conf.json`. Закрытый ключ никогда не коммитится: потеряв его, выпустить обновление для уже установленных
копий будет нельзя.

## Лицензия

GPL-3.0-or-later, как у WestPlay: [LICENSE](LICENSE). Сторонние компоненты: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Hot Reload для разработки в ETS2

1. Закрой ETS2 и установленный ReuzPlay. Запусти `start-hot.bat` из корня проекта.
2. Обнови плагин через запущенный компаньон и запусти игру. Оставь компаньон открытым.
3. Правки React и CSS подхватывает Vite. Для Rust меняй `crates/plugin/hot/logic.rs` и запускай `reload.bat`.
   Для автоматической пересборки оставь `reload.bat --watch` во втором терминале.
4. Проверь `Documents/WestPlay/logs/plugin.log`. Сообщение `hot: activated` с идентификатором сборки подтверждает
   загрузку. Строка `Published` в терминале означает только готовность файла.

Загрузчик проверяет обновления каждые 400 мс. Он подменяет обработку кадра телеметрии перед передачей в компаньон.
Функция должна завершать всю работу до возврата, без фоновых потоков, сохранённых ссылок и отложенных вызовов.
При ошибке загрузки остаётся предыдущий модуль. Если обработчик возвращает ошибку, включается встроенная логика.
Нативный сбой DLL может завершить игру. Используй только собственные сборки из доверенной рабочей папки.

Для изменений в загрузчике, хуках DirectX, SDK или формате данных повтори шаги 1–2. При переносе проекта
также пересобери загрузчик, он использует путь к текущему проекту. Для Rust-кода компаньона перезапусти
компаньон. Чтобы вернуться к обычной версии, закрой игру и обнови плагин через обычный ReuzPlay.
