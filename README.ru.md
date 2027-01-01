[English](README.md) · **Русский**

# POSTAL 2 Vita Port

**0.2.0 Public Beta**

<p align="center">
  <img src="docs/media/vita-icon.png" alt="Иконка порта POSTAL 2" width="72"><br>
  <img src="docs/media/vita-startup.png" alt="Загрузочный экран порта POSTAL 2" width="680">
</p>

Неофициальный порт POSTAL 2 для PlayStation Vita. Управление и интерфейс адаптированы под консоль. Публичная бета сосредоточена на основной кампании.

## Что изменилось с v0.1.3

С версии 0.1.3 обновили свет и рельеф, восстановили дорожную разметку и недостающие декорации. Исправили поведение объектов после взрывов, отдельные игровые события и слышимость реплик в катсценах. Обновили список сохранений и расширили диапазон чувствительности стиков. В тяжёлых боях всё ещё возможны просадки кадров.

## Установка

Понадобятся PS Vita с поддержкой homebrew, VitaShell, **обязательный плагин CapUnlocker**, собственная ПК-копия POSTAL 2. На `ux0:` понадобится около 7 ГБ свободного места для распакованных игровых данных и немного дополнительного места для сохранений и настроек. Рекомендуемая конфигурация — **v5100 из Steam или GOG с xPatch 3.1**.

1. Установите CapUnlocker и перезагрузите PS Vita. [Инструкция по CapUnlocker](https://github.com/GrapheneCt/CapUnlocker)
2. Скачайте `postal2-vita-0.2.0-public.vpk` из [релиза v0.2.0 на GitHub](https://github.com/pronitar/Postal2-VitaPort/releases/tag/v0.2.0) и установите через VitaShell.
3. Скопируйте игровые данные в `ux0:data/POSTAL2Complete/`. Проверьте, что файл `ux0:data/POSTAL2Complete/System/Version.ini` находится по этому пути.
4. Запустите порт с главного экрана Vita.

Игровые данные берутся из вашей ПК-копии. Можно играть на английском или установить русификатор Fulmen с английской либо русской озвучкой.

## Перенос сохранений с ПК

Скопируйте файлы `Save*.usa` из папки `Save` оригинальной ПК-версии **POSTAL 2 v5100** в `ux0:data/POSTAL2Complete/Save/`. Перед переносом сделайте резервную копию сохранений на Vita. Сохранения POSTAL 2 с xPatch и без xPatch несовместимы друг с другом. При переносе используйте одинаковые игровые файлы на ПК и PS Vita. Если установлен xPatch, его версия тоже должна совпадать.

Инструкция по сборке доступна в [каталоге исходников порта](vita/README.md).

## Состояние беты

Можно начать новую игру и загружать сохранения. Прохождение кампаний целиком ещё проверяется. В сценах с большим числом персонажей возможны просадки FPS.

## Благодарности и лицензия

- Running With Scissors — оригинальная POSTAL 2. [Официальный сайт](https://runningwithscissors.com/)
- p2HookedDev — P2Reimplemented. [GitHub](https://github.com/p2HookedDev/Postal-2-Reimplemented)
- Mr Chrzan и Man Fixan Inc. — xPatch. [Профиль автора](https://www.moddb.com/members/pan-szatan) · [Проект на ModDB](https://www.moddb.com/mods/postal2-unofficial-patch)
- Fulmen — русификатор. [Руководство в Steam](https://steamcommunity.com/sharedfiles/filedetails/?id=3219013162)
- GrapheneCt — CapUnlocker. [GitHub](https://github.com/GrapheneCt/CapUnlocker)
- Инструменты и библиотеки. [VitaSDK](https://vitasdk.org/) · [vita2d](https://github.com/xerpi/libvita2d) · [Lewton](https://github.com/RustAudio/lewton)

Исходный код движка распространяется по лицензии [GPL-3.0-or-later](LICENSE). Права на POSTAL 2 и материалы игры принадлежат их правообладателям.
