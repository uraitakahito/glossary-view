# はじめに

glossary-view は、用語集（glossary）の画面。正本を持つ [glossary-server](https://github.com/uraitakahito/glossary-server) の API から読むだけにする（直す・承認する操作は持たない）。

在るのは、サーバー（`glossary-view-server`）のアクセス制御・`/healthz`・glossary-server の読みと控え・一覧（`/`。探す欄付き）・用語 1 つの頁（`/glossary/<項>`）・星図（`/stars`。WebAssembly と WebGL2。用語を星、用語どうしの結びを線に描く）・地図（`/map`。用語集を島、用語を区画に描く）・流れ（`/flow`。用語のバージョンの上がりと承認待ちの提案を、時間の軸に描く）。見え方は [画面](screen.md)。起こし方は [動かす](run.md)、バージョンの出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- サーバーは、一覧と用語の頁を HTML に組んで返し、`/healthz` に答える（[画面が読む API](api.md)）。頁は script を持たない。絵の画面は、ブラウザの中の WebAssembly が、同じサーバーの JSON を読んで描く。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- サーバーは、glossary-server の読む操作 4 つ（用語集の一覧・用語集ごとの用語の一覧・用語のバージョンの履歴・提案の一覧）を呼び、全ての用語集と用語を短く控える（10 秒）。バージョンの履歴と承認待ちの提案は、流れだけが使う。用語どうしの結びは、説明の中の link から拾う。glossary-server には読むだけで、書かない。聞く先は設定 `GLOSSARY_VIEW_UPSTREAM_URL`（[動かす](run.md)）。
- 絵（星図・地図・流れ）は、描く所を WebGL2、字と押す物を HTML にする。
- データは持たない（読んだ用語集と用語を、memory に控えるだけ。disk には書かない）。鍵も token も持たない。
- バージョンは `0.1.0`（一覧と用語 1 つの頁）・`0.2.0`（星図）・`0.3.0`（地図と流れ）・`0.3.1`（流れの点の並べ方）・`0.3.2`（流れの縦の送り・画面の字）。バージョンごとの変わりは [CHANGELOG.md](https://github.com/uraitakahito/glossary-view/blob/main/CHANGELOG.md)。
- license は MIT。
