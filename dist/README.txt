Ferrum Launcher 0.3
===================

Чистый Rust-лаунчер Minecraft с интерфейсом в духе AstralRinth / Modrinth App.
Без Electron, Tauri и WebView — только Rust + egui/eframe.

УСТАНОВКА
---------
1. Запустите FerrumSetup.exe (двойной клик).
2. Выберите папку установки (по умолчанию %LOCALAPPDATA%\Programs\Ferrum).
3. На шаге «Перенос» установщик сам найдёт другие лаунчеры:
   Prism, MultiMC, PolyMC, CurseForge, Modrinth, AstralRinth, ATLauncher,
   GDLauncher, TLauncher, SKLauncher, HMCL и официальный лаунчер.
   Новые Modrinth/AstralRinth читаются из app.db (SQLite). Можно выбрать
   источник и отметить галочками настройки/аккаунты и нужные инстансы.
   Шаг можно пропустить.
4. Установщик создаст ярлыки на рабочем столе и в меню «Пуск», запись
   в «Установка и удаление программ», и запустит лаунчер.

Можно пользоваться и портативно: просто запустить FerrumLauncher.exe.
Данные всё равно хранятся в %APPDATA%\FerrumLauncher.
Каталог данных можно изменить в Settings → Resource management.
Удаление лаунчера не удаляет Minecraft-данные.

ЧТО УМЕЕТ
---------
- Установка и запуск: Vanilla, Forge, NeoForge, Fabric, Quilt.
- Версии Minecraft из официального манифеста Mojang (release-список).
- Java: поиск установленных JRE/JDK и автоскачивание Adoptium JRE,
  если подходящей версии нет. Выбор Java глобально и per-instance.
- Каталог Modrinth: поиск модов, ресурспаков, шейдеров и датапаков,
  установка последней совместимой версии + обязательных зависимостей.
- Установка контента как отдельная страница: реальные иконки проектов,
  категории, сортировка, страницы, страница проекта в лаунчере, список
  версий, установка выбранной версии и ссылка на проект в браузере.
- Переключатель источника Modrinth / CurseForge. Для CurseForge нужен
  рабочий API-ключ (Settings → Resource management).
- Обновление контента: «Update all» по установленным проектам.
- Модпаки Modrinth (.mrpack): создание инстанса, распаковка overrides,
  скачивание файлов, затем установка лоадера.
- Импорт инстансов Prism/MultiMC (mmc-pack.json + копирование файлов).
- Мастер установки с автопоиском других лаунчеров и переносом настроек,
  аккаунтов и выбранных инстансов (можно пропустить).
- Русский и English интерфейс: Settings → Language (переключается сразу).
- Per-instance настройки: память, Java, JVM/game args, env,
  разрешение, fullscreen, pre-launch / wrapper / post-exit hooks.
- Управление инстансами: группы, 8 простых иконок или своя картинка,
  дублирование, удаление. Инстансы видны иконками в левой панели.
- Аккаунты: меню оффлайн-аккаунтов, добавление, переключение, удаление.
- Миры: список, быстрый запуск (quick play), открыть папку, удалить.
- Локальный сервер: старт / стоп / kill, консоль с цветными логами,
  открытие папки, настройки (папка, server.jar, Java, память, аргументы,
  EULA) и список модов/ресурспаков/шейдеров/датапаков сервера.
- Окно открывается ровно в центре экрана; «+» в левой панели стоит после
  списка инстансов.
- Логи: живой цветной просмотр latest.log и копирование в буфер обмена.
- Включение/выключение модов и контента.
- Несколько установок одновременно (до 3) и сохранение/возобновление задач
  после перезапуска (jobs.json).
- Оффлайн-ник и оффлайн UUID.
- Темы оформления: OLED / Dark / Light / System (заголовок окна тоже
  переключается), окно 1100×700.
- Установщик, ярлыки, uninstaller, portable exe.

ТРЕБОВАНИЯ
----------
- Windows 10/11 x64
- Java не обязательна: лаунчер скачает Adoptium JRE 8/17/21 при необходимости.
  Можно указать свою Java в Settings → Java installations.

ГДЕ ЛЕЖАТ ДАННЫЕ
----------------
%APPDATA%\FerrumLauncher\
  state.json          — инстансы и настройки
  meta\               — версии, библиотеки, ассеты, Java-рантаймы, модпаки
  instances\<id>\     — папки инстансов (mods, saves, logs, .ferrum-content.json)

СБОРКА ИЗ ИСХОДНИКОВ
--------------------
cargo build --release
powershell -ExecutionPolicy Bypass -File build-installer.ps1

Готовый exe: target\release\FerrumLauncher.exe.
Скрипт накладывает иконку/версию через tools\rcedit.exe и кладёт
dist\FerrumLauncher.exe и dist\FerrumSetup.exe. Установщик — тот же бинарник,
что и лаунчер: он включает мастер установки по имени файла (setup) или
аргументу --setup, а при установке копирует себя как FerrumLauncher.exe.

ОГРАНИЧЕНИЯ 0.3
---------------
- CurseForge: поиск/страница проекта/установка реализованы, но нужен рабочий
  API-ключ CurseForge. Присланный ключ сервер отклоняет (HTTP 403).
- Экспорт/шаринг инстансов не делается (по плану — не нужно).
- Автообновление лаунчера и Discord RPC пока не реализованы.
- Linux: есть кросс-компилированный бинарник и install.sh в dist/linux,
  но на реальном дистрибутиве он ещё не прогонялся.
- macOS не поддерживается (по задаче не нужен).
- Онлайн-аккаунты Modrinth/друзья не поддерживаются: оффлайн-режим.

LINUX
-----
В dist/linux:
  FerrumLauncher, install.sh, ferrum-launcher.desktop, ferrum.png, README.txt
Также готовый архив: dist/ferrum-launcher-linux-x86_64.tar.gz

  tar xzf ferrum-launcher-linux-x86_64.tar.gz -C ferrum-linux
  cd ferrum-linux
  chmod +x install.sh FerrumLauncher
  ./install.sh
  FerrumLauncher

Данные: ~/.local/share/FerrumLauncher
Java: автоскачивание Adoptium JRE (tar.gz), поиск JAVA_HOME, /usr/lib/jvm, PATH.
Сборка из исходников на Linux: cargo build --release.
