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
comp-blur-samples = 最小サンプル数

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
drawing-shape = シェイプ
drawing-clip = クリップ
drawing-picture = 画像
drawing-pattern = パターン
drawing-parts = パーツ
drawing-not-footage = このファイルはレイヤーを持つコンポジションになるため、フッテージの代わりにはできません。読み込んでください
drawing-missed-title = 引き継がれなかったものがあります
drawing-missed-body = ここのレイヤーは、ファイルにあるすべてを保持できるわけではありません。残りはコンポジションに入っています。
drawing-missed-times = { $n } 回。
drawing-missed-at = 最初は「{ $name }」。
drawing-left-text = テキストはアウトラインとして読み込まれました。テキストレイヤーでは配置が変わってしまうためです
drawing-left-font = このコンピューターにないフォントがあり、そのテキストは別のフォントのアウトラインになりました
drawing-left-picture = ファイル内にない画像や読み取れない画像は省かれました
drawing-left-pattern = 部品が多すぎるパターンで塗られた部分は省かれました
drawing-left-mask = 保持できないマスクがあったため、隠されていた部分が見えています
drawing-left-filter = ここのエフェクトで再現できないフィルターは省かれました
drawing-left-light = ファイルでは光として混ざる色が、ここでは通常の方法で混ざるため、少し異なります
drawing-left-group-opacity = 透明なグループは複数のレイヤーになり、それぞれが個別に透明になっています
drawing-left-group-blend = 描画モードのあるグループは複数のレイヤーになり、それぞれが個別に合成されます
drawing-left-isolation = グループ内だけで合成されていたものが、グループの下にあるものとも合成されるようになりました
drawing-left-focal-point = 光の位置が中心からずれた円形グラデーションは、中心から始まるようになりました
drawing-left-spread = 繰り返すグラデーションは、最後の色のまま続くようになりました
drawing-left-stretched-line = 線の楕円形グラデーションは円形になりました
drawing-left-dashes = 長さの異なる線分は、最初の線分と最初の間隔だけが繰り返されます
drawing-left-clip = クリップを保持できなかったため、切り取られていた部分が見えています
drawing-left-pages = 最初のページだけを取り込みました
drawing-left-shading = ここのシェイプにない種類のグラデーションは画像として取り込まれました
drawing-left-knockout = グループ内で下のものを切り抜いていた部分は、その上に重なっています
drawing-left-adjustment = 下のレイヤーの色を変えるレイヤーは省かれました
drawing-left-style = 影や境界線などのレイヤースタイルは省かれました
drawing-left-range = 暗い部分や明るい部分の上だけに見えていたものが、どこでも見えるようになりました
drawing-left-through = 下にあるものと中のレイヤーが混ざるグループは、全体として合成されるようになりました
drawing-left-inside = レイヤーの塗りが薄くされていますが、その描画モードではここでの見え方が異なります
drawing-left-lettering = テキストは画像として読み込まれました。テキストレイヤーでは組み方が変わるためです
drawing-left-typeface = フォントがこのコンピューターにないため、そのテキストは画像として読み込まれました
drawing-left-painted = 複数の色を持つシェイプや塗りは画像として読み込まれました
drawing-left-unpainted = ファイルにピクセルがない塗りは省かれました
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
footage-sounds = 音声トラック
footage-sound-track = トラック { $n }
footage-sound-mono = モノラル
footage-sound-stereo = ステレオ
footage-sound-channels = { $n } チャンネル
footage-sound-unreadable = 読み取れません
footage-sounds-heard = 再生する音声トラック：{ $all } 個中 { $n } 個
footage-layer = ファイルのレイヤー
footage-layer-usual = 通常の画像
footage-alpha = 透明度
footage-alpha-straight = ストレート
footage-alpha-premultiplied = 合成チャンネル
footage-alpha-ignore = 無視
footage-fields = インターレースビデオ
footage-fields-off = いいえ
footage-fields-upper = 上位フィールドから
footage-fields-lower = 下位フィールドから
footage-film = ビデオ内のフィルム（プルダウン）
footage-film-off = そのまま
footage-film-from = 除去、フレーム { $n } から開始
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
