# Effects

What every effect does and the values it takes. The list is made from the descriptions in
`crates/mish-effects`: `MISH_UPDATE_DOCS=1 cargo test -p mish-app --bin mish effect_docs`.

Values outside the range count as its nearest end. All parameters can be animated.

<!-- effects:begin -->

## Colour

### Colour Balance (Цветовой баланс)

In projects: `color_balance`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Shadows: Red | `shadow_red` | -100 to 100 % | 0 % |
| Shadows: Green | `shadow_green` | -100 to 100 % | 0 % |
| Shadows: Blue | `shadow_blue` | -100 to 100 % | 0 % |
| Midtones: Red | `middle_red` | -100 to 100 % | 0 % |
| Midtones: Green | `middle_green` | -100 to 100 % | 0 % |
| Midtones: Blue | `middle_blue` | -100 to 100 % | 0 % |
| Highlights: Red | `light_red` | -100 to 100 % | 0 % |
| Highlights: Green | `light_green` | -100 to 100 % | 0 % |
| Highlights: Blue | `light_blue` | -100 to 100 % | 0 % |
| Preserve Luminosity | `keep_light` | on, off | on |

### Curves (Кривые)

In projects: `curves`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| All Colours | `all` | a curve from 0 to 1 | a straight line |
| Red | `red` | a curve from 0 to 1 | a straight line |
| Green | `green` | a curve from 0 to 1 | a straight line |
| Blue | `blue` | a curve from 0 to 1 | a straight line |
| Alpha | `alpha` | a curve from 0 to 1 | a straight line |

### Exposure (Экспозиция)

In projects: `exposure`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Stops | `stops` | -20 to 20 | 0 |
| Offset | `offset` | -10 to 10 | 0 |
| Gamma | `gamma` | 0.01 to 100 | 1 |

### Hue/Saturation (Цветовой тон/Насыщенность)

In projects: `hue_saturation`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colours | `range` | All, Reds, Yellows, Greens, Cyans, Blues, Magentas | All |
| Hue | `hue` | -36000 to 36000° | 0° |
| Saturation | `saturation` | -100 to 1000 % | 0 % |
| Lightness | `lightness` | -100 to 100 % | 0 % |
| Colorize | `colorize` | on, off | off |

### Levels (Уровни)

In projects: `levels`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Channel | `channel` | All Colours, Red, Green, Blue, Alpha | All Colours |
| Input Black | `black` | -400 to 400 % | 0 % |
| Input White | `white` | -400 to 400 % | 100 % |
| Gamma | `gamma` | 0.01 to 100 | 1 |
| Output Black | `out_black` | -400 to 400 % | 0 % |
| Output White | `out_white` | -400 to 400 % | 100 % |
| Clip Below Black | `clip_black` | on, off | on |
| Clip Above White | `clip_white` | on, off | off |

### Apply LUT (Применить LUT)

In projects: `lut`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| File | `file` | a file | none |
| Amount | `amount` | 0 to 100 % | 100 % |

### Photo Filter (Фотофильтр)

In projects: `photo_filter`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0.95, 0.6, 0.2, alpha 1 |
| Density | `density` | 0 to 100 % | 25 % |
| Preserve Luminosity | `keep_light` | on, off | on |

### Tint (Тонирование)

In projects: `tint`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Black Becomes | `black` | a colour | 0, 0, 0, alpha 1 |
| White Becomes | `white` | a colour | 1, 1, 1, alpha 1 |
| Amount | `amount` | 0 to 100 % | 100 % |

### Tritone (Тритонирование)

In projects: `tritone`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Shadows | `shadows` | a colour | 0, 0, 0, alpha 1 |
| Midtones | `middle` | a colour | 0.5, 0.38, 0.27, alpha 1 |
| Highlights | `highlights` | a colour | 1, 1, 1, alpha 1 |
| Amount | `amount` | 0 to 100 % | 100 % |

<!-- effects:end -->
