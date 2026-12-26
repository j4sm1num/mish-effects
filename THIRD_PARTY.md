# Сторонний код и ресурсы

MISH Effects распространяется под GPL-3.0-only (файл `LICENSE`). Код из чужих проектов в репозиторий не копировался. Зависимости подключены через Cargo; `cargo deny` (`deny.toml`) пропускает только лицензии, совместимые с GPL-3.0.

Заметные зависимости и их лицензии:

| Что | Лицензия | Где используется |
|---|---|---|
| wgpu, naga | MIT OR Apache-2.0 | GPU |
| egui, eframe, egui_dock | MIT OR Apache-2.0 | интерфейс |
| Шрифты egui по умолчанию (epaint_default_fonts) | OFL-1.1, Ubuntu Font Licence 1.0 | интерфейс |
| ocio (порт OpenColorIO) | BSD-3-Clause | mish-color: OCIO на CPU и WGSL для GPU, ACES 1.3 и 2.0, LUT |
| rquickjs / QuickJS | MIT | эксперимент, позже mish-expr |
| resvg | Apache-2.0 OR MIT | `cargo xtask icons`, иконки интерфейса |
| ron | MIT OR Apache-2.0 | настройки окна и темы (eframe) |
| ureq, rustls, rustls-platform-verifier | MIT OR Apache-2.0 (rustls ещё ISC) | проверка обновлений по HTTPS |
| aws-lc-rs, aws-lc-sys (AWS-LC) | ISC, Apache-2.0, MIT, BSD-3-Clause | шифрование соединения для проверки обновлений |
| IBM Plex Sans, IBM Plex Mono (`assets/fonts`) | OFL-1.1, текст лицензии в `assets/fonts/OFL.txt` | шрифты интерфейса, буквы надписи |
| Урезанные Noto Sans (арабский, иврит, деванагари, бенгальский, тамильский, тайский), M PLUS 1p, ZCOOL XiaoWei, Gowun Dodum (`crates/mish-render/tests/scripts`) | OFL-1.1, текст и авторы в `OFL.txt` рядом | только тесты, в установщики не входят |
| imbl, imbl-sized-chunks | MPL-2.0+ | модель проекта (неизменяемые коллекции для undo) |

Знак MISH Effects и иконки интерфейса (`assets/icons`) нарисованы в этом репозитории (`tools/brand/brand.py`). Кривая знака построена по формуле Mish: f(x) = x · tanh(ln(1 + eˣ)). Буквы надписи взяты из IBM Plex Sans и переведены в кривые (`tools/brand/ttf.py`); сам шрифт не изменялся, файлы шрифтов распространяются без изменений вместе с лицензией OFL-1.1 (имя «Plex» зарезервировано за IBM).
