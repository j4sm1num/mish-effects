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
effects-pick-layer = Выделите слой с изображением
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

effect-directional_blur = Направленное размытие
effect-directional_blur-direction = Направление
effect-directional_blur-length = Длина

effect-gaussian_blur = Размытие по Гауссу
effect-gaussian_blur-radius = Радиус
effect-gaussian_blur-directions = Направления
effect-gaussian_blur-directions-both = По обеим осям
effect-gaussian_blur-directions-across = По горизонтали
effect-gaussian_blur-directions-down = По вертикали
effect-gaussian_blur-keep_shape = Сохранить контур

effect-lens_blur = Размытие объектива
effect-lens_blur-radius = Радиус
effect-lens_blur-shape = Форма диафрагмы
effect-lens_blur-shape-circle = Круг
effect-lens_blur-shape-three = 3 лепестка
effect-lens_blur-shape-four = 4 лепестка
effect-lens_blur-shape-five = 5 лепестков
effect-lens_blur-shape-six = 6 лепестков
effect-lens_blur-shape-seven = 7 лепестков
effect-lens_blur-shape-eight = 8 лепестков
effect-lens_blur-rotation = Поворот
effect-lens_blur-roundness = Скруглённость
effect-lens_blur-highlights = Яркость бликов
effect-lens_blur-threshold = Порог бликов

effect-map_blur = Размытие по карте
effect-map_blur-radius = Радиус
effect-map_blur-map = Слой-карта
effect-map_blur-place = Положение карты
effect-map_blur-place-stretched = Растянуть на слой
effect-map_blur-place-in_place = На своём месте
effect-map_blur-invert = Размывать тёмное

effect-sharpen = Резкость
effect-sharpen-amount = Сила
effect-sharpen-radius = Радиус
effect-sharpen-threshold = Порог

effect-spin_blur = Круговое размытие
effect-spin_blur-center = Центр
effect-spin_blur-angle = Угол

effect-zoom_blur = Размытие от центра
effect-zoom_blur-center = Центр
effect-zoom_blur-amount = Сила

effect-color_balance = Цветовой баланс
effect-color_balance-shadow_red = Тени: красный
effect-color_balance-shadow_green = Тени: зелёный
effect-color_balance-shadow_blue = Тени: синий
effect-color_balance-middle_red = Средние: красный
effect-color_balance-middle_green = Средние: зелёный
effect-color_balance-middle_blue = Средние: синий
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
effect-levels-black = Вход: чёрный
effect-levels-white = Вход: белый
effect-levels-gamma = Гамма
effect-levels-out_black = Выход: чёрный
effect-levels-out_white = Выход: белый
effect-levels-clip_black = Обрезать чёрный
effect-levels-clip_white = Обрезать белый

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
effect-glow-mode-screen = Экран
effect-glow-only = Только свечение

effect-mirror = Зеркало
effect-mirror-center = Центр
effect-mirror-angle = Угол

effect-offset = Смещение
effect-offset-center = Новый центр
effect-offset-original = Доля исходного

effect-gradient_wipe = Градиентная шторка
effect-gradient_wipe-completion = Завершение
effect-gradient_wipe-softness = Мягкость
effect-gradient_wipe-invert = Светлое первым
effect-gradient_wipe-map = Слой-карта
effect-gradient_wipe-place = Положение карты
effect-gradient_wipe-place-stretched = Растянуть на слой
effect-gradient_wipe-place-in_place = На своём месте

effect-linear_wipe = Линейная шторка
effect-linear_wipe-completion = Завершение
effect-linear_wipe-angle = Направление
effect-linear_wipe-feather = Растушёвка

effect-radial_wipe = Радиальная шторка
effect-radial_wipe-completion = Завершение
effect-radial_wipe-start = Начальный угол
effect-radial_wipe-center = Центр
effect-radial_wipe-way = Ход
effect-radial_wipe-way-clockwise = По часовой стрелке
effect-radial_wipe-way-counterclockwise = Против часовой стрелки
effect-radial_wipe-way-both = В обе стороны
effect-radial_wipe-feather = Растушёвка

effect-motion_tile = Плитка
effect-motion_tile-center = Центр плитки
effect-motion_tile-tile_width = Ширина плитки
effect-motion_tile-tile_height = Высота плитки
effect-motion_tile-output_width = Ширина вывода
effect-motion_tile-output_height = Высота вывода
effect-motion_tile-mirror = Отражать края
effect-motion_tile-phase = Фаза
effect-motion_tile-rows = Сдвигать ряды

effect-transform = Трансформация
effect-transform-anchor = Опорная точка
effect-transform-position = Положение
effect-transform-uniform = Единый масштаб
effect-transform-scale = Масштаб
effect-transform-scale_width = Масштаб ширины
effect-transform-skew = Наклон
effect-transform-skew_axis = Ось наклона
effect-transform-rotation = Поворот
effect-transform-opacity = Непрозрачность

effect-fractal_noise = Фрактальный шум
effect-fractal_noise-kind = Тип
effect-fractal_noise-kind-basic = Обычный
effect-fractal_noise-kind-turbulent = Турбулентный
effect-fractal_noise-kind-ridged = Гребни
effect-fractal_noise-invert = Инвертировать
effect-fractal_noise-contrast = Контраст
effect-fractal_noise-brightness = Яркость
effect-fractal_noise-size = Размер
effect-fractal_noise-stretch = Растяжение
effect-fractal_noise-rotation = Поворот
effect-fractal_noise-offset = Сдвиг
effect-fractal_noise-complexity = Сложность
effect-fractal_noise-influence = Сила деталей
effect-fractal_noise-detail = Размер деталей
effect-fractal_noise-evolution = Развитие
effect-fractal_noise-cycle = Цикл, обороты
effect-fractal_noise-seed = Случайное число
effect-fractal_noise-amount = Сила

effects-no-layer = Нет
effects-this-layer = Этот же слой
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
