# 変えたこと

版ごとに、画面と、読む先（glossary-server）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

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
