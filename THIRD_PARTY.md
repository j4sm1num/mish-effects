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
| resvg | Apache-2.0 OR MIT | `cargo xtask icons` |
| imbl, imbl-sized-chunks | MPL-2.0+ | модель проекта (неизменяемые коллекции для undo) |

Знак и надпись MISH Effects нарисованы в этом репозитории (`tools/brand/brand.py`); буквы надписи собственные, шрифты не использовались. Кривая знака построена по формуле Mish: f(x) = x · tanh(ln(1 + eˣ)).
