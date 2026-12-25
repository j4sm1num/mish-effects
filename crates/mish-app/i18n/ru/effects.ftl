# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = Размытие и резкость
effects-category-channel = Каналы
effects-category-color = Цвет
effects-category-control = Управление выражениями
effects-category-distort = Искажение
effects-category-generate = Генерация
effects-category-noise = Шум и зерно
effects-category-stylize = Стилизация
effects-category-transition = Переходы

effects-search = Поиск эффектов и пресетов
effects-presets = Мои пресеты
effects-apply = Применить к выделенным слоям
effects-add = Добавить эффект
effects-on = Эффект включён
effects-reset = Сбросить
effects-pick-layer = Выделите слой с изображением, чтобы наложить эффект
effects-none = Эффектов нет
effects-none-hint = Перетащите эффект сюда или добавьте кнопкой «плюс»
effects-no-picture = У этого слоя нет изображения, но можно добавить управление выражениями
effects-locked = Слой заблокирован
effects-unknown = В этой версии программы нет такого эффекта. В проекте он сохранится как есть
effects-preset-title = Сохранить пресет
effects-preset-replaces = Заменит пресет с этим названием
effects-preset-saved = Пресет сохранён: { $name }
effects-preset-failed = Не удалось изменить пресет: { $why }
effects-delete-preset = Удалить пресет
effects-delete-for-good = Удалить навсегда
effects-broken-presets = { $n ->
    [one] Не читается { $n } файл пресета
    [few] Не читаются { $n } файла пресетов
   *[other] Не читаются { $n } файлов пресетов
}

curve-add = Добавить точку
curve-point = Точка { $n }
curve-input = Вход
curve-output = Выход
curve-delete = Удалить точку
curve-straight = Выпрямить

table-choose = Выбрать файл…
table-missing = Файл { $file } не найден, эффект ничего не меняет
table-unreadable = Не удалось прочитать { $file } как LUT, эффект ничего не меняет

effect-color_balance = Цветовой баланс
effect-color_balance-shadow_red = Тени: красный
effect-color_balance-shadow_green = Тени: зелёный
effect-color_balance-shadow_blue = Тени: синий
effect-color_balance-middle_red = Средние тона: красный
effect-color_balance-middle_green = Средние тона: зелёный
effect-color_balance-middle_blue = Средние тона: синий
effect-color_balance-light_red = Света: красный
effect-color_balance-light_green = Света: зелёный
effect-color_balance-light_blue = Света: синий
effect-color_balance-keep_light = Сохранять яркость

effect-curves = Кривые
effect-curves-all = Все цвета
effect-curves-red = Красный
effect-curves-green = Зелёный
effect-curves-blue = Синий
effect-curves-alpha = Альфа

effect-exposure = Экспозиция
effect-exposure-stops = Ступени
effect-exposure-offset = Сдвиг
effect-exposure-gamma = Гамма

effect-hue_saturation = Цветовой тон/Насыщенность
effect-hue_saturation-range = Цвета
effect-hue_saturation-range-all = Все
effect-hue_saturation-range-reds = Красные
effect-hue_saturation-range-yellows = Жёлтые
effect-hue_saturation-range-greens = Зелёные
effect-hue_saturation-range-cyans = Голубые
effect-hue_saturation-range-blues = Синие
effect-hue_saturation-range-magentas = Пурпурные
effect-hue_saturation-hue = Цветовой тон
effect-hue_saturation-saturation = Насыщенность
effect-hue_saturation-lightness = Яркость
effect-hue_saturation-colorize = Окрасить

effect-levels = Уровни
effect-levels-channel = Канал
effect-levels-channel-all = Все цвета
effect-levels-channel-red = Красный
effect-levels-channel-green = Зелёный
effect-levels-channel-blue = Синий
effect-levels-channel-alpha = Альфа
effect-levels-black = Чёрный на входе
effect-levels-white = Белый на входе
effect-levels-gamma = Гамма
effect-levels-out_black = Чёрный на выходе
effect-levels-out_white = Белый на выходе
effect-levels-clip_black = Обрезать темнее чёрного
effect-levels-clip_white = Обрезать светлее белого

effect-lut = Применить LUT
effect-lut-file = Файл
effect-lut-amount = Сила

effect-photo_filter = Фотофильтр
effect-photo_filter-color = Цвет
effect-photo_filter-density = Плотность
effect-photo_filter-keep_light = Сохранять яркость

effect-tint = Тонирование
effect-tint-black = Чёрный становится
effect-tint-white = Белый становится
effect-tint-amount = Сила

effect-tritone = Тритонирование
effect-tritone-shadows = Тени
effect-tritone-middle = Средние тона
effect-tritone-highlights = Света
effect-tritone-amount = Сила

effect-fill = Заливка
effect-fill-color = Цвет
effect-fill-amount = Сила

effect-four_colors = Градиент из 4 цветов
effect-four_colors-point_1 = Точка 1
effect-four_colors-color_1 = Цвет 1
effect-four_colors-point_2 = Точка 2
effect-four_colors-color_2 = Цвет 2
effect-four_colors-point_3 = Точка 3
effect-four_colors-color_3 = Цвет 3
effect-four_colors-point_4 = Точка 4
effect-four_colors-color_4 = Цвет 4
effect-four_colors-softness = Мягкость
effect-four_colors-scatter = Рассеивание
effect-four_colors-amount = Сила

effect-gradient = Градиент
effect-gradient-start = Начало
effect-gradient-start_color = Цвет в начале
effect-gradient-end = Конец
effect-gradient-end_color = Цвет в конце
effect-gradient-shape = Форма
effect-gradient-shape-linear = Линейный
effect-gradient-shape-radial = Радиальный
effect-gradient-scatter = Рассеивание
effect-gradient-amount = Сила

effect-drop_shadow = Тень
effect-drop_shadow-color = Цвет
effect-drop_shadow-opacity = Непрозрачность
effect-drop_shadow-direction = Направление
effect-drop_shadow-distance = Расстояние
effect-drop_shadow-softness = Мягкость
effect-drop_shadow-only = Только тень

effect-glow = Свечение
effect-glow-threshold = Порог
effect-glow-radius = Радиус
effect-glow-intensity = Яркость
effect-glow-colors = Цвета
effect-glow-colors-own = Слоя
effect-glow-colors-chosen = Выбранный
effect-glow-color = Цвет
effect-glow-mode = Наложение
effect-glow-mode-add = Сложение
effect-glow-mode-screen = Осветление
effect-glow-only = Только свечение

effects-no-layer = Нет
effects-is-on = Включено
effects-off = Выключено
effects-names-hint = По одному в строке

effect-angle_control = Управление: угол
effect-angle_control-angle = Угол

effect-checkbox_control = Управление: флажок
effect-checkbox_control-checkbox = Флажок

effect-color_control = Управление: цвет
effect-color_control-color = Цвет

effect-dropdown_menu_control = Управление: меню
effect-dropdown_menu_control-menu = Меню
effect-dropdown_menu_control-items = Пункты

effect-layer_control = Управление: слой
effect-layer_control-layer = Слой

effect-point_control = Управление: точка
effect-point_control-point = Точка

effect-slider_control = Управление: ползунок
effect-slider_control-slider = Ползунок
