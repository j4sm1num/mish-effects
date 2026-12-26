# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = 模糊和锐化
effects-category-channel = 通道
effects-category-color = 颜色
effects-category-control = 表达式控制
effects-category-distort = 扭曲
effects-category-generate = 生成
effects-category-noise = 杂色和颗粒
effects-category-stylize = 风格化
effects-category-transition = 过渡

effects-search = 查找效果和预设
effects-presets = 我的预设
effects-apply = 应用到所选图层
effects-add = 添加效果
effects-on = 效果已启用
effects-reset = 重置
effects-pick-layer = 请选择带有画面的图层以添加效果
effects-none = 没有效果
effects-none-hint = 将效果拖到这里，或用加号添加
effects-no-picture = 此图层没有可更改的画面，但可以添加用于表达式的控制
effects-locked = 图层已锁定
effects-unknown = 此版本的程序没有这个效果。它会原样保留在项目中
effects-preset-title = 保存预设
effects-preset-replaces = 将替换同名的预设
effects-preset-saved = 预设已保存：{ $name }
effects-preset-failed = 无法更改预设：{ $why }
effects-delete-preset = 删除预设
effects-delete-for-good = 永久删除
effects-broken-presets = { $n ->
   *[other] 有 { $n } 个预设文件无法读取
}

curve-add = 添加点
curve-point = 点 { $n }
curve-input = 输入
curve-output = 输出
curve-delete = 删除点
curve-straight = 拉直

table-choose = 选择文件…
table-missing = 找不到 { $file }，效果不起作用
table-unreadable = 无法将 { $file } 作为 LUT 读取，效果不起作用

effect-directional_blur = 方向模糊
effect-directional_blur-direction = 方向
effect-directional_blur-length = 长度

effect-gaussian_blur = 高斯模糊
effect-gaussian_blur-radius = 半径
effect-gaussian_blur-directions = 方向
effect-gaussian_blur-directions-both = 水平和垂直
effect-gaussian_blur-directions-across = 水平
effect-gaussian_blur-directions-down = 垂直
effect-gaussian_blur-keep_shape = 保持轮廓

effect-lens_blur = 镜头模糊
effect-lens_blur-radius = 半径
effect-lens_blur-shape = 光圈形状
effect-lens_blur-shape-circle = 圆形
effect-lens_blur-shape-three = 3 叶片
effect-lens_blur-shape-four = 4 叶片
effect-lens_blur-shape-five = 5 叶片
effect-lens_blur-shape-six = 6 叶片
effect-lens_blur-shape-seven = 7 叶片
effect-lens_blur-shape-eight = 8 叶片
effect-lens_blur-rotation = 旋转
effect-lens_blur-roundness = 圆度
effect-lens_blur-highlights = 高光增益
effect-lens_blur-threshold = 高光阈值
effect-map_blur = 贴图模糊
effect-map_blur-radius = 半径
effect-map_blur-map = 贴图图层
effect-map_blur-place = 贴图位置
effect-map_blur-place-stretched = 拉伸至图层
effect-map_blur-place-in_place = 原位
effect-map_blur-invert = 模糊暗部

effect-sharpen = 锐化
effect-sharpen-amount = 数量
effect-sharpen-radius = 半径
effect-sharpen-threshold = 阈值

effect-spin_blur = 旋转模糊
effect-spin_blur-center = 中心
effect-spin_blur-angle = 角度

effect-zoom_blur = 缩放模糊
effect-zoom_blur-center = 中心
effect-zoom_blur-amount = 数量

effect-color_balance = 色彩平衡
effect-color_balance-shadow_red = 阴影：红色
effect-color_balance-shadow_green = 阴影：绿色
effect-color_balance-shadow_blue = 阴影：蓝色
effect-color_balance-middle_red = 中间调：红色
effect-color_balance-middle_green = 中间调：绿色
effect-color_balance-middle_blue = 中间调：蓝色
effect-color_balance-light_red = 高光：红色
effect-color_balance-light_green = 高光：绿色
effect-color_balance-light_blue = 高光：蓝色
effect-color_balance-keep_light = 保持明度

effect-curves = 曲线
effect-curves-all = 所有颜色
effect-curves-red = 红色
effect-curves-green = 绿色
effect-curves-blue = 蓝色
effect-curves-alpha = Alpha

effect-exposure = 曝光度
effect-exposure-stops = 档数
effect-exposure-offset = 偏移
effect-exposure-gamma = 灰度系数

effect-hue_saturation = 色相/饱和度
effect-hue_saturation-range = 颜色
effect-hue_saturation-range-all = 全部
effect-hue_saturation-range-reds = 红色
effect-hue_saturation-range-yellows = 黄色
effect-hue_saturation-range-greens = 绿色
effect-hue_saturation-range-cyans = 青色
effect-hue_saturation-range-blues = 蓝色
effect-hue_saturation-range-magentas = 洋红
effect-hue_saturation-hue = 色相
effect-hue_saturation-saturation = 饱和度
effect-hue_saturation-lightness = 明度
effect-hue_saturation-colorize = 着色

effect-levels = 色阶
effect-levels-channel = 通道
effect-levels-channel-all = 所有颜色
effect-levels-channel-red = 红色
effect-levels-channel-green = 绿色
effect-levels-channel-blue = 蓝色
effect-levels-channel-alpha = Alpha
effect-levels-black = 输入黑色
effect-levels-white = 输入白色
effect-levels-gamma = 灰度系数
effect-levels-out_black = 输出黑色
effect-levels-out_white = 输出白色
effect-levels-clip_black = 剪切黑色
effect-levels-clip_white = 剪切白色

effect-lut = 应用 LUT
effect-lut-file = 文件
effect-lut-amount = 数量

effect-photo_filter = 照片滤镜
effect-photo_filter-color = 颜色
effect-photo_filter-density = 密度
effect-photo_filter-keep_light = 保持明度

effect-tint = 色调
effect-tint-black = 将黑色映射到
effect-tint-white = 将白色映射到
effect-tint-amount = 数量

effect-tritone = 三色调
effect-tritone-shadows = 阴影
effect-tritone-middle = 中间调
effect-tritone-highlights = 高光
effect-tritone-amount = 数量

effect-fill = 填充
effect-fill-color = 颜色
effect-fill-amount = 数量

effect-four_colors = 四色渐变
effect-four_colors-point_1 = 点 1
effect-four_colors-color_1 = 颜色 1
effect-four_colors-point_2 = 点 2
effect-four_colors-color_2 = 颜色 2
effect-four_colors-point_3 = 点 3
effect-four_colors-color_3 = 颜色 3
effect-four_colors-point_4 = 点 4
effect-four_colors-color_4 = 颜色 4
effect-four_colors-softness = 柔和度
effect-four_colors-scatter = 散布
effect-four_colors-amount = 数量

effect-gradient = 渐变
effect-gradient-start = 开始
effect-gradient-start_color = 起始颜色
effect-gradient-end = 结束
effect-gradient-end_color = 结束颜色
effect-gradient-shape = 形状
effect-gradient-shape-linear = 线性渐变
effect-gradient-shape-radial = 径向渐变
effect-gradient-scatter = 散布
effect-gradient-amount = 数量

effect-drop_shadow = 投影
effect-drop_shadow-color = 颜色
effect-drop_shadow-opacity = 不透明度
effect-drop_shadow-direction = 方向
effect-drop_shadow-distance = 距离
effect-drop_shadow-softness = 柔和度
effect-drop_shadow-only = 仅阴影

effect-glow = 发光
effect-glow-threshold = 阈值
effect-glow-radius = 半径
effect-glow-intensity = 强度
effect-glow-colors = 颜色
effect-glow-colors-own = 图层自身
effect-glow-colors-chosen = 自选
effect-glow-color = 颜色
effect-glow-mode = 模式
effect-glow-mode-add = 相加
effect-glow-mode-screen = 屏幕
effect-glow-only = 仅发光

effect-mirror = 镜像
effect-mirror-center = 中心
effect-mirror-angle = 角度

effect-offset = 偏移
effect-offset-center = 中心移至
effect-offset-original = 与原图混合

effect-gradient_wipe = 渐变擦除
effect-gradient_wipe-completion = 完成度
effect-gradient_wipe-softness = 柔和度
effect-gradient_wipe-invert = 先亮部
effect-gradient_wipe-map = 贴图图层
effect-gradient_wipe-place = 贴图位置
effect-gradient_wipe-place-stretched = 拉伸至图层
effect-gradient_wipe-place-in_place = 原位

effect-linear_wipe = 线性擦除
effect-linear_wipe-completion = 完成度
effect-linear_wipe-angle = 方向
effect-linear_wipe-feather = 羽化

effect-radial_wipe = 径向擦除
effect-radial_wipe-completion = 完成度
effect-radial_wipe-start = 起始角度
effect-radial_wipe-center = 中心
effect-radial_wipe-way = 旋转方向
effect-radial_wipe-way-clockwise = 顺时针
effect-radial_wipe-way-counterclockwise = 逆时针
effect-radial_wipe-way-both = 双向
effect-radial_wipe-feather = 羽化

effect-motion_tile = 平铺
effect-motion_tile-center = 图块中心
effect-motion_tile-tile_width = 图块宽度
effect-motion_tile-tile_height = 图块高度
effect-motion_tile-output_width = 输出宽度
effect-motion_tile-output_height = 输出高度
effect-motion_tile-mirror = 镜像边缘
effect-motion_tile-phase = 相位
effect-motion_tile-rows = 错开行

effect-transform = 变换
effect-transform-anchor = 锚点
effect-transform-position = 位置
effect-transform-uniform = 等比缩放
effect-transform-scale = 缩放
effect-transform-scale_width = 缩放宽度
effect-transform-skew = 倾斜
effect-transform-skew_axis = 倾斜轴
effect-transform-rotation = 旋转
effect-transform-opacity = 不透明度

effect-fractal_noise = 分形杂色
effect-fractal_noise-kind = 类型
effect-fractal_noise-kind-basic = 基本
effect-fractal_noise-kind-turbulent = 湍流
effect-fractal_noise-kind-ridged = 山脊
effect-fractal_noise-invert = 反转
effect-fractal_noise-contrast = 对比度
effect-fractal_noise-brightness = 亮度
effect-fractal_noise-size = 大小
effect-fractal_noise-stretch = 拉伸
effect-fractal_noise-rotation = 旋转
effect-fractal_noise-offset = 偏移
effect-fractal_noise-complexity = 复杂度
effect-fractal_noise-influence = 细节强度
effect-fractal_noise-detail = 细节大小
effect-fractal_noise-evolution = 演化
effect-fractal_noise-cycle = 循环（圈数）
effect-fractal_noise-seed = 随机种子
effect-fractal_noise-amount = 数量

effects-no-layer = 无
effects-this-layer = 此图层
effects-is-on = 开
effects-off = 关
effects-names-hint = 每行一个

effect-angle_control = 角度控制
effect-angle_control-angle = 角度

effect-checkbox_control = 复选框控制
effect-checkbox_control-checkbox = 复选框

effect-color_control = 颜色控制
effect-color_control-color = 颜色

effect-dropdown_menu_control = 菜单控制
effect-dropdown_menu_control-menu = 菜单
effect-dropdown_menu_control-items = 项目

effect-layer_control = 图层控制
effect-layer_control-layer = 图层

effect-point_control = 点控制
effect-point_control-point = 点

effect-slider_control = 滑块控制
effect-slider_control-slider = 滑块
