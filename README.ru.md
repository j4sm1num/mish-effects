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

> **Статус: пре-альфа.** Уже можно импортировать видео, резать и собирать его по слоям, накладывать слои и маттировать их, анимировать слои и титры ключами и кривыми, смотреть результат со звуком и экспортировать ролик. Эффектов, фигур и масок пока нет, выпусков не было. Что и когда появится, написано в [дорожной карте](docs/ROADMAP.md), а что есть сегодня, показывает [таблица паритета](docs/PARITY.md).

![Окно MISH Effects: титр с путём движения в просмотре и его ключи в таймлайне](docs/screenshots/window.png)

## Что это

MISH Effects: открытое настольное приложение для моушн-дизайна и композитинга. Слои, ключи, маски, текст, выражения, эффекты и 3D на macOS, Linux и Windows.

Для моушн-дизайнеров и композеров, которым нужен инструмент, одинаково работающий на трёх системах, со скриптами и плагинами.

Отличия, к которым идём: превью целиком на GPU, аппаратное декодирование и кодирование видео, точность рендера измеряется по эталонным кадрам, плагины OpenFX заложены в архитектуру с начала, а декодеры и плагины работают в отдельных изолированных процессах, поэтому битый файл не роняет проект.

## Что работает сегодня

| | |
|---|---|
| ![Редактор графиков с кривыми положения и непрозрачности титра](docs/screenshots/graph.png) | ![Светлая тема на русском, слой с ручками и путём движения](docs/screenshots/window-light-ru.png) |
| **Анимация.** Ключи с плавностью Безье, редактор графиков значений и скорости, пути движения и ручки слоёв в просмотре. | **Интерфейс.** Темы «Графит», «Чёрная» и «Светлая», русский и английский, рабочие пространства, редактор клавиш, всё доступно с клавиатуры. |

- **Слои:** футаж, сплошные, текст, пустые и корректирующие, композиции в композициях; 38 режимов наложения, матты, родители, размытие движения; копирование, порядок, разрезание, обрезка, привязка, выравнивание.
- **Время:** растяжение, реверс, заморозка кадра и ремап с ключами; маркеры композиций и слоёв.
- **Просмотр:** рендер на GPU без чтения кадра обратно; зум, область интереса, направляющие, безопасные зоны, каналы, экспозиция, сравнение со снимком.
- **Медиа:** H.264, HEVC, AV1, VP9, ProRes, DNxHR и другие, по возможности аппаратно и в отдельном процессе, поэтому битый файл не роняет проект. Точность до кадра, в том числе при переменной частоте.
- **Звук:** идёт вместе с картинкой, громкость с ключами, индикаторы уровня, волна в таймлайне.
- **Экспорт:** H.264, HEVC, ProRes, PNG, EXR и WAV из очереди рендера или командной строки.
- **Сохранность:** каждая правка пишется в журнал рядом с проектом и возвращается после падения.

Есть в движке, но в окне появится к версии 0.1: 16 и 32 бита, управление цветом с ACES 1.3 и 2.0, интерпретация футажа и прокси.

В планах: маски, фигуры, эффекты, аниматоры текста, выражения, 3D, трекинг, переезд из After Effects, OpenFX. Порядок в [дорожной карте](docs/ROADMAP.md).

## Скачать

Выпусков пока нет. Установщики для macOS, Windows и Linux собираются и проверяются при каждой их правке ([docs/PACKAGING.md](docs/PACKAGING.md)); скачать первые можно будет с версией 0.1.

## Сборка из исходников

Нужны Rust 1.97 (версия закреплена в `rust-toolchain.toml`, rustup поставит её сам) и файлы разработки FFmpeg 9.1.

```sh
cargo build -p mish-media-helper            # читает и пишет медиа, приложение ищет его рядом
cargo run -p mish-app -- examples/opener.mish
cargo run -p mish-cli -- render --project examples/hello.mish --comp Main --frame 0 --out frame.png
cargo xtask ci                              # всё, что проверяет CI
```

- **Linux**: драйвер Vulkan, заголовки X11, Wayland и ALSA и libclang, например `mesa-vulkan-drivers libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libasound2-dev libclang-dev`, и FFmpeg 9.1, папку которого называет `FFMPEG_DIR`.
- **macOS**: Xcode command line tools и `brew install ffmpeg`.
- **Windows**: MSVC, LLVM (`LIBCLANG_PATH`) и динамическая сборка FFmpeg 9.1: папка в `FFMPEG_DIR`, её `bin` в `PATH`.

## Что пока не работает

В [docs/PARITY.md](docs/PARITY.md) перечислены 505 функций After Effects и состояние каждой. Ни одна ещё не сверена с кадром из самого After Effects: сцены и скрипт готовы ([docs/FIDELITY.md](docs/FIDELITY.md)) и ждут человека, у которого он есть. Процесс декодирования пока работает без песочницы, поэтому открывайте только те файлы, которым доверяете.

## Как помочь

[CONTRIBUTING.md](CONTRIBUTING.md), архитектура в [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), дорожная карта в [docs/ROADMAP.md](docs/ROADMAP.md), решения в [docs/adr](docs/adr). Сообщения об уязвимостях: [SECURITY.md](SECURITY.md).

## Авторы и полноправные совладельцы

- [j4sm1num](https://github.com/j4sm1num)
- [TopNots](https://github.com/TopNots)

## Лицензия

MISH Effects распространяется под [GNU General Public License v3.0 only](LICENSE) (`GPL-3.0-only`). Программу можно использовать, изучать, распространять и менять; при распространении её самой или изменённой версии нужно сохранить ту же лицензию и дать исходный код. Сторонние компоненты: [THIRD_PARTY.md](THIRD_PARTY.md).

---

<sub>MISH Effects is an independent project, not affiliated with or endorsed by Adobe. After Effects is a trademark of Adobe.</sub>
