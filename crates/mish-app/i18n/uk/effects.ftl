# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = Розмиття та різкість
effects-category-channel = Канали
effects-category-color = Колір
effects-category-control = Керування виразами
effects-category-distort = Спотворення
effects-category-generate = Генерація
effects-category-noise = Шум і зерно
effects-category-stylize = Стилізація
effects-category-transition = Переходи

effects-search = Пошук ефектів і пресетів
effects-presets = Мої пресети
effects-apply = Застосувати до вибраних шарів
effects-add = Додати ефект
effects-on = Ефект увімкнено
effects-reset = Скинути
effects-pick-layer = Виберіть шар із зображенням
effects-none = Ефектів немає
effects-none-hint = Перетягніть ефект сюди або додайте кнопкою «плюс»
effects-no-picture = У цього шару немає зображення, але можна додати керування виразами
effects-locked = Шар заблоковано
effects-unknown = У цій версії програми немає такого ефекту. У проєкті він збережеться як є
effects-preset-title = Зберегти пресет
effects-preset-replaces = Замінить пресет із такою назвою
effects-preset-saved = Пресет збережено: { $name }
effects-preset-failed = Не вдалося змінити пресет: { $why }
effects-delete-preset = Видалити пресет
effects-delete-for-good = Видалити назавжди
effects-broken-presets = { $n ->
    [one] Не читається { $n } файл пресету
    [few] Не читаються { $n } файли пресетів
   *[many] Не читаються { $n } файлів пресетів
}

curve-add = Додати точку
curve-point = Точка { $n }
curve-input = Вхід
curve-output = Вихід
curve-delete = Видалити точку
curve-straight = Випрямити

table-choose = Вибрати файл…
table-missing = Файл { $file } не знайдено, ефект нічого не змінює
table-unreadable = Не вдалося прочитати { $file } як LUT, ефект нічого не змінює

effect-directional_blur = Спрямоване розмиття
effect-directional_blur-direction = Напрямок
effect-directional_blur-length = Довжина

effect-gaussian_blur = Розмиття за Гаусом
effect-gaussian_blur-radius = Радіус
effect-gaussian_blur-directions = Напрямки
effect-gaussian_blur-directions-both = Обидва
effect-gaussian_blur-directions-across = По горизонталі
effect-gaussian_blur-directions-down = По вертикалі
effect-gaussian_blur-keep_shape = Зберегти краї

effect-lens_blur = Розмиття об’єктива
effect-lens_blur-radius = Радіус
effect-lens_blur-shape = Форма отвору
effect-lens_blur-shape-circle = Коло
effect-lens_blur-shape-three = 3 пелюстки
effect-lens_blur-shape-four = 4 пелюстки
effect-lens_blur-shape-five = 5 пелюсток
effect-lens_blur-shape-six = 6 пелюсток
effect-lens_blur-shape-seven = 7 пелюсток
effect-lens_blur-shape-eight = 8 пелюсток
effect-lens_blur-rotation = Поворот
effect-lens_blur-roundness = Округлість
effect-lens_blur-highlights = Сила відблисків
effect-lens_blur-threshold = Поріг відблисків
effect-map_blur = Розмиття за картою
effect-map_blur-radius = Радіус
effect-map_blur-map = Шар-карта
effect-map_blur-place = Положення карти
effect-map_blur-place-stretched = Розтягнути на шар
effect-map_blur-place-in_place = На своєму місці
effect-map_blur-invert = Розмивати темне

effect-sharpen = Різкість
effect-sharpen-amount = Величина
effect-sharpen-radius = Радіус
effect-sharpen-threshold = Поріг

effect-spin_blur = Кругове розмиття
effect-spin_blur-center = Центр
effect-spin_blur-angle = Кут

effect-zoom_blur = Розмиття від центру
effect-zoom_blur-center = Центр
effect-zoom_blur-amount = Величина

effect-color_balance = Баланс кольорів
effect-color_balance-shadow_red = Тіні: Червоний
effect-color_balance-shadow_green = Тіні: Зелений
effect-color_balance-shadow_blue = Тіні: Синій
effect-color_balance-middle_red = Середні: Червоний
effect-color_balance-middle_green = Середні: Зелений
effect-color_balance-middle_blue = Середні: Синій
effect-color_balance-light_red = Світлі: Червоний
effect-color_balance-light_green = Світлі: Зелений
effect-color_balance-light_blue = Світлі: Синій
effect-color_balance-keep_light = Зберігати яскравість

effect-curves = Криві
effect-curves-all = Усі кольори
effect-curves-red = Червоний
effect-curves-green = Зелений
effect-curves-blue = Синій
effect-curves-alpha = Альфа

effect-exposure = Експозиція
effect-exposure-stops = Стопи
effect-exposure-offset = Зсув
effect-exposure-gamma = Гамма

effect-hue_saturation = Відтінок/Насиченість
effect-hue_saturation-range = Кольори
effect-hue_saturation-range-all = Усі
effect-hue_saturation-range-reds = Червоні
effect-hue_saturation-range-yellows = Жовті
effect-hue_saturation-range-greens = Зелені
effect-hue_saturation-range-cyans = Блакитні
effect-hue_saturation-range-blues = Сині
effect-hue_saturation-range-magentas = Пурпурові
effect-hue_saturation-hue = Відтінок
effect-hue_saturation-saturation = Насиченість
effect-hue_saturation-lightness = Яскравість
effect-hue_saturation-colorize = Тонувати

effect-levels = Рівні
effect-levels-channel = Канал
effect-levels-channel-all = Усі кольори
effect-levels-channel-red = Червоний
effect-levels-channel-green = Зелений
effect-levels-channel-blue = Синій
effect-levels-channel-alpha = Альфа
effect-levels-black = Вхід: чорний
effect-levels-white = Вхід: білий
effect-levels-gamma = Гамма
effect-levels-out_black = Вихід: чорний
effect-levels-out_white = Вихід: білий
effect-levels-clip_black = Обрізати чорний
effect-levels-clip_white = Обрізати білий

effect-lut = Застосувати LUT
effect-lut-file = Файл
effect-lut-amount = Величина

effect-photo_filter = Фотофільтр
effect-photo_filter-color = Колір
effect-photo_filter-density = Щільність
effect-photo_filter-keep_light = Зберігати яскравість

effect-tint = Тонування
effect-tint-black = Чорний стає
effect-tint-white = Білий стає
effect-tint-amount = Величина

effect-tritone = Тритон
effect-tritone-shadows = Тіні
effect-tritone-middle = Середні тони
effect-tritone-highlights = Світлі тони
effect-tritone-amount = Величина

effect-fill = Заливка
effect-fill-color = Колір
effect-fill-amount = Величина

effect-four_colors = Градієнт із 4 кольорів
effect-four_colors-point_1 = Точка 1
effect-four_colors-color_1 = Колір 1
effect-four_colors-point_2 = Точка 2
effect-four_colors-color_2 = Колір 2
effect-four_colors-point_3 = Точка 3
effect-four_colors-color_3 = Колір 3
effect-four_colors-point_4 = Точка 4
effect-four_colors-color_4 = Колір 4
effect-four_colors-softness = М’якість
effect-four_colors-scatter = Розсіювання
effect-four_colors-amount = Величина

effect-gradient = Градієнт
effect-gradient-start = Початок
effect-gradient-start_color = Колір на початку
effect-gradient-end = Кінець
effect-gradient-end_color = Колір у кінці
effect-gradient-shape = Форма
effect-gradient-shape-linear = Лінійний градієнт
effect-gradient-shape-radial = Радіальний градієнт
effect-gradient-scatter = Розсіювання
effect-gradient-amount = Величина

effect-drop_shadow = Тінь
effect-drop_shadow-color = Колір
effect-drop_shadow-opacity = Непрозорість
effect-drop_shadow-direction = Напрямок
effect-drop_shadow-distance = Відстань
effect-drop_shadow-softness = М’якість
effect-drop_shadow-only = Лише тінь

effect-glow = Світіння
effect-glow-threshold = Поріг
effect-glow-radius = Радіус
effect-glow-intensity = Інтенсивність
effect-glow-colors = Кольори
effect-glow-colors-own = Шару
effect-glow-colors-chosen = Вибраний
effect-glow-color = Колір
effect-glow-mode = Накладання
effect-glow-mode-add = Додавання
effect-glow-mode-screen = Екран
effect-glow-only = Лише світіння

effect-mirror = Дзеркало
effect-mirror-center = Центр
effect-mirror-angle = Кут

effect-offset = Зсув
effect-offset-center = Новий центр
effect-offset-original = Оригінал

effect-gradient_wipe = Градієнтна шторка
effect-gradient_wipe-completion = Завершення
effect-gradient_wipe-softness = М’якість
effect-gradient_wipe-invert = Спочатку світле
effect-gradient_wipe-map = Шар-карта
effect-gradient_wipe-place = Положення карти
effect-gradient_wipe-place-stretched = Розтягнути на шар
effect-gradient_wipe-place-in_place = На своєму місці

effect-linear_wipe = Лінійна шторка
effect-linear_wipe-completion = Завершення
effect-linear_wipe-angle = Напрямок
effect-linear_wipe-feather = Розтушування

effect-radial_wipe = Радіальна шторка
effect-radial_wipe-completion = Завершення
effect-radial_wipe-start = Початковий кут
effect-radial_wipe-center = Центр
effect-radial_wipe-way = Хід
effect-radial_wipe-way-clockwise = За годинниковою стрілкою
effect-radial_wipe-way-counterclockwise = Проти годинникової стрілки
effect-radial_wipe-way-both = В обидва боки
effect-radial_wipe-feather = Розтушування

effect-motion_tile = Плитка
effect-motion_tile-center = Центр плитки
effect-motion_tile-tile_width = Ширина плитки
effect-motion_tile-tile_height = Висота плитки
effect-motion_tile-output_width = Ширина виводу
effect-motion_tile-output_height = Висота виводу
effect-motion_tile-mirror = Дзеркальні краї
effect-motion_tile-phase = Фаза
effect-motion_tile-rows = Зсувати рядки

effect-transform = Трансформація
effect-transform-anchor = Опорна точка
effect-transform-position = Позиція
effect-transform-uniform = Пропорційно
effect-transform-scale = Масштаб
effect-transform-scale_width = Масштаб шир.
effect-transform-skew = Нахил
effect-transform-skew_axis = Вісь нахилу
effect-transform-rotation = Поворот
effect-transform-opacity = Непрозорість

effect-fractal_noise = Фрактальний шум
effect-fractal_noise-kind = Тип
effect-fractal_noise-kind-basic = Звичайний
effect-fractal_noise-kind-turbulent = Турбулентний
effect-fractal_noise-kind-ridged = Гребені
effect-fractal_noise-invert = Інвертувати
effect-fractal_noise-contrast = Контраст
effect-fractal_noise-brightness = Яскравість
effect-fractal_noise-size = Розмір
effect-fractal_noise-stretch = Розтягнення
effect-fractal_noise-rotation = Поворот
effect-fractal_noise-offset = Зсув
effect-fractal_noise-complexity = Складність
effect-fractal_noise-influence = Сила деталей
effect-fractal_noise-detail = Розмір деталей
effect-fractal_noise-evolution = Розвиток
effect-fractal_noise-cycle = Цикл, обертів
effect-fractal_noise-seed = Випадкове число
effect-fractal_noise-amount = Величина

effects-no-layer = Немає
effects-this-layer = Цей самий шар
effects-is-on = Увімкнено
effects-off = Вимкнено
effects-names-hint = По одному в рядку

effect-angle_control = Керування: кут
effect-angle_control-angle = Кут

effect-checkbox_control = Керування: прапорець
effect-checkbox_control-checkbox = Прапорець

effect-color_control = Керування: колір
effect-color_control-color = Колір

effect-dropdown_menu_control = Керування: меню
effect-dropdown_menu_control-menu = Меню
effect-dropdown_menu_control-items = Пункти

effect-layer_control = Керування: шар
effect-layer_control-layer = Шар

effect-point_control = Керування: точка
effect-point_control-point = Точка

effect-slider_control = Керування: повзунок
effect-slider_control-slider = Повзунок
