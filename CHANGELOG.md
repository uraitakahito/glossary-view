# 変えたこと

版ごとに、画面と、読む先（glossary-server）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

まだ無い。

## 0.3.1

流れ（`/flow`）の点の並べ方を直した。読む先（glossary-server）の要る版と、動かし方（設定・口・container の名）は `0.3.0` と同じ。

- 流れの横の軸（GLOSSARY-3）。同じ時刻・近い時刻の点が、1 本の縦の列に重なって並んでいた（まとめて取り込んだ用語集では、ほぼ全ての点が左の端に集まった）。
  - 隣の点との横の間を 10px より狭くしない。その分、何も無い時間を詰める。
  - 同じ時刻の点は、行の順に右へずらして並べ、下に「この幅は同じ時刻」の線を引く。
  - 目盛りは、時刻ごとに 1 つ（字が重なる所は間引く）。読んだ時刻の幅が 1 時間より短ければ、`時:分:秒` で書く。

## 0.3.0

地図（`/map`）と流れ（`/flow`）を足した。絵の見方は、星図・地図・流れの 3 つになった。読む先（glossary-server）の要る版と、動かし方（設定・口・container の名）は `0.2.0` と同じ。

- 流れ（GLOSSARY-3）。`/flow` に、横を時間にして、用語の版の上がりと承認待ちの提案を描く。読む先の要る版と、動かし方は変わらない。
  - 用語集 1 つが帯 1 本、用語 1 つが行 1 本。版 1 つが小さい光、承認待ちの提案 1 つが大きい光。
  - 点か、横の一覧の ◎ を押すと、その用語を選ぶ。横に、その用語の版の履歴と、承認待ちの提案が出る。読むだけで、承認する・断る操作は無い。
  - 上の帯の見方の tab に「流れ」。一覧と用語の頁の頭に、流れへの link。用語の頁に「流れで見る」。
  - `GET /api/flow`: 流れが読む JSON（`/api/catalog` の答えに、版の上がり `steps` と承認待ちの提案 `pending` を足した物）。
  - server が glossary-server から読む操作が 2 つ増えた（用語の版の履歴・提案の一覧。どちらも読むだけで、token は送らない）。版の履歴は、用語の版が上がった時だけ読み直す。
- 地図（GLOSSARY-3）。`/map` に、用語集を島、用語を区画に描く。読む先の要る版と、動かし方は変わらない。
  - 区画の広さは説明の長さ、色は新しさ（今の版になった時刻が古いほど青、新しいほど橙）。島と区画は、名の順に並ぶ。
  - 区画か、横の一覧の ◎ を押すと、その用語を選ぶ（星図と同じく、URL の `#<用語集の名>.<用語の名>` が持つ）。選んだ区画と、結ばれた用語の区画が明るくなる。
  - 上の帯の見方の tab（星図・地図）で、選んだ用語を持ったまま、見方を替える。一覧と用語の頁の頭に、地図への link。用語の頁に「地図で見る」。
  - `GET /api/catalog` の用語に、欄 `length`（説明の全文の字の数）と `updatedAt`（今の版になった時刻。UNIX のミリ秒）を足した。

## 0.2.0

星図（`/stars`）を足した。読む先（glossary-server）の要る版と、動かし方（設定・口・container の名）は `0.1.0` と同じ。

- 星図（GLOSSARY-3）。`/stars` に、用語を星、説明の中の用語への link を線に描く。読む先の要る版と、動かし方は変わらない。
  - 星の色は用語集ごと、大きさと明るさは、ほかの用語から指される数。場所は読んだ中身だけから計算し、開くたびに同じ形になる。絵は動かさない（変わった時だけ描く）。
  - 星か、横の一覧の ◎ を押すと、その用語を選ぶ。選んだ星と、結ばれた星と線が明るくなり、横に説明の初めの字と、指す用語・指される用語が出る。選んだ用語は URL の `#<用語集の名>.<用語の名>` が持つ。
  - 用語の頁に、星図でその用語を選んで開く link「星図で見る」。

- 絵の画面の土台（GLOSSARY-3）。絵（星図・地図・流れ）を描く画面の骨。読む先の要る版は変わらない。
  - 絵の画面の入口 `/stars`（星図の path）。ブラウザの中の WebAssembly が、同じ server の `/api/catalog` を読み、canvas（WebGL2）に絵を描き、横に用語集ごとの用語の一覧（HTML。用語の頁への link）を出す。1 分ごとに読み直す。
  - `GET /api/catalog`: 絵の画面が読む JSON（用語集・用語・説明の中の link から拾った結び）。読み直せない時は前の控えと訳（`stale`）、控えが無ければ 503 と訳。
  - WebGL2 を使えないブラウザでは、訳を出して一覧の頁へ導く。絵を描く所（GPU の context）を失ったら訳を出し、戻ったら描き直す。WebAssembly を起こせない時は、訳と一覧の頁への link。
  - 一覧と用語の頁の頭に、星図への link。頁そのものは、今までどおり script を持たない。
  - 絵の画面の入口（`/stars`）だけ、CSP が同じ源の script・WebAssembly を組むこと（`'wasm-unsafe-eval'`）・同じ源への通信を許す。頁の CSP は、今までどおり script と通信を許さない。
  - `/healthz` に欄 `web`（埋め込んだ絵の画面が build した物 `built` か、代わりの物 `placeholder` か）。release の image は `built`。
  - `GET /licenses/<名>`: 絵の画面と一緒に配る物の許しの文（`glossary-view-web.third-party.txt`・`rust-std-COPYRIGHT.html`）。
  - 動かし方: 変わらない（設定・口・container の名は同じ）。image の `/licenses` に、絵の画面の crate の一覧が 1 つ増えた。
  - 作り: 画面の crate（`crates/screen`。wasm-bindgen と web-sys）・`ci/build-web.sh`・ブラウザの試験（`e2e/`。Playwright と、作り物の上流）・CI の job `web` と `e2e`。

## 0.1.0

初めの版。用語集の一覧と、用語 1 つの頁。読む先の要る版は glossary-server 0.2.0。

- 骨を置く（GLOSSARY-3）。画面を配る server（`/healthz`・アクセス制御）と、CI・image・docs。
  - 動かし方: image `ghcr.io/uraitakahito/glossary-view`・container の名 `glossary-view`・口 `127.0.0.1:8826`。設定は `GLOSSARY_VIEW_LISTEN` と、下の `GLOSSARY_VIEW_UPSTREAM_URL`。
- glossary-server を読む（GLOSSARY-3）。読む先の要る版は glossary-server 0.2.0（定義を取った版）。
  - server が、glossary-server の読む操作 2 つ（用語集の一覧・用語集ごとの用語の一覧）を呼び、全ての用語集と用語を memory に控える（10 秒。読み直せない時は、前の控えを使う）。読むだけで、書かない。token は送らない。
  - 用語どうしの結びを、説明（Markdown）の中の link から拾う（用語の頁 `/glossary/<項>` と、本の用語集の頁 `…/<用語集の名>/glossary.html#<用語の名>`・`…/<用語集の名>/glossary/#<用語の名>` を指す link。無い用語への link は結ばない）。
  - 設定 `GLOSSARY_VIEW_UPSTREAM_URL`（glossary-server の API の聞く先。既定 `http://127.0.0.1:8815`。`http://<host>:<port>` の形だけで、形が違えば起きない）。container で動かす時は `-e GLOSSARY_VIEW_UPSTREAM_URL=http://glossary-server.box:8080` を足す。起きた時の記録の行は `glossary-view <版> listen=<待ち受ける所> upstream=<聞く先>`。
  - glossary-server の定義（Smithy）を release の tag から取って digest で固め、呼ぶ側の crate（`crates/glossary-server-client/`）を作る `ci/gen.sh` と、CI の job `model`（`ci/gen.sh --check`）。
- 一覧と、用語 1 つの頁（GLOSSARY-3）。server が HTML を組んで返す（script は無い）。
  - 一覧（`/`）: 全ての用語集と用語を、名の順に出す。頭の探す欄（`/?q=<字>`）で、名・表示名・同義語・説明から用語を探せる。
  - 用語 1 つの頁（`/glossary/<用語集の名>.<用語の名>`）: 表示名・名・状態・版・更新の時刻・同義語・説明と、この用語が指す用語・この用語を指す用語。無い用語は 404 の頁（「まだ取り込まれていません」）。
  - 説明（Markdown）は HTML にして出す。生の HTML は字のまま出し、link は `http://`・`https://`・`/`・`#` で始まる行き先だけ、画像は代わりの字だけ。
  - glossary-server を読めない時は、読めない訳を書いた 503 の頁。前に読んだ控えが在る間は、その中身と訳を出す。
  - 頁の字は、`Accept-Language` で日本語か英語。
  - 頁の CSP は、script と通信を許さない（`form-action` は、探す欄のための `'self'`）。無い道は 404 の頁（HTML）。
  - 絵（星図・地図・流れ）は、これから足す。
