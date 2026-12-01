Ferrum Launcher 0.3 — Linux x86_64
==================================

Это кросс-компилированная сборка (Zig + cargo-zigbuild). На реальном
Linux-дистрибутиве её ещё нужно прогнать; если что-то не стартует —
пришли вывод терминала, поправим.

УСТАНОВКА
---------
  chmod +x install.sh
  ./install.sh

Скрипт положит бинарник в ~/.local/bin, .desktop в ~/.local/share/applications
и иконку в hicolor. Запуск: FerrumLauncher или из меню приложений.

Портативно:
  chmod +x FerrumLauncher
  ./FerrumLauncher

ДАННЫЕ
------
~/.local/share/FerrumLauncher
  state.json, meta/, instances/ ...

Java скачивается автоматически (Adoptium JRE, tar.gz) при необходимости.
Для Forge/NeoForge нужна Java 17 (1.20.1) или 21 (1.21.x); лаунчер найдёт
JAVA_HOME, /usr/lib/jvm и PATH.

ЗАВИСИМОСТИ СРЕДЫ (обычно уже есть)
-----------------------------------
- libX11 / libxkbcommon / libGL (X11)
- libwayland-client (Wayland)
- xdg-desktop-portal для диалогов выбора файлов
  (например, xdg-desktop-portal-gtk)

Windows-версия и установщик лежат отдельно в dist/.
