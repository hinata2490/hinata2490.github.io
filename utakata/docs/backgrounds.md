# 背景画の作り方 —— 山の村・最初の 41 枚

作成：2026-12-07。オーナーが自宅の PC（RTX 3050 6GB／メモリ 32GB）で背景を描き溜めるための手順書。

ゲームは実行中に AI を動かさない。ここで作った絵を、世界の状態（場所・季節・時刻・天気）に合わせて選んで出す。
雨・降る雪・蛍・灯り・煙は、コード（`paint.js`）が絵の上に動く重ね絵として描く。**だから背景画には「降っているもの」「灯り」「煙」を描かない。**

確度の印：**〔検索〕**＝2026-12 のウェブ検索で裏づけた。**〔記憶〕**＝検索では確かめられず、記憶による（外れていたら Claude に言えば直す）。

---

## 1. おすすめ

### 結論
**ComfyUI Desktop（Windows 版）＋ SDXL 1.0 base** を使う。迷ったらこれだけでよい。

| 候補 | 3050 6GB で | 判断 |
|---|---|---|
| **SDXL 1.0（ComfyUI）** | 動く。6GB にほぼ収まる〔検索〕 | **採用**。絵画風が得意、資料が多い、ライセンスが分かりやすい |
| Flux.2 [klein] 4B | 公式の必要量は約 13GB〔検索〕。量子化版で動く可能性はあるが、3050 は FP8/FP4 を直接速く扱えない世代〔記憶〕 | 今は使わない。慣れてから試すなら可 |
| Flux.1 [dev] 量子化（GGUF/NF4） | 6GB は最低ライン、画質の劣化が大きいという声〔検索〕。ライセンスは非商用〔記憶〕 | 使わない |
| Forge（WebUI） | 元の Forge はほぼ更新停止。後継の Forge Neo/Classic、reForge は動いている〔検索〕 | ComfyUI で詰まった時の予備 |
| **Gemini（アプリ）** | インストール不要 | **代わりの道**（下記） |

### 速さの見込み（正直に）
- 3050 で SDXL 1024×1024 は毎秒約 0.6 ステップ（デスクトップ版の測定）〔検索〕。ノート版の 3050 はそれより遅いことが多い〔記憶〕。
- この手順書の設定（1344×768、30 ステップ）なら **1枚 およそ 1〜2 分**。起動直後の 1 枚目はモデル読み込みで更に数分。
- 41 枚＋やり直し（1枚につき 2〜4 回は回す）で **合計 4〜6 時間**。休日に 2〜3 回に分ける想定。
- 一度に何枚も同時に作る（バッチ）は 6GB では非現実的〔検索〕。1 枚ずつ回す。
- ノートは **電源につないだ状態で** 使う。バッテリー駆動だと何倍も遅くなる〔記憶〕。

### 代わりの道：Gemini（インストール不要）
- Gemini アプリ（ブラウザ / スマホ）で「画像を作って」と頼む。無料枠は Nano Banana 2 で **1日 約 20 枚**（Google 公式の上限ページ。変わることがある）〔検索〕。有料プランなら上限が増え、上位の Nano Banana Pro も使える〔検索〕。
- 長所：絵がきれい、指示を日本語で書ける、**「この絵と同じ構図で冬にして」と画像を添えて頼む編集が得意**〔記憶〕。
- 短所：1日の枚数制限。設定（シード等）を固定できないので、百枚単位で筆致を揃えるのはローカルより難しい。16:9 を確実に出せるかは確かめられなかった（「16:9 の横長で」と必ず書く。正方形で出たらやり直す）。
- Gemini の画像には目に見えない電子透かし（SynthID）が入る。無料枠では右下に小さな印が入ることがある〔記憶〕。印が入ったら Claude に言えば、取り込み時に端を切り落とす。
- 使い分けの提案：**基準の 7 枚（各場面の夏の昼）だけ Gemini で最高の一枚を狙い、それを ComfyUI に読ませて季節・時刻違いを作る**、という混ぜ方もできる（5 章の img2img がそのまま使える）。

### ライセンス（自分のためだけのゲームで使う場合）
- **SDXL 1.0**：CreativeML Open RAIL++-M。作った画像について、提供元は権利を主張しない。ただし禁止用途（人を害する・偽情報など）の一覧があり、作った画像の使い方の責任は自分にある〔検索〕。個人のゲームの背景は問題ない。
- **Gemini**：Google の利用規約に従う。生成物の所有について、Google の規約本文はこの調査では確かめられなかった〔未確認〕。個人のゲームの背景に使うのは普通の使い方だと考えてよいが、将来販売するなら規約を読み直すこと。
- **Civitai などの改造モデル**（後で試す場合）：モデルごとにライセンスが違う。ページの「License」を見る。**実在の画家・イラストレーターの画風を学習させたモデルや LoRA は使わない**。
- **注意：このリポジトリは公開されている。** GitHub Pages に置いた絵は、URL を知っている人なら誰でも見られる。「非公開」ではなく「個人が公開している非営利のゲーム」と考える。SDXL でも Gemini でもこの使い方で問題になる要素は見当たらない。
- 実在の人物・既存作品の名前は、プロンプトにも入れない（下の画風固定はそのように書いてある）。

---

## 2. ComfyUI のインストール（Windows・初めての人向け）

全部で 1〜2 時間（ダウンロード待ちが大半）。**ディスクの空きは 30GB 以上**用意する。

### 2-1. 下準備
1. **NVIDIA のドライバを最新にする。** スタートメニューで「NVIDIA App」（古い PC なら「GeForce Experience」）を開き、「ドライバー」→「ダウンロード」→「インストール」。どちらも無ければ、ブラウザで「NVIDIA ドライバー ダウンロード」と検索し、nvidia.com の公式ページから「GeForce RTX 3050 Laptop GPU」を選んで入れる。
2. ノートを **電源アダプタにつなぐ**。
3. 入れる場所を決める：**`C:\ComfyUI`** をおすすめ。デスクトップ・ドキュメント・OneDrive の中や、**日本語（全角文字）を含む場所は避ける**（失敗の原因の上位）。

### 2-2. ComfyUI Desktop を入れる
1. ブラウザで **`https://www.comfy.org/download`** を開く（公式。名前は「ComfyUI Desktop」）。
2. **Windows（NVIDIA）** 用をダウンロード。`ComfyUI Setup ～.exe` のような名前のファイルが来る。
3. ダブルクリックで実行。青い「Windows によって PC が保護されました」が出たら **「詳細情報」→「実行」**。
4. セットアップ画面で：
   - GPU の選択：**NVIDIA** を選ぶ。
   - インストール場所：**`C:\ComfyUI`** を指定。
   - 「既存のインストールから移行」：何もせず次へ。
   - 自動更新：オン。使用状況の送信：どちらでもよい（オフで可）。
5. 「Install」。Python などの部品を自動で取ってくるので **10〜30 分** 待つ。
6. 終わると ComfyUI の画面（灰色の背景に、線でつながった箱がいくつか並んだ画面）が開く。これが動いた印。

（細かい画面の文言は版によって違う。公式の手順ページ `docs.comfy.org` の「Windows Desktop」もこの調査では本文まで開けなかった〔未確認〕。迷ったら画面の写真を Claude に見せる。）

### 2-3. モデル（絵を描く本体）を置く
1. ブラウザで **`https://huggingface.co/stabilityai/stable-diffusion-xl-base-1.0`** を開く（Stability AI 公式）。
2. 「**Files and versions**」タブ → **`sd_xl_base_1.0.safetensors`**（6.94GB）の行の下向き矢印（ダウンロード）を押す〔検索：ファイル名とサイズ〕。ログインを求められたら無料登録してから。
3. ダウンロードが終わったら、そのファイルを **`C:\ComfyUI\models\checkpoints\`** に移す（エクスプローラーでドラッグ）。
4. ComfyUI の画面に戻り、キーボードの **`R`** を押す（モデル一覧の読み直し）。だめなら ComfyUI を閉じて開き直す。

### 2-4. 一枚目を出して確かめる
画面に最初からある箱（ワークフロー）をそのまま使う。
1. 「**Load Checkpoint**」の箱の `ckpt_name` をクリック → `sd_xl_base_1.0.safetensors` を選ぶ。
2. 上の「**CLIP Text Encode**」（緑っぽい／Positive）の文字欄に `a stone village in the mountains, oil painting` と入れる。
3. 「**Empty Latent Image**」の `width` を **1344**、`height` を **768** にする。
4. 「**Run**」（または「Queue」）ボタンを押す。
5. 右端の「**Save Image**」の箱に絵が出れば成功。絵は **`C:\ComfyUI\output\`** に保存されている。

### 2-5. よくある失敗と直し方
| 症状 | 直し方 |
|---|---|
| 「No NVIDIA GPU was detected」 | 2-1 のドライバ更新をしてから PC を再起動し、もう一度インストール〔検索：同じ症状の報告あり〕 |
| 1 枚に 5 分以上かかる | 電源につないでいるか確認。Windows の「設定」→「システム」→「電源」で「最適なパフォーマンス」。NVIDIA コントロールパネル →「3D 設定の管理」→ 優先グラフィックプロセッサ「高パフォーマンス NVIDIA プロセッサ」 |
| 「out of memory」「Allocation on device」 | ブラウザのタブやゲームなど他のアプリを閉じて再実行。ComfyUI を再起動。それでもだめなら一時的に 1024×576 で作る |
| 真っ黒な画像が出る | SDXL の VAE の既知の問題〔記憶〕。`https://huggingface.co/madebyollin/sdxl-vae-fp16-fix` から `sdxl.vae.safetensors` を取り、`C:\ComfyUI\models\vae\` に置く。箱を追加：画面の空白をダブルクリック→「Load VAE」と打って追加→それを選び、出てくる VAE の線を「VAE Decode」の `vae` につなぎ直す |
| `ckpt_name` にモデルが出ない | 置き場所が `models\checkpoints` か確認（`models\` 直下では出ない）。`R` を押す／再起動 |
| 起動しない・すぐ落ちる | ComfyUI Desktop を最新版に入れ直す。インストール先が日本語や OneDrive の中なら `C:\ComfyUI` にやり直す |
| 毎回まったく違う構図になる | KSampler の `control after generate` が `randomize` のまま。**`fixed`** にする（4 章） |

困ったら、画面全体のスクリーンショットを Claude に渡せば次の一手を書く。

---

## 3. 画風の固定（百枚が一人の手に見えるように）

### 3-1. 決めごと
- モデル：`sd_xl_base_1.0.safetensors` のみ。**途中で別のモデルに替えない**（替えるなら全部作り直す）。
- 画風は特定の作品・実在の画家の名を使わず、**画材と光と色で**指定する。狙いは「油彩で丁寧に描かれた物語の背景画。静かで、人の暮らしの気配がある」。

### 3-2. 画風ブロック（毎回、場面の文の **後ろ** にそのまま付ける）
```
, traditional oil painting on linen canvas, visible confident brushstrokes, layered translucent glazes, soft atmospheric perspective, restrained earthy palette of ochre, sage green, slate blue, umber and warm grey, gentle diffused light, painterly matte background for a story, quiet lived-in atmosphere, european mountain village architecture, stone ground floors and timber-framed upper storeys, steep slate and wooden shingle roofs, no people in focus, masterful composition, highly detailed
```

### 3-3. ネガティブ（「Negative」側の欄に、毎回これだけ）
```
photo, photorealistic, 3d render, cgi, anime, manga, cartoon, flat vector, text, letters, watermark, signature, logo, frame, border, close-up face, crowd, spider, centipede, millipede, cockroach, insect, bug, japanese architecture, pagoda, torii, asian roof, church, steeple, cross, crucifix, modern, car, road sign, power lines, glass skyscraper, falling snow, snowflakes in air, rain streaks, raindrops, fireflies, lit lantern, glowing windows, chimney smoke, lens flare, blurry, lowres, jpeg artifacts, oversaturated, hdr, neon
```
（教会・十字架を外すのは、この世界の神々が独自のものだから。祠は独自の形にする。）

### 3-4. 固定する設定（KSampler の箱）
| 項目 | 値 |
|---|---|
| 大きさ | **1344 × 768**（SDXL が得意な横長。ほぼ 16:9。ゲーム側で端を少し切って 16:9 にする） |
| sampler_name | **dpmpp_2m** |
| scheduler | **karras** |
| steps | **30** |
| cfg | **5.5** |
| seed | 場面ごとに固定（下の表）。`control after generate` は **fixed** |
| denoise | 新規作成は **1.00**。季節・時刻違いは 4 章の値 |

### 3-5. シードの決まり
場面ごとに番号を一つ決め、その場面の絵はすべて同じ番号を使う。

| 場面 | id | シード |
|---|---|---|
| 道から村を望む | approach | 41001 |
| 村の通り（井戸のある広場） | street | 41002 |
| 戸口 | threshold | 41003 |
| 畑のへり | field | 41004 |
| 祠 | shrine | 41005 |
| 墓地 | graveyard | 41006 |
| 夜の村はずれ | night_outside | 41007 |

基準の絵で気に入るものが出なかったら、シードを 1 ずつ増やして（41001→41101→41201…）試し、**良いのが出たら、その番号を Claude に知らせる**（表を書き換える）。

---

## 4. 構図を揃えるやり方（6GB で現実的なもの）

**img2img（基準の絵から描き直す）＋ 同じシード** を基本にする。ControlNet は必要になったときだけ。

1. 各場面について **基準の 1 枚（夏・昼・晴れ）** を新規で作り、気に入るまで粘る。これが全部の土台になる。
2. 季節・時刻・天気の違う絵は、基準の絵を読み込ませて描き直す。箱の組み替え：
   - 空白をダブルクリック →「**Load Image**」を追加 → 基準の絵を選ぶ（ドラッグでも入る）。
   - 同じく「**VAE Encode**」を追加。Load Image の `IMAGE` → VAE Encode の `pixels`、Load Checkpoint の `VAE` → VAE Encode の `vae` をつなぐ。
   - VAE Encode の `LATENT` を **KSampler の `latent_image`** につなぎ直す（Empty Latent Image は使わなくなる。残しておいてよい）。
   - KSampler の **denoise** を下の値にする。
   - この形を「Workflow」→「Save As」で `bg_img2img` として保存しておくと次から楽。新規用も `bg_new` として保存。
3. denoise の目安（**小さいほど元の構図が残り、大きいほど変わる**）：

| 変えるもの | 元にする絵 | denoise |
|---|---|---|
| 時刻（昼→夕方・夜明け） | 基準 | 0.45 |
| 時刻（夜） | **夕方の絵**（昼から直接だと暗くなりきらない） | 0.50 |
| 季節（春・秋） | 基準 | 0.55 |
| 季節（冬・雪が積もる） | 基準 | 0.60 |
| 雨上がり・雨（濡れ、曇天） | その季節の昼 | 0.45 |
| 雹のあと | 基準 | 0.50 |

   - 家の位置や山の形が崩れたら 0.05 下げる。変化が足りなければ 0.05 上げる。
4. それでも構図が保てないとき（特に雪の冬）だけ **ControlNet（深度）** を足す。SDXL 用の深度 ControlNet（例：xinsir の `controlnet-union-sdxl-1.0`）は追加で数 GB を使い、6GB では RAM に逃がしながら動くので **1.5〜2 倍遅くなる**〔検索：一部〕。必要になったら Claude が箱の組み方を別に書く。最初は使わない。

---

## 5. 最初の一束：山の村（41 枚）

### 村の設定（全プロンプトに共通する土地）
山あいの斜面の村。家は約 70 軒、一階が石、二階が木組み、急な屋根（スレートと木の板葺き）。下の段々に麦畑、背後に松の森と岩の山。村の真ん中に木の屋根つきの井戸。村はずれに石の小さな祠と古い菩提樹。斜面に低い石垣で囲んだ墓地（立てた石板と木の柱の墓標）。

### ファイル名の決まり
`village_mtn/{場面}_{季節}_{時刻}_{天気}.webp`
- 季節：`spring` `summer` `autumn` `winter`
- 時刻：`dawn` `day` `dusk` `night`
- 天気：`clear` `rain` `snow` `hail`（`snow`＝雪が積もっている。降る雪は重ね絵。`hail`＝雹が降ったあと）

### 書き方
**プロンプト全文 ＝ 下の表の文 ＋ 3-2 の画風ブロック。** ネガティブは 3-3 のまま。
基準（★）は新規作成（denoise 1.00）、それ以外は「元」の絵から img2img。作る順番は表の上から。

#### A. 道から村を望む（approach／シード 41001）— プレイヤーが村に着く最初の一枚。最重要
| ファイル | 元 | denoise | プロンプト（＋画風ブロック） |
|---|---|---|---|
| ★ `approach_summer_day_clear` | 新規 | 1.00 | `wide view from a winding dirt road climbing toward a mountain village on a slope, about seventy stone and timber houses clustered along the hillside, terraced golden-green wheat fields below the village, pine forest and grey rocky peaks behind, a low dry-stone wall along the road, summer midday, clear blue sky with a few high clouds` |
| `approach_summer_dusk_clear` | ★ | 0.45 | `wide view from a winding dirt road climbing toward a mountain village on a slope, terraced wheat fields, pine forest and peaks behind, summer dusk, low amber sun behind the mountains, long soft shadows, rose and violet sky` |
| `approach_summer_dawn_clear` | ★ | 0.45 | `wide view from a winding dirt road climbing toward a mountain village on a slope, terraced wheat fields, pine forest and peaks behind, summer dawn, pale gold first light on the rooftops, thin mist lying in the valley` |
| `approach_summer_night_clear` | dusk | 0.50 | `wide view from a winding dirt road toward a mountain village on a slope, dark silhouettes of houses, mountains against a deep blue night sky full of stars, faint moonlight on the road, windows dark` |
| `approach_spring_day_clear` | ★ | 0.55 | `wide view from a winding dirt road toward a mountain village on a slope, terraced fields of young bright green wheat, blossoming fruit trees between the houses, snow still on the high peaks, spring morning, fresh clear light` |
| `approach_autumn_day_clear` | ★ | 0.55 | `wide view from a winding dirt road toward a mountain village on a slope, harvested terraces with stubble and stacked sheaves, larches and birches turned gold and rust around the village, autumn afternoon, crisp clear light` |
| `approach_winter_day_snow` | ★ | 0.60 | `wide view from a snow-covered road toward a mountain village on a slope, deep snow on roofs and terraces, snow-laden pines, white peaks, winter day, overcast pale sky, quiet and cold, nothing falling from the sky` |
| `approach_summer_day_rain` | ★ | 0.45 | `wide view from a muddy winding road toward a mountain village on a slope, wet dark stone and timber, puddles reflecting the sky, heavy grey clouds clinging to the peaks, mist in the pines, summer rainy day, soft diffuse light` |
| `approach_autumn_dusk_clear` | autumn_day | 0.45 | `wide view from a winding road toward a mountain village on a slope, harvested terraces, golden larches, autumn dusk, low copper sun, long shadows, cool blue valley` |

#### S. 村の通り（street／シード 41002）— いちばん長く見る絵
| ファイル | 元 | denoise | プロンプト（＋画風ブロック） |
|---|---|---|---|
| ★ `street_summer_day_clear` | 新規 | 1.00 | `eye-level view along a sloping cobbled lane in a mountain village, stone and timber-framed houses on both sides with wooden balconies and flower boxes, a small square ahead with an old stone well under a little wooden roof with a windlass and bucket, mountains visible above the rooftops, summer midday, clear sky` |
| `street_summer_dusk_clear` | ★ | 0.45 | `eye-level view along a sloping cobbled lane in a mountain village, stone and timber houses, small square with a roofed stone well, summer dusk, warm amber light on the upper walls, the lane already in blue shadow` |
| `street_summer_night_clear` | dusk | 0.50 | `eye-level view along a cobbled lane in a mountain village at night, stone and timber houses, roofed stone well in the square, moonlight on the cobbles, deep blue shadows, starry sky above the roofs, windows dark` |
| `street_summer_dawn_clear` | ★ | 0.45 | `eye-level view along a sloping cobbled lane in a mountain village, roofed stone well in the square, summer dawn, cool pale light, first sunlight touching the top of the roofs, dew on the cobbles` |
| `street_spring_day_clear` | ★ | 0.55 | `eye-level view along a cobbled lane in a mountain village, stone and timber houses, roofed stone well, spring, a blossoming tree leaning over a wall, fresh green moss between cobbles, bright soft light` |
| `street_autumn_day_clear` | ★ | 0.55 | `eye-level view along a cobbled lane in a mountain village, stone and timber houses, roofed stone well, autumn, strings of onions and drying herbs under the eaves, firewood stacked against walls, fallen yellow leaves, clear golden light` |
| `street_winter_day_snow` | ★ | 0.60 | `eye-level view along a snowy lane in a mountain village, thick snow on roofs and window sills, a trodden path through the snow to the roofed stone well, icicles under the eaves, winter day, pale overcast sky, nothing falling from the sky` |
| `street_summer_day_rain` | ★ | 0.45 | `eye-level view along a wet cobbled lane in a mountain village, rain-darkened stone and timber, puddles reflecting the houses, water running in the gutter, roofed stone well, grey sky, soft wet light` |
| `street_summer_day_hail` | ★ | 0.50 | `eye-level view along a cobbled lane in a mountain village just after a hailstorm, white hailstones heaped in the gutters and on the well roof, torn green leaves and broken flowers scattered on the cobbles, a cracked roof slate, clearing grey sky, cold light` |

#### T. 戸口（threshold／シード 41003）— 話しかける場面の背景
| ファイル | 元 | denoise | プロンプト（＋画風ブロック） |
|---|---|---|---|
| ★ `threshold_summer_day_clear` | 新規 | 1.00 | `close view of the doorway of an old village house, heavy weathered oak door standing half open under a carved stone lintel, worn stone step, a bench beside the door, potted herbs, glimpse of a dim interior with a hearth and a wooden table, summer midday sunlight on the wall` |
| `threshold_summer_dusk_clear` | ★ | 0.45 | `close view of the doorway of an old village house, weathered oak door half open under a stone lintel, worn stone step, bench, summer dusk, warm low light on the door, deep shadow inside` |
| `threshold_summer_night_clear` | dusk | 0.50 | `close view of the doorway of an old village house at night, oak door half open under a stone lintel, worn step, cool moonlight on the stone wall, dark interior` |
| `threshold_autumn_day_clear` | ★ | 0.55 | `close view of the doorway of an old village house, weathered oak door half open under a stone lintel, baskets of apples and a bundle of firewood beside the step, fallen leaves, autumn afternoon light` |
| `threshold_winter_day_snow` | ★ | 0.60 | `close view of the doorway of an old village house in winter, oak door under a stone lintel, snow banked against the wall, a swept path to the step, firewood stacked high, pale cold light, nothing falling from the sky` |

#### F. 畑のへり（field／シード 41004）— 暮らしと「困りごと」の舞台
| ファイル | 元 | denoise | プロンプト（＋画風ブロック） |
|---|---|---|---|
| ★ `field_summer_day_clear` | 新規 | 1.00 | `standing at the edge of a terraced wheat field above a mountain village, tall ripening golden-green wheat, a dry-stone terrace wall and a footpath, poppies and cornflowers at the margin, village roofs below, mountains beyond, summer midday, clear sky with white clouds` |
| `field_summer_dusk_clear` | ★ | 0.45 | `edge of a terraced wheat field above a mountain village, ripening wheat glowing in low sunlight, terrace wall, footpath, summer dusk, amber and rose sky over the mountains` |
| `field_spring_day_clear` | ★ | 0.55 | `edge of a terraced field above a mountain village, rows of young bright green wheat shoots in dark soil, terrace wall, footpath, spring, snow on distant peaks, fresh light` |
| `field_autumn_day_clear` | ★ | 0.55 | `edge of a terraced field above a mountain village, harvested stubble with stooks of wheat sheaves standing in rows, terrace wall, footpath, autumn, golden larches, clear light` |
| `field_winter_day_snow` | ★ | 0.60 | `edge of a snow-covered terraced field above a mountain village, smooth snow over the terraces, the stone wall half buried, a few dry stalks showing, winter, pale sky, nothing falling from the sky` |
| `field_summer_day_hail` | ★ | 0.50 | `edge of a terraced wheat field above a mountain village just after a hailstorm, the wheat beaten flat and broken, white hailstones lying in the furrows, shredded leaves, a ruined harvest, clearing grey sky with a thin break of light` |

#### Sh. 祠（shrine／シード 41005）
| ファイル | 元 | denoise | プロンプト（＋画風ブロック） |
|---|---|---|---|
| ★ `shrine_summer_day_clear` | 新規 | 1.00 | `a small old stone wayside shrine at the edge of a mountain village, a weathered niche with a carved faceless figure holding a sheaf of wheat, offerings of bread, flowers and a small clay bowl, moss on the stones, an ancient linden tree arching over it, the village roofs behind, summer midday dappled light` |
| `shrine_spring_dawn_clear` | ★ | 0.55 | `a small old stone wayside shrine with a carved faceless figure holding a sheaf of wheat, fresh spring flowers laid as offerings, linden tree with new pale leaves, spring dawn, soft mist and pale gold light` |
| `shrine_autumn_dusk_clear` | ★ | 0.55 | `a small old stone wayside shrine with a carved faceless figure holding a sheaf of wheat, a bound sheaf of the new harvest and apples as offerings, linden tree with yellow leaves, autumn dusk, low copper light` |
| `shrine_winter_day_snow` | ★ | 0.60 | `a small old stone wayside shrine with a carved faceless figure, snow capping the niche, the snow in front swept clean, a sprig of evergreen as offering, bare linden tree, winter day, pale light, nothing falling from the sky` |

#### G. 墓地（graveyard／シード 41006）
| ファイル | 元 | denoise | プロンプト（＋画風ブロック） |
|---|---|---|---|
| ★ `graveyard_summer_day_clear` | 新規 | 1.00 | `a small hillside graveyard above a mountain village enclosed by a low dry-stone wall, rows of weathered upright stone slabs and old carved wooden posts as grave markers, long grass and wildflowers, a wooden gate, the village roofs and valley below, summer midday, peaceful` |
| `graveyard_spring_dawn_clear` | ★ | 0.55 | `small hillside graveyard with a low dry-stone wall, weathered stone slabs and wooden posts, fresh green grass and small white flowers, spring dawn, mist in the valley below, soft pale light` |
| `graveyard_autumn_dusk_clear` | ★ | 0.55 | `small hillside graveyard with a low dry-stone wall, weathered stone slabs and wooden posts, dry golden grass, a few fallen leaves on the graves, autumn dusk, long shadows, low amber light` |
| `graveyard_winter_day_snow` | ★ | 0.60 | `small hillside graveyard under deep snow, tops of stone slabs and wooden posts rising from the snow, low wall half buried, a single trodden path to one grave, winter, pale sky, nothing falling from the sky` |

#### N. 夜の村はずれ（night_outside／シード 41007）— 基準も夜
| ファイル | 元 | denoise | プロンプト（＋画風ブロック） |
|---|---|---|---|
| ★ `night_outside_summer_night_clear` | 新規 | 1.00 | `view from a grassy rise outside a mountain village at night, the dark silhouette of the village on the slope below, mountains against a deep blue sky full of stars and a faint band of the milky way, moonlight on the meadow, a lone pine in the foreground, summer night, windows dark` |
| `night_outside_spring_night_clear` | ★ | 0.50 | `view from a grassy rise outside a mountain village at night, dark village silhouette, starry sky, snow on the high peaks glowing faintly in moonlight, young grass, spring night` |
| `night_outside_autumn_night_clear` | ★ | 0.50 | `view from a rise outside a mountain village at night, dark village silhouette, harvested fields below, starry sky, thin mist in the valley under the moon, autumn night` |
| `night_outside_winter_night_snow` | ★ | 0.60 | `view from a snowy rise outside a mountain village at night, snow-covered village silhouette, snow glowing blue under the moon, frozen stars in a clear black-blue sky, winter night, nothing falling from the sky` |

合計：A 9 ＋ S 9 ＋ T 5 ＋ F 6 ＋ Sh 4 ＋ G 4 ＋ N 4 ＝ **41 枚**。

#### 自分の目で確かめること（一枚ごと）
- 脚の多い這う虫・それに見える形が無い（石の割れ目や木の根が虫に見える時もやり直す）
- 日本家屋・教会・十字架・現代の物が無い。文字や透かしが無い
- 雨粒・降る雪・蛍・灯った窓・煙が描かれていない（重ね絵とぶつかる）
- 基準の絵と並べて、同じ場所に見える
- **「めちゃくちゃ美麗」と言えないものは出さない。** 迷ったらもう一回回す

#### Claude からの提案（嫌なら外す）
- **雹のあと（`field_summer_day_hail`）を最初の一束に入れた。** 村規模の困りごと（収穫の危機）の場面になり、魔法で関わるかどうかを選ぶ最初の舞台にできる。
- 夜の窓の灯りは重ね絵で描く前提にしたが、もし重ね絵が安っぽく見えたら、灯りを描き込んだ夜の絵を作り直す（その時は 3-3 から `glowing windows` を外す）。
- 夜空の星はコードで足すこともできる。「最初から空にある、宇宙から来るもの」は背景画に描かず、重ね絵で一つだけ足す（絵を作り直さずに、いつか消したり明るくしたりできる）。

---

## 6. 後の束（名前だけ）
1. 川沿いの村
2. 森の村
3. 平野の村
4. 海辺の村
5. 丘の村
6. 町（市壁・市場・組合の建物）
7. エルフの里
8. 廃墟・マナを汲み尽くされた土地
9. 戦のあと（焼けた村・荒れた畑・古戦場）

---

## 7. 渡し方

### 7-1. 形式
- **WebP、1344×768、1 枚 400KB 以下を目安。**
- ComfyUI で直接 WebP にする方法：最後の「Save Image」の代わりに「**SaveAnimatedWEBP**」の箱（空白をダブルクリックして `webp` と打つと出る）を使い、`quality` を **85**、`lossless` を **false**。1 枚だけの WebP として保存される〔記憶〕。うまくいかなければ PNG のままでよい（Claude が取り込み時に WebP にする）。
- 保存名：箱の `filename_prefix` に `village_mtn/approach_summer_day_clear` のようにファイル名（拡張子なし）を書く。ComfyUI は後ろに `_00001_` などの番号を付けるが、**消さなくてよい**（取り込み時に Claude が外す）。気に入らなかった試作は消してから渡す。
- 作った絵は `C:\ComfyUI\output\village_mtn\` にたまる。

### 7-2. GitHub に上げる（ブラウザだけで）
1. ブラウザで `https://github.com/hinata2490/hinata2490.github.io` を開き、ログインしておく。
2. 上のファイル一覧から **`utakata`** フォルダを開く。
3. 右上の「**Add file**」→「**Upload files**」。
4. エクスプローラーで `C:\ComfyUI\output\` を開き、**`village_mtn` フォルダごと** ページの枠の中にドラッグする（フォルダの形のまま上がる）。
   - 最終的な置き場所は **`utakata/art/bg/village_mtn/`**。`village_mtn` を `utakata` の下にそのまま上げてよい（Claude が `art/bg/` へ移す）。
   - 一回に上げられるのは **100 ファイルまで**、1 ファイル **25MB まで**〔記憶〕。41 枚なら一回で足りる。
5. 下の「Commit changes」欄で **「Create a new branch for this commit…」** を選び、名前を `bg-village-mtn` にして「**Propose changes**」→ 次の画面は閉じてよい。
6. Claude に「`bg-village-mtn` に背景を上げた」と一言伝える。Claude が中身を一枚ずつ見て、名前を整え、ゲームに組み込む。

Gemini で作った絵は、Gemini の画面で画像を保存（ダウンロード）し、上の名前の決まりどおりに名前を付けて（分からなければ「approach の夏の昼」など、何の絵かが分かればよい）同じ手順で上げる。
