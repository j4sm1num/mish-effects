# Effects

What every effect does and the values it takes. The list is made from the descriptions in
`crates/mish-effects`: `MISH_UPDATE_DOCS=1 cargo test -p mish-app --bin mish effect_docs`.

Values outside the range count as its nearest end. All parameters can be animated.

<!-- effects:begin -->

## Blur & Sharpen

### Directional Blur (Направленное размытие)

In projects: `directional_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Direction | `direction` | any angle | 90° |
| Length | `length` | 0 to 2000 px | 40 px |

### Gaussian Blur (Размытие по Гауссу)

In projects: `gaussian_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 2000 px | 20 px |
| Directions | `directions` | Both, Horizontal, Vertical | Both |
| Keep Outline | `keep_shape` | on, off | off |

### Lens Blur (Размытие объектива)

In projects: `lens_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 500 px | 20 px |
| Iris Shape | `shape` | Circle, 3 Blades, 4 Blades, 5 Blades, 6 Blades, 7 Blades, 8 Blades | Circle |
| Rotation | `rotation` | any angle | 0° |
| Roundness | `roundness` | 0 to 100 % | 0 % |
| Highlight Gain | `highlights` | 0 to 2000 % | 0 % |
| Highlight Threshold | `threshold` | 0 to 100 % | 85 % |

### Blur by Map (Размытие по карте)

In projects: `map_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 2000 px | 40 px |
| Map Layer | `map` | a layer of the composition | none |
| Map Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |
| Dark Is Blurred | `invert` | on, off | off |

### Sharpen (Резкость)

In projects: `sharpen`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Amount | `amount` | 0 to 1000 % | 100 % |
| Radius | `radius` | 0 to 500 px | 3 px |
| Threshold | `threshold` | 0 to 100 % | 0 % |

### Spin Blur (Круговое размытие)

In projects: `spin_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Angle | `angle` | 0 to 359° | 15° |

### Zoom Blur (Размытие от центра)

In projects: `zoom_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Amount | `amount` | 0 to 200 % | 20 % |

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

## Expression Controls

### Angle Control (Управление: угол)

In projects: `angle_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Angle | `angle` | any angle | 0° |

### Checkbox Control (Управление: флажок)

In projects: `checkbox_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Checkbox | `checkbox` | on, off | off |

### Colour Control (Управление: цвет)

In projects: `color_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 1, 0, 0, alpha 1 |

### Menu Control (Управление: меню)

In projects: `dropdown_menu_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Menu | `menu` | one of the names, from 1 | 1 |
| Items | `items` | names, one in a line | 1, 2, 3 |

### Layer Control (Управление: слой)

In projects: `layer_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Layer | `layer` | a layer of the composition | none |

### Point Control (Управление: точка)

In projects: `point_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Point | `point` | a point | 50 %, 50 % of the layer |

### Slider Control (Управление: ползунок)

In projects: `slider_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Slider | `slider` | -1000000 to 1000000 | 0 |

## Distort

### Mirror (Зеркало)

In projects: `mirror`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Angle | `angle` | any angle | 0° |

### Motion Tile (Плитка)

In projects: `motion_tile`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Tile Centre | `center` | a point | 50 %, 50 % of the layer |
| Tile Width | `tile_width` | 1 to 1000 % | 100 % |
| Tile Height | `tile_height` | 1 to 1000 % | 100 % |
| Output Width | `output_width` | 0 to 3000 % | 100 % |
| Output Height | `output_height` | 0 to 3000 % | 100 % |
| Mirror Edges | `mirror` | on, off | off |
| Phase | `phase` | -360000 to 360000° | 0° |
| Shift Rows | `rows` | on, off | off |

### Offset (Смещение)

In projects: `offset`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| New Centre | `center` | a point | 50 %, 50 % of the layer |
| Original | `original` | 0 to 100 % | 0 % |

### Transform (Трансформация)

In projects: `transform`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Anchor Point | `anchor` | a point | 50 %, 50 % of the layer |
| Position | `position` | a point | 50 %, 50 % of the layer |
| Uniform Scale | `uniform` | on, off | on |
| Scale | `scale` | -10000 to 10000 % | 100 % |
| Scale Width | `scale_width` | -10000 to 10000 % | 100 % |
| Skew | `skew` | -85 to 85° | 0° |
| Skew Axis | `skew_axis` | -360000 to 360000° | 0° |
| Rotation | `rotation` | -360000 to 360000° | 0° |
| Opacity | `opacity` | 0 to 100 % | 100 % |

## Generate

### Fill (Заливка)

In projects: `fill`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0.9, 0.25, 0.2, alpha 1 |
| Amount | `amount` | 0 to 100 % | 100 % |

### Four-Colour Gradient (Градиент из 4 цветов)

In projects: `four_colors`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Point 1 | `point_1` | a point | 10 %, 10 % of the layer |
| Colour 1 | `color_1` | a colour | 1, 0.8, 0.25, alpha 1 |
| Point 2 | `point_2` | a point | 90 %, 10 % of the layer |
| Colour 2 | `color_2` | a colour | 0.1, 0.7, 0.6, alpha 1 |
| Point 3 | `point_3` | a point | 10 %, 90 % of the layer |
| Colour 3 | `color_3` | a colour | 0.9, 0.25, 0.35, alpha 1 |
| Point 4 | `point_4` | a point | 90 %, 90 % of the layer |
| Colour 4 | `color_4` | a colour | 0.2, 0.3, 0.9, alpha 1 |
| Softness | `softness` | 0 to 100 % | 50 % |
| Scatter | `scatter` | 0 to 100 % | 0 % |
| Amount | `amount` | 0 to 100 % | 100 % |

### Gradient (Градиент)

In projects: `gradient`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Start | `start` | a point | 50 %, 0 % of the layer |
| Start Colour | `start_color` | a colour | 0, 0, 0, alpha 1 |
| End | `end` | a point | 50 %, 100 % of the layer |
| End Colour | `end_color` | a colour | 1, 1, 1, alpha 1 |
| Shape | `shape` | Linear, Radial | Linear |
| Scatter | `scatter` | 0 to 100 % | 0 % |
| Amount | `amount` | 0 to 100 % | 100 % |

## Noise & Grain

### Fractal Noise (Фрактальный шум)

In projects: `fractal_noise`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Type | `kind` | Basic, Turbulent, Ridged | Basic |
| Invert | `invert` | on, off | off |
| Contrast | `contrast` | 0 to 10000 % | 100 % |
| Brightness | `brightness` | -1000 to 1000 % | 0 % |
| Size | `size` | 1 to 10000 | 100 |
| Stretch | `stretch` | 1 to 10000 % | 100 % |
| Rotation | `rotation` | -360000 to 360000° | 0° |
| Offset | `offset` | a point | 0 %, 0 % of the layer |
| Complexity | `complexity` | 1 to 10 | 6 |
| Detail Strength | `influence` | 0 to 100 % | 60 % |
| Detail Size | `detail` | 10 to 100 % | 50 % |
| Evolution | `evolution` | -360000 to 360000 | 0 |
| Loop, Turns | `cycle` | 0 to 100 | 0 |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Amount | `amount` | 0 to 100 % | 100 % |

## Stylize

### Drop Shadow (Тень)

In projects: `drop_shadow`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0, 0, 0, alpha 1 |
| Opacity | `opacity` | 0 to 100 % | 50 % |
| Direction | `direction` | any angle | 135° |
| Distance | `distance` | 0 to 2000 px | 12 px |
| Softness | `softness` | 0 to 2000 px | 18 px |
| Shadow Only | `only` | on, off | off |

### Glow (Свечение)

In projects: `glow`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Threshold | `threshold` | 0 to 100 % | 60 % |
| Radius | `radius` | 0 to 2000 px | 40 px |
| Intensity | `intensity` | 0 to 1000 % | 100 % |
| Colours | `colors` | Of the Layer, Chosen | Of the Layer |
| Colour | `color` | a colour | 1, 0.72, 0.3, alpha 1 |
| Mode | `mode` | Add, Screen | Add |
| Glow Only | `only` | on, off | off |

## Transitions

### Gradient Wipe (Градиентная шторка)

In projects: `gradient_wipe`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Softness | `softness` | 0 to 100 % | 0 % |
| Bright First | `invert` | on, off | off |
| Map Layer | `map` | a layer of the composition | none |
| Map Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |

### Linear Wipe (Линейная шторка)

In projects: `linear_wipe`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Direction | `angle` | any angle | 90° |
| Feather | `feather` | 0 to 10000 px | 0 px |

### Radial Wipe (Радиальная шторка)

In projects: `radial_wipe`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Start Angle | `start` | any angle | 0° |
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Way | `way` | Clockwise, Counterclockwise, Both Ways | Clockwise |
| Feather | `feather` | 0 to 10000 px | 0 px |

<!-- effects:end -->
