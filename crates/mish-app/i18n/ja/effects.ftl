# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = ブラーとシャープ
effects-category-channel = チャンネル
effects-category-color = カラー
effects-category-control = エクスプレッション制御
effects-category-distort = ディストーション
effects-category-generate = 描画
effects-category-noise = ノイズとグレイン
effects-category-stylize = スタイライズ
effects-category-transition = トランジション

effects-search = エフェクトとプリセットを検索
effects-presets = マイプリセット
effects-apply = 選択したレイヤーに適用
effects-add = エフェクトを追加
effects-on = エフェクトはオンです
effects-reset = リセット
effects-pick-layer = エフェクトをかけるには、画像のあるレイヤーを選択してください
effects-none = エフェクトがありません
effects-none-hint = ここにドラッグするか、プラスで追加してください
effects-no-picture = このレイヤーには変更できる画像がありませんが、エクスプレッション用の制御を追加できます
effects-locked = レイヤーはロックされています
effects-unknown = このバージョンのプログラムにはこのエフェクトがありません。プロジェクトにはそのまま残ります
effects-preset-title = プリセットを保存
effects-preset-replaces = 同じ名前のプリセットを置き換えます
effects-preset-saved = プリセットを保存しました：{ $name }
effects-preset-failed = プリセットを変更できませんでした：{ $why }
effects-delete-preset = プリセットを削除
effects-delete-for-good = 完全に削除
effects-broken-presets = { $n ->
   *[other] { $n } 個のプリセットファイルを読み込めません
}

curve-add = ポイントを追加
curve-point = ポイント { $n }
curve-input = 入力
curve-output = 出力
curve-delete = ポイントを削除
curve-straight = 直線にする

table-choose = ファイルを選択…
table-missing = { $file } が見つからないため、エフェクトは何も変更しません
table-unreadable = { $file } を LUT として読み込めないため、エフェクトは何も変更しません

effect-directional_blur = 方向ブラー
effect-directional_blur-direction = 方向
effect-directional_blur-length = 長さ

effect-gaussian_blur = ガウスブラー
effect-gaussian_blur-radius = 半径
effect-gaussian_blur-directions = 方向
effect-gaussian_blur-directions-both = 水平と垂直
effect-gaussian_blur-directions-across = 水平
effect-gaussian_blur-directions-down = 垂直
effect-gaussian_blur-keep_shape = 輪郭を維持

effect-lens_blur = レンズブラー
effect-lens_blur-radius = 半径
effect-lens_blur-shape = 絞りの形
effect-lens_blur-shape-circle = 円
effect-lens_blur-shape-three = 羽根 3 枚
effect-lens_blur-shape-four = 羽根 4 枚
effect-lens_blur-shape-five = 羽根 5 枚
effect-lens_blur-shape-six = 羽根 6 枚
effect-lens_blur-shape-seven = 羽根 7 枚
effect-lens_blur-shape-eight = 羽根 8 枚
effect-lens_blur-rotation = 回転
effect-lens_blur-roundness = 丸み
effect-lens_blur-highlights = 明部の強さ
effect-lens_blur-threshold = 明部しきい値
effect-map_blur = マップブラー
effect-map_blur-radius = 半径
effect-map_blur-map = マップレイヤー
effect-map_blur-place = マップの配置
effect-map_blur-place-stretched = レイヤーに合わせて伸縮
effect-map_blur-place-in_place = 元の位置
effect-map_blur-invert = 暗部をぼかす

effect-sharpen = シャープ
effect-sharpen-amount = 量
effect-sharpen-radius = 半径
effect-sharpen-threshold = しきい値

effect-spin_blur = 回転ブラー
effect-spin_blur-center = 中心
effect-spin_blur-angle = 角度

effect-zoom_blur = ズームブラー
effect-zoom_blur-center = 中心
effect-zoom_blur-amount = 量

effect-color_balance = カラーバランス
effect-color_balance-shadow_red = 暗部：レッド
effect-color_balance-shadow_green = 暗部：グリーン
effect-color_balance-shadow_blue = 暗部：ブルー
effect-color_balance-middle_red = 中間：レッド
effect-color_balance-middle_green = 中間：グリーン
effect-color_balance-middle_blue = 中間：ブルー
effect-color_balance-light_red = 明部：レッド
effect-color_balance-light_green = 明部：グリーン
effect-color_balance-light_blue = 明部：ブルー
effect-color_balance-keep_light = 輝度を保持

effect-curves = トーンカーブ
effect-curves-all = すべてのカラー
effect-curves-red = レッド
effect-curves-green = グリーン
effect-curves-blue = ブルー
effect-curves-alpha = アルファ

effect-exposure = 露出
effect-exposure-stops = 段数
effect-exposure-offset = オフセット
effect-exposure-gamma = ガンマ

effect-hue_saturation = 色相/彩度
effect-hue_saturation-range = カラー
effect-hue_saturation-range-all = すべて
effect-hue_saturation-range-reds = レッド系
effect-hue_saturation-range-yellows = イエロー系
effect-hue_saturation-range-greens = グリーン系
effect-hue_saturation-range-cyans = シアン系
effect-hue_saturation-range-blues = ブルー系
effect-hue_saturation-range-magentas = マゼンタ系
effect-hue_saturation-hue = 色相
effect-hue_saturation-saturation = 彩度
effect-hue_saturation-lightness = 明度
effect-hue_saturation-colorize = 色彩の統一

effect-levels = レベル補正
effect-levels-channel = チャンネル
effect-levels-channel-all = すべてのカラー
effect-levels-channel-red = レッド
effect-levels-channel-green = グリーン
effect-levels-channel-blue = ブルー
effect-levels-channel-alpha = アルファ
effect-levels-black = 黒入力
effect-levels-white = 白入力
effect-levels-gamma = ガンマ
effect-levels-out_black = 黒出力
effect-levels-out_white = 白出力
effect-levels-clip_black = 黒をクリップ
effect-levels-clip_white = 白をクリップ

effect-lut = LUT を適用
effect-lut-file = ファイル
effect-lut-amount = 量

effect-photo_filter = レンズフィルター
effect-photo_filter-color = カラー
effect-photo_filter-density = 濃度
effect-photo_filter-keep_light = 輝度を保持

effect-tint = 色合い
effect-tint-black = 黒の置き換え先
effect-tint-white = 白の置き換え先
effect-tint-amount = 量

effect-tritone = トライトーン
effect-tritone-shadows = シャドウ
effect-tritone-middle = ミッドトーン
effect-tritone-highlights = ハイライト
effect-tritone-amount = 量

effect-fill = 塗り
effect-fill-color = カラー
effect-fill-amount = 量

effect-four_colors = 4 色グラデーション
effect-four_colors-point_1 = ポイント 1
effect-four_colors-color_1 = 色 1
effect-four_colors-point_2 = ポイント 2
effect-four_colors-color_2 = 色 2
effect-four_colors-point_3 = ポイント 3
effect-four_colors-color_3 = 色 3
effect-four_colors-point_4 = ポイント 4
effect-four_colors-color_4 = 色 4
effect-four_colors-softness = 柔らかさ
effect-four_colors-scatter = 拡散
effect-four_colors-amount = 量

effect-gradient = グラデーション
effect-gradient-start = 開始
effect-gradient-start_color = 開始色
effect-gradient-end = 終了
effect-gradient-end_color = 終了色
effect-gradient-shape = 形状
effect-gradient-shape-linear = 線形グラデーション
effect-gradient-shape-radial = 円形グラデーション
effect-gradient-scatter = 拡散
effect-gradient-amount = 量

effect-drop_shadow = ドロップシャドウ
effect-drop_shadow-color = カラー
effect-drop_shadow-opacity = 不透明度
effect-drop_shadow-direction = 方向
effect-drop_shadow-distance = 距離
effect-drop_shadow-softness = 柔らかさ
effect-drop_shadow-only = シャドウのみ

effect-glow = グロー
effect-glow-threshold = しきい値
effect-glow-radius = 半径
effect-glow-intensity = 強度
effect-glow-colors = カラー
effect-glow-colors-own = レイヤーの色
effect-glow-colors-chosen = 選んだ色
effect-glow-color = カラー
effect-glow-mode = モード
effect-glow-mode-add = 加算
effect-glow-mode-screen = スクリーン
effect-glow-only = グローのみ

effect-mirror = ミラー
effect-mirror-center = 中心
effect-mirror-angle = 角度

effect-offset = オフセット
effect-offset-center = 中心の移動先
effect-offset-original = 元画像の割合

effect-gradient_wipe = グラデーションワイプ
effect-gradient_wipe-completion = 進行度
effect-gradient_wipe-softness = 柔らかさ
effect-gradient_wipe-invert = 明部から
effect-gradient_wipe-map = マップレイヤー
effect-gradient_wipe-place = マップの配置
effect-gradient_wipe-place-stretched = レイヤーに合わせて伸縮
effect-gradient_wipe-place-in_place = 元の位置

effect-linear_wipe = リニアワイプ
effect-linear_wipe-completion = 進行度
effect-linear_wipe-angle = 方向
effect-linear_wipe-feather = 境界のぼかし

effect-radial_wipe = 時計ワイプ
effect-radial_wipe-completion = 進行度
effect-radial_wipe-start = 開始角度
effect-radial_wipe-center = 中心
effect-radial_wipe-way = 回る向き
effect-radial_wipe-way-clockwise = 時計回り
effect-radial_wipe-way-counterclockwise = 反時計回り
effect-radial_wipe-way-both = 両方向
effect-radial_wipe-feather = 境界のぼかし

effect-motion_tile = タイル
effect-motion_tile-center = タイルの中心
effect-motion_tile-tile_width = タイルの幅
effect-motion_tile-tile_height = タイルの高さ
effect-motion_tile-output_width = 出力の幅
effect-motion_tile-output_height = 出力の高さ
effect-motion_tile-mirror = 端をミラー
effect-motion_tile-phase = 位相
effect-motion_tile-rows = 行をずらす

effect-transform = トランスフォーム
effect-transform-anchor = アンカーポイント
effect-transform-position = 位置
effect-transform-uniform = 縦横比を固定
effect-transform-scale = スケール
effect-transform-scale_width = 幅のスケール
effect-transform-skew = 歪曲
effect-transform-skew_axis = 歪曲軸
effect-transform-rotation = 回転
effect-transform-opacity = 不透明度

effect-fractal_noise = フラクタルノイズ
effect-fractal_noise-kind = 種類
effect-fractal_noise-kind-basic = 基本
effect-fractal_noise-kind-turbulent = 乱流
effect-fractal_noise-kind-ridged = 尾根
effect-fractal_noise-invert = 反転
effect-fractal_noise-contrast = コントラスト
effect-fractal_noise-brightness = 明るさ
effect-fractal_noise-size = サイズ
effect-fractal_noise-stretch = 伸縮
effect-fractal_noise-rotation = 回転
effect-fractal_noise-offset = オフセット
effect-fractal_noise-complexity = 複雑度
effect-fractal_noise-influence = 細部の強さ
effect-fractal_noise-detail = 細部のサイズ
effect-fractal_noise-evolution = 展開
effect-fractal_noise-cycle = ループ（回転）
effect-fractal_noise-seed = ランダムシード
effect-fractal_noise-amount = 量

effects-no-layer = なし
effects-this-layer = このレイヤー
effects-is-on = オン
effects-off = オフ
effects-names-hint = 1 行に 1 つ

effect-angle_control = 角度制御
effect-angle_control-angle = 角度

effect-checkbox_control = チェックボックス制御
effect-checkbox_control-checkbox = チェックボックス

effect-color_control = カラー制御
effect-color_control-color = カラー

effect-dropdown_menu_control = メニュー制御
effect-dropdown_menu_control-menu = メニュー
effect-dropdown_menu_control-items = 項目

effect-layer_control = レイヤー制御
effect-layer_control-layer = レイヤー

effect-point_control = ポイント制御
effect-point_control-point = ポイント

effect-slider_control = スライダー制御
effect-slider_control-slider = スライダー
