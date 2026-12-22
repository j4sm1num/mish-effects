<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
    <img alt="MISH Effects" src="assets/brand/wordmark-light.svg" width="420">
  </picture>
</p>

<p align="center"><em>Моушн-дизайн и композитинг. Сначала GPU, написано на Rust.</em></p>

<p align="center">
  <a href="https://github.com/j4sm1num/mish-effects/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/j4sm1num/mish-effects/actions/workflows/ci.yml/badge.svg?branch=test"></a>
  <a href="LICENSE"><img alt="Лицензия: GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-0E2A2B"></a>
</p>

> **Статус: пре-альфа.** Движок работает из командной строки: собирает композиции на GPU, декодирует и экспортирует видео и звук. Окно показывает проект и его слои, но окна просмотра ещё нет: оно придёт в версии 0.1 (фаза 4). Для реальной работы программа пока не годится. Здесь описана цель, а что уже есть, показывает [таблица паритета](docs/PARITY.md).

![Окно MISH Effects: тема «Графит», панель проекта и таймлайн](docs/screenshots/window.png)

<sub>Тема «Графит». Чёрная тема включается в View → Theme ([снимок](docs/screenshots/window-black.png)).</sub>

## Что это

MISH Effects: открытое настольное приложение для моушн-дизайна и композитинга. Слои, ключи, маски, текст, выражения, эффекты и 3D на macOS, Linux и Windows.

Для моушн-дизайнеров и композеров, которым нужен инструмент, одинаково работающий на трёх системах, со скриптами и плагинами.

Отличия, к которым идём: превью целиком на GPU, аппаратное декодирование и кодирование видео, точность рендера измеряется по эталонным кадрам, плагины OpenFX заложены в архитектуру с начала, а декодеры и плагины работают в отдельных изолированных процессах, поэтому битый файл не роняет проект.

## Возможности

Запланированы по фазам (см. [docs/ROADMAP.md](docs/ROADMAP.md)). Скриншот у блока появится, когда он заработает:

- **Слои и ключи**: композиции, вложенные композиции, родительские связи, ключи Безье и hold, редактор графиков, ремап времени.
- **Рендер и цвет**: 38 режимов смешивания, 8/16/32 бит, линейное и гамма-смешивание, OCIO с ACES 1.3 и 2.0.
- **Фигуры, маски, текст**: операции над фигурами, растушёвка масок, OpenType-текст с аниматорами и 12+ письменностями.
- **Выражения**: JavaScript с привычной объектной моделью, в песочнице с лимитами времени и памяти.
- **Эффекты и 3D**: размытие, цвет, кеинг, деформации, частицы; 3D-слои, камеры, свет, модели glTF.
- **Медиа и вывод**: аппаратное декодирование, ProRes, HEVC, AV1, секвенции EXR, очередь рендера и рендер из командной строки.

## Скачать

Сборок пока нет. Первые установщики появятся с версией 0.1 (фаза 4).

## Сборка из исходников

Нужен Rust 1.97 (версия закреплена в `rust-toolchain.toml`, rustup поставит её сам).

```sh
cargo run -p mish-app                       # приложение
cargo run -p mish-cli -- render --project examples/hello.mish --comp Main --frame 0 --out frame.png
cargo xtask ci                              # всё, что проверяет CI
```

- **Linux**: драйвер Vulkan и заголовки X11/Wayland, например `mesa-vulkan-drivers libxkbcommon-dev libwayland-dev libx11-dev`.
- **macOS**: Xcode command line tools.
- **Windows**: MSVC.

## Что пока не работает

Почти всё: см. [docs/PARITY.md](docs/PARITY.md), где перечислены функции After Effects и их статус, и [docs/ROADMAP.md](docs/ROADMAP.md) о порядке работ.

## Как помочь

[CONTRIBUTING.md](CONTRIBUTING.md), архитектура в [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), дорожная карта в [docs/ROADMAP.md](docs/ROADMAP.md), решения в [docs/adr](docs/adr). Сообщения об уязвимостях: [SECURITY.md](SECURITY.md).

## Авторы и полноправные совладельцы

- [j4sm1num](https://github.com/j4sm1num)
- [TopNots](https://github.com/TopNots)

## Лицензия

MISH Effects распространяется под [GNU General Public License v3.0 only](LICENSE) (`GPL-3.0-only`). Программу можно использовать, изучать, распространять и менять; при распространении её самой или изменённой версии нужно сохранить ту же лицензию и дать исходный код. Сторонние компоненты: [THIRD_PARTY.md](THIRD_PARTY.md).

---

<sub>MISH Effects is an independent project, not affiliated with or endorsed by Adobe. After Effects is a trademark of Adobe.</sub>
