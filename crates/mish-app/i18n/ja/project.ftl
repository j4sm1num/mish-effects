# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = { $name } への変更を保存しますか？
unsaved-body = 保存しないと、変更は失われます。
unsaved-save = 保存
unsaved-discard = 保存しない

copy-name = { $name }（コピー）

in-use-title = { $name } は別のウィンドウで開いています
in-use-body = 2 つのウィンドウが互いの作業を上書きしてしまいます。最後に保存した状態のコピーを開けます。プロジェクト自体はそのままです。
in-use-copy = コピーを開く

unsaved-found-title = 一度も保存されていないプロジェクト
unsaved-found-body = これらのプロジェクトを保存する前にプログラムが終了しました。作業内容はすべてここにあります。
unsaved-found-open = 開く
unsaved-found-delete = 削除
unsaved-found-sure = 完全に削除しますか？
unsaved-found-later = 後で

versions-title = 以前のバージョン
versions-body = バージョンはコピーとして開き、プロジェクトはそのままです。コピーは好きな場所に保存できます。
versions-none = まだありません。保存するたびと作業中に 1 つずつ保管されます。
versions-open = コピーを開く

comp-title-new = 新規コンポジション
comp-title-edit = コンポジション設定
comp-name = 名前
comp-size = サイズ
comp-width = 幅
comp-height = 高さ
comp-rate = フレームレート
comp-duration = 長さ
comp-frames = { $n } フレーム
comp-background = 背景
comp-start = 最初のフレーム
comp-start-hint = 時:分:秒:フレーム
comp-blur = モーションブラー
comp-blur-on = オンになっているレイヤーをぼかす
comp-blur-angle = シャッター角度
comp-blur-phase = シャッターフェーズ
comp-blur-samples = サンプル数

project-settings-title = プロジェクト設定
project-depth = 色深度
project-depth-8 = 8 ビット
project-depth-16 = 16 ビット
project-depth-32 = 32 ビット
project-depth-8-note = 高速で、ほとんどの作業に十分です。
project-depth-8-managed = リニアライトには粗すぎます。暗いグラデーションに段差が出ます。16 ビットをお勧めします。
project-depth-16-note = グラデーションやグローが滑らかになります。メモリを 2 倍使います。
project-depth-32-note = 白より明るい部分も保たれます。メモリを 4 倍使います。
project-colour = カラーマネジメント
project-colour-manage = カラーを管理する (ACES 2.0)
project-colour-space = 作業カラースペース
project-colour-on-note = 各ファイルは自身のカラースペースからここへ、最後に画面のカラースペースへ変換されます。オンとオフを切り替えると、レイヤーの色も変換されます。
project-colour-off-note = 色はファイルのまま表示されます。
project-mixing = 合成
project-mixing-linear = リニアライトで色を合成する
project-mixing-note = 透明度、グロー、ブラーが光のように混ざります。これを使わずに作ったコンポジションは見た目が変わります。
project-mixing-managed = カラーマネジメント中は常にこうなります。
comp-default-name = コンポジション { $n }

project-open-comp = 開く
project-add-to-comp = コンポジションに追加
project-comp-from-footage = フッテージから新規コンポジション
project-rename = 名前を変更
project-add = プロジェクトに追加
project-search = 検索
project-search-clear = 検索を消去
project-nothing-found = 見つかりません
project-folder-name = 新規フォルダー
project-sequences-title = 番号付きの画像
project-sequences-body = { $n ->
        [1] これらの画像は 1 本のビデオのフレームのようです。
       *[other] これらの画像は { $n } 本のビデオのフレームのようです。
    }
project-sequences-more = ほか { $n } 件
project-sequences-join = { $n ->
       *[other] シーケンスとして読み込む
    }
project-sequences-separate = 個別の画像として
project-delete-title = { $n } 項目を削除しますか？
project-delete-body = 削除するものを表示している { $n } 個のレイヤーも削除されます。取り消すとすべて元に戻ります。
project-delete-all = すべて削除

project-missing = { $n } 個のファイルが見つかりません
project-missing-find = 検索…
project-fonts-missing = { $n } 個のフォントが見つかりません
project-fonts-show = 表示
project-file-missing = 見つかりません
project-proxy = プロキシ
project-proxy-off = 元のファイルを使用

footage-title = フッテージ設定
footage-many = { $n } 個のファイル
footage-many-hint = ここで変更した項目だけがすべてに適用されます
footage-rate-file = ファイルから（{ $rate }）
footage-rate-set = 指定
footage-loops = 再生回数
footage-alpha = 透明度
footage-alpha-straight = ストレート
footage-alpha-premultiplied = 合成チャンネル
footage-alpha-ignore = 無視
footage-fields = インターレースビデオ
footage-fields-off = いいえ
footage-fields-upper = 上位フィールドから
footage-fields-lower = 下位フィールドから
footage-pixels = ピクセルの形
footage-pixels-square = 正方形
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC ワイド
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL ワイド
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = アナモルフィック
footage-colour = カラースペース
footage-colour-project = プロジェクトと同じ
footage-proxy = プロキシ
footage-proxy-none = 作業用の軽いコピーです。未選択
footage-proxy-choose = 選択…
footage-proxy-remove = 削除
