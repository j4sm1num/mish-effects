# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } fps

layers-count = { $n } レイヤー

timeline-layer-name = レイヤー名
timeline-type = 種類
timeline-search = レイヤーとプロパティを検索
timeline-split-how = 現在のフレームをまたぐレイヤーを選択してください
timeline-snap-on = スナップ オン（主キーを押すと自由にドラッグ）
timeline-snap-off = スナップ オフ（主キーを押すとスナップ）
timeline-waveform = 波形
timeline-work-area = ワークエリア：ドラッグしてプレビューとレンダリングの範囲を決めます
timeline-keyframes = { $n } 個のキーフレーム
timeline-hide-shy = シャイレイヤーをリストから隠す
timeline-motion-blur = モーションブラー（オンになっているレイヤー）
timeline-show-switches = レイヤースイッチを表示
timeline-show-modes = 描画モード、マット、親を表示
timeline-show-times = 各レイヤーの描画時間を表示
profile-ms = { $n } ミリ秒
profile-cpu = 準備（デコード、テキスト、パス）：{ $time }
profile-gpu = 描画：{ $time }
profile-total = 全レイヤー、キャッシュなし：{ $time }
profile-error = 計測できません：{ $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = アニメート：ここにキーフレームを追加、またはすべて削除
timeline-graph-on = グラフエディターを表示
timeline-graph-off = レイヤーバーを表示

graph-value = 値
graph-speed = 速度
graph-fit = 全体表示
graph-fit-tip = 選択したキーフレーム、またはすべてを表示範囲に収める
graph-auto-height = 高さを自動調整
graph-auto-height-tip = すべてのカーブを表示範囲に保つ（スクロールで値を移動、Alt を押すと拡大縮小）
graph-empty = カーブを見るには、プロパティか、キーフレームのあるレイヤーを選択してください

null-default-name = ヌル { $n }

adjustment-default-name = 調整レイヤー { $n }

solid-default-name = 平面 { $n }
shape-default-name = シェイプレイヤー { $n }
shape-numbered = { $name } { $n }
shape-group = グループ
shape-rectangle = 長方形
shape-ellipse = 楕円形
shape-polygon = 多角形
shape-star = スター
shape-path = パス
shape-fill = 塗り
shape-stroke = 線
shape-visible = 表示
shape-corners = 形
shape-paint = ペイント
shape-paint-color = カラー
shape-paint-linear = 線形グラデーション
shape-paint-radial = 円形グラデーション
shape-rule = 重なり
shape-rule-non-zero = 塗る
shape-rule-even-odd = 1 つおきに塗る
shape-cap = 線端
shape-cap-butt = バット
shape-cap-round = 丸型
shape-cap-square = 突出
shape-join = 角
shape-join-miter = マイター
shape-join-round = ラウンド
shape-join-bevel = ベベル
shape-width = 幅
shape-width-even = 均一
shape-width-taper = テーパー
shape-width-wave = 波
shape-width-both = テーパーと波
shape-trim = パスのトリミング
shape-trim-order = パス
shape-trim-each = 個別に
shape-trim-row = 順番に
shape-repeat = リピーター
shape-copies = コピーの位置
shape-copies-below = 元の下
shape-copies-above = 元の上
shape-merge = パスを結合
shape-merge-mode = 結果
shape-merge-add = 追加
shape-merge-subtract = 最初から残りを型抜き
shape-merge-intersect = すべてが重なる部分
shape-merge-exclude = 重ならない部分
shape-merge-merge = そのまままとめる
shape-offset = パスのオフセット
shape-round-corners = 角を丸くする
shape-zig-zag = ジグザグ
shape-new-points = 新しい点
shape-new-corner = 角
shape-new-smooth = 滑らか
shape-pucker = パンク・膨張
shape-twist = 旋回
shape-wiggle-path = パスのウィグル
shape-wiggle-transform = トランスフォームのウィグル

mask-name = マスク
mask-new = 新規マスク
mask-mode = マスクモード
mask-inverted = 反転
mask-none = なし
mask-add = 加算
mask-subtract = 減算
mask-intersect = 交差
mask-lighten = 比較（明）
mask-darken = 比較（暗）
mask-difference = 差

part-rename = 名前を変更
part-up = 上へ
part-down = 下へ
part-top = 最前面へ
part-bottom = 最背面へ
part-add = 追加
part-closed = 閉じたパス
part-corner = 角
part-smooth = 滑らか
part-delete-vertices = 頂点を削除

layer-solid = 平面
layer-footage = フッテージ
layer-comp = コンポジション
layer-null = ヌル
layer-shape = シェイプ
layer-text = テキスト
layer-camera = カメラ
layer-light = ライト
layer-model = 3D モデル

switch-video = ビデオ
switch-sound = 音声
switch-solo = ソロ：ソロのレイヤーだけを表示し、鳴らします
switch-shy = シャイ：上のボタンで、このレイヤーをリストから隠します
switch-collapse = 折りたたみ：中のレイヤーは画質を保ち、外のレイヤーと合成されます
switch-motion-blur = モーションブラー
switch-adjustment = 調整レイヤー：下を覆わずに変化させます
switch-guide = ガイドレイヤー：ここでは見え、書き出しには含まれません
switch-lock = ロック

stretch-title = 時間伸縮
stretch-factor = 伸縮比率
stretch-length = 長さ { $n } 秒
stretch-hold = 固定する位置
stretch-hold-start = レイヤーの開始
stretch-hold-now = 現在のフレーム
stretch-hold-end = レイヤーの終了
stretch-ok = 伸縮

precompose-default-name = プリコンポ { $n }
precompose-title = プリコンポーズ
precompose-what = 新規コンポジションに入れるもの
precompose-layers = レイヤーとすべての設定
precompose-layers-hint = キーフレーム、モード、マットも移ります。新規コンポジションのサイズと長さは、このコンポジションと同じです。
precompose-source = ソースのみ
precompose-source-hint = 1 つのレイヤー用：キーフレームと設定はここに残ります。新規コンポジションのサイズと長さは、ソースと同じです。
precompose-open = 新規コンポジションを開く
precompose-ok = プリコンポーズ

marker-comment = コメント
marker-length = 長さ
marker-delete = マーカーを削除

column-none = なし
column-blend = 描画モード
column-matte = トラックマット
column-parent = 親
column-source = ソースを置き換え

source-none = 選べるフッテージやコンポジションがありません

column-label = ラベル

blend-preserve = 下の透明部分を保持
blend-preserve-tip = 下のレイヤーが不透明な部分だけに表示されます

matte-alpha = アルファ
matte-luma = ルミナンス
matte-inverted = 反転
matte-alpha-inverted = アルファ、反転
matte-luma-inverted = ルミナンス、反転

label-none = ラベルなし
label-red = レッド
label-orange = オレンジ
label-yellow = イエロー
label-green = グリーン
label-teal = ティール
label-blue = ブルー
label-purple = パープル
label-pink = ピンク
label-select = このラベルのレイヤーを選択

blend-normal = 通常
blend-dissolve = ディゾルブ
blend-dancing-dissolve = ダイナミックディゾルブ
blend-darken = 比較（暗）
blend-multiply = 乗算
blend-color-burn = 焼き込みカラー
blend-classic-color-burn = 焼き込みカラー（クラシック）
blend-linear-burn = 焼き込みリニア
blend-darker-color = カラー比較（暗）
blend-add = 加算
blend-lighten = 比較（明）
blend-screen = スクリーン
blend-color-dodge = 覆い焼きカラー
blend-classic-color-dodge = 覆い焼きカラー（クラシック）
blend-linear-dodge = 覆い焼きリニア
blend-lighter-color = カラー比較（明）
blend-overlay = オーバーレイ
blend-soft-light = ソフトライト
blend-hard-light = ハードライト
blend-linear-light = リニアライト
blend-vivid-light = ビビッドライト
blend-pin-light = ピンライト
blend-hard-mix = ハードミックス
blend-difference = 差
blend-classic-difference = 差（クラシック）
blend-exclusion = 除外
blend-subtract = 減算
blend-divide = 除算
blend-hue = 色相
blend-saturation = 彩度
blend-color = カラー
blend-luminosity = 輝度
blend-stencil-alpha = ステンシルアルファ
blend-stencil-luma = ステンシルルミナンス
blend-silhouette-alpha = シルエットアルファ
blend-silhouette-luma = シルエットルミナンス
blend-alpha-add = アルファ追加
blend-luminescent-premul = ルミナンスキープリマルチプライ
