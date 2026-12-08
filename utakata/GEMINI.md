# UTAKATA 引き継ぎ（Gemini 向け）

このプロジェクトは 2026-12-07〜08 に Claude Code で作られ、ここから Gemini が引き継ぐ。
オーナーの希望・決定・やらないことはすべて `CLAUDE.md` に書いてある。**最初に必ず全文を読むこと。そこに書かれた決定は拘束力がある。**
（`CLAUDE.md` の「役割分担」節にある Opus のサブエージェント云々は Claude 固有の話なので無視してよい。
「作業者の『できました』を信じず、文章は全部読み、絵は開いて見て確かめる」という姿勢はそのまま引き継ぐ。）

@./CLAUDE.md

## いまの状態（2026-12-08）
- 作業ブランチ：`claude/zen-faraday-4suwwt`（`main` にはまだ入っていない。main に入れるのはオーナーの許可を得てから）
- 世界カーネル（Rust、`kernel/`）：テスト 89 本すべて通る。ネイティブと WASM で結果が一致する（`tools/check.sh`）
- 遊ぶ画面：`play.html` / `play.js` / `play.css`。`kernel.wasm` を `worker.js` 経由で動かす。
  `index.html` は開発用ののぞき窓（古い文字画面）で、オーナー向けではない
- オーナーは Claude 側で公開した版（claude.ai の artifact）で遊んでいる。中身はこのブランチの `play.*` + `worker.js` + `kernel.wasm` と同じ
- 絵はまだ仮（コードで描いた切り絵調）。本物の背景画は `docs/backgrounds.md` の手順でオーナーが作り、`art/bg/village_mtn/` に置く予定。
  置いたら `play.js` の `ART` 一覧にファイル名を足す

## 遊べるようになっていること
村に着く → 人が声をかけてくる（選択肢の会話。通り過ぎてもよい） → 術を編む（操作×量×範囲×持続×強さの組み合わせ。一覧ではない）
→ 放つ（結果だけが返る。理由は返らない） → 目撃者・噂・言い伝え → 時を過ごす（一時間〜百年） → 旅（地図） → 数十年後に戻る。
ほかに：エルフの生まれ里と身内、他の魔法使い（治し手・天気読み・組合・宮廷）、同業者に桁を見抜かれる → 宮廷が動機をもって動く（返事ができる）、
命を狙われたら跡をたどる、祠に通う（奥の存在が実際に応える）、古い存在の許しで時を戻す（`unravel`）。

## 未実装（世界の法則ではない。オーナーに伝えるときは必ず区別する）
- 戦争、魔王、龍、星から来るもの、神々の世界（`CLAUDE.md` の M3）
- 取引の代償のうち「何年仕える」は文だけ
- 世界の広さ（国が三つのまま）。エルフの暮らしは呼び名と文章だけで、仕組みは人間の村と同じ
- 画面：人物は小さな人影と名前のみ、音なし、窓が低いと選択肢が切れる、背景画なし
- 書き残しの粗：宮廷の台詞の繰り返し、長逗留・研究・教える場面が薄い、ほかは `CLAUDE.md` の「分かっている粗」

## 主なファイル
- `kernel/src/api.rs`：JSON の入口。全コマンドがここにある（scene, talk, say, compose, cast, pass, wait, dwell, travel, route, pray, accept, court, trace, unravel, mages, notebook, grimoire, analyse …）
- `kernel/src/magic.rs`（術の解釈）、`mana.rs`（マナ）、`talk.rs`（会話の場面の書き方は冒頭の説明を読む）、`court.rs`、`elves.rs`、`powers.rs`、`presence.rs`、`gift.rs`（村の術）
- `kernel/examples/loop.rs` と `premises.rs`：一通り遊ぶ筋書きを文字で出す（読んで検査するのに使う）
- `docs/mana.md`（マナの数値・オーナーと合意済み）、`docs/world-reference.md`（他作品の調査）、`docs/backgrounds.md`（背景画の作り方）

## コマンド
```bash
cd utakata/kernel && cargo test --release          # 全テスト（数分かかる）
cd utakata/kernel && cargo run --release --example loop -- open   # 筋書きを読む（open|hidden|idle|calamity|matter|forget）
cd utakata && ./build.sh                           # kernel.wasm を作り直す（Rust の wasm32 ターゲットが要る）
cd utakata && node tools/smoke.mjs                 # WASM の疎通
cd utakata && tools/check.sh                       # ネイティブと WASM が一致するか
cd utakata && python3 -m http.server 8765          # http://localhost:8765/play.html で遊ぶ
```

## 守ること（要点。詳しくは CLAUDE.md）
- 実行中に AI に台詞を作らせない。台詞は開発時に書き、世界の状態から選んで組み立てる
- 這う系の多脚の虫（蜘蛛・ゴキブリ・ゲジ・百足・ヤスデ）は絵にも文にも比喩にも出さない
- 世界は言葉で答えない。失敗の理由は表示しない（作り手用の欄だけ）
- 「その世界の仕組みから当然そうなるか」で判断する。ゲームの定番をそのまま引かず、わざと逆も行かない
- カーネルは決定論：整数のみ、`Rng::keyed`、HashMap を反復しない。JSON の既存の形は壊さない（足すのは自由）
- オーナーはプログラミング初心者。手順はコピペで実行できる形で、一歩ずつ
- 骨組みや進捗の数字をオーナーに見せない。見せるのは「開いて一分で魔法使いとしてそこにいると分かるもの」だけ
