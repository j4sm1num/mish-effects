# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = 名称未設定

menu-file = ファイル
menu-edit = 編集
menu-tools = ツール
menu-comp = コンポジション
menu-layer = レイヤー
menu-switches = スイッチ
menu-layer-time = 時間
menu-anim = アニメーション
menu-view = 表示
menu-time = 時間
menu-window = ウィンドウ
menu-workspace = ワークスペース
menu-help = ヘルプ

a11y-stopwatch = { $name } をアニメート
a11y-expression = { $name } のエクスプレッション
a11y-expression-value = { $name }（エクスプレッションの値）：{ $value }
a11y-rename = { $name } の新しい名前
a11y-layer-control = { $what }: { $name }
a11y-marker = フレーム { $frame } のマーカー
a11y-expand = { $name } のプロパティを表示
a11y-keyframe = { $name } のキーフレーム、フレーム { $frame }
a11y-handle-in = { $name } の入力ハンドル、フレーム { $frame }
a11y-handle-out = { $name } の出力ハンドル、フレーム { $frame }
a11y-resize = { $name } のサイズを変更（{ $where }）
a11y-resize-box = { $name } のテキストボックス（{ $where }）
a11y-write-text = ビューアーのテキスト
a11y-rotate = { $name } を回転（{ $where }）
a11y-path-key = { $name } のパスのキーフレーム、フレーム { $frame }
a11y-tangent-in = { $name } の入力接線、フレーム { $frame }
a11y-tangent-out = { $name } の出力接線、フレーム { $frame }
a11y-vertex = { $name } の頂点 { $n }
a11y-vertex-in = { $name } の頂点 { $n } の入力接線
a11y-vertex-soft = { $name } の頂点 { $n } の柔らかさ
a11y-vertex-out = { $name } の頂点 { $n } の出力接線

tip-unsaved = 未保存の変更

status-recovered = ジャーナルから未保存の変更を { $n } 件復元しました{ $skipped ->
        [0] {""}
       *[other] （{ $skipped } 件は適用できませんでした）
    }
status-undone = 取り消しました：{ $what }
status-redone = やり直しました：{ $what }
status-saved = { $path } を保存しました
status-save-failed = 保存できませんでした：{ $why }
status-saving = { $path } を保存中…
status-save-in-use = 保存されていません：{ $path } は別のウィンドウで開いています
status-journal-failed = クラッシュジャーナルを利用できません：{ $why }
status-software-gpu = ソフトウェアレンダリング、GPU が見つかりません · { $adapter }
status-no-gpu = GPU レンダラーがありません
status-no-sound = 音声なしで再生中：{ $why }
status-no-media = フッテージを表示できません：メディアヘルパーがありません
status-version = v{ $version }  pre-alpha
status-opening = { $path } を開いています…
status-new-shape-layer = 新規シェイプレイヤー：画像の横のツールで描くか、タイムラインでシェイプを追加してください
status-open-failed = { $path } を開けませんでした：{ $why }
status-nothing-to-paste = これらのキーフレームは合いません：同じプロパティを持つ、ロックされていないレイヤーを選択してください
status-all-locked = 変更はありません：選択したレイヤーはロックされています
status-nothing-to-split = 現在のフレームをまたぐレイヤーを選択してから分割してください
status-baking = キーフレームを計算中…
status-bake-changed = その間にプロジェクトが変更されたため、キーフレームは作成されませんでした：もう一度お試しください
status-bake-failed = キーフレームを作成できませんでした：{ $why }
status-looking = 読み込むファイルを探しています…
status-nothing-to-import = 読み込むものがありません：ビデオ、画像、オーディオのファイルが見つかりません
status-items-deleted = { $n } 項目を削除しました。取り消すと元に戻ります
status-importing = { $n } 個のファイルを読み取り中…
status-imported = { $n } 個のファイルを読み込みました
status-import-failed = { $n } 個のファイルを読み込めませんでした：{ $why }

drop-hint = ドロップして読み込むか、プロジェクトを開きます

button-close = 閉じる
button-cancel = キャンセル
button-ok = OK
button-save = 保存
button-replace = 置き換え

size-kb = { $n } KB

ago-now = たった今
ago-minutes = { $n } 分前
ago-hours = { $n } 時間前
ago-days = { $n } 日前

dialog-open-title = プロジェクトを開く
dialog-save-title = プロジェクトを保存
dialog-import-title = ファイルを読み込む
dialog-import-folder-title = フォルダーを読み込む
dialog-export-title = コンポジションを書き出す
dialog-filter-project = MISH プロジェクト
dialog-filter-media = ビデオ、画像、オーディオのファイル
dialog-filter-all = すべてのファイル

unit-seconds = {" "}秒

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = 正方形
size-vertical = 縦長 9:16
size-4-5 = ポートレート 4:5
size-custom = カスタム

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = ファイルを選択
dialog-find-title = 見つからないファイルを探す場所
dialog-table-title = LUT を選択
dialog-filter-table = LUT ファイル
dialog-collect-title = プロジェクトのフォルダーを置く場所

status-replaced = ファイルを置き換えました
status-finding = 見つからないファイルを探しています…
status-found = 見つからない { $all } 個のファイルのうち { $n } 個を発見しました
status-collecting = ファイルをコピー中：{ $percent } %
status-collected = { $n } 個のファイルをコピーしました、{ $size }：{ $path }
status-collect-missing = { $n } 個のファイルが見つかりませんでした
status-collect-stopped = コピーを停止し、新しいフォルダーを削除しました
status-collect-failed = プロジェクトを収集できませんでした：{ $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = ファイルまたはフォルダーが見つかりません
why-denied = アクセスが許可されていません
why-disk-full = ディスクの空き容量がありません
why-read-only = ディスクは読み取り専用です
why-damaged = MISH プロジェクトではないか、ファイルが壊れています ({ $detail })
why-newer = より新しいバージョンの MISH Effects で保存されています
why-too-large = ファイルが大きすぎます
why-no-device = 音声の出力デバイスがありません
why-device-rate = 音声デバイスの { $rate } Hz には対応していません
why-helper-missing = メディアを読み込む部分が見つかりません。プログラムを再インストールしてください
why-helper-other = メディアを読み込む部分のバージョンが異なります。プログラムを再インストールしてください
why-helper-stopped = メディアの読み込みが予期せず停止しました
why-file-crashes = このファイルでデコーダーが異常終了するため、スキップしました
why-too-slow = 読み込みに { $secs } 秒以上かかりました
why-unsupported = 対応していない形式か、ファイルが壊れています
why-picture-too-large = { $w } × { $h } はグラフィックカードで描画できる大きさを超えています
why-too-deep = コンポジションの入れ子が深すぎます
why-too-many-layers = フレーム内のレイヤーが多すぎます
status-no-letters = シェイプにできる文字がありません
text-shapes-name = { $name }のアウトライン
