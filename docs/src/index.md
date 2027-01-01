# はじめに

glossary-view は、用語集（glossary）の画面。正本を持つ [glossary-server](https://github.com/uraitakahito/glossary-server) の API から読むだけにする（直す・承認する操作は持たない）。

作っている途中で、今は読みの段。在るのは、サーバー（`glossary-view-server`）のアクセス制御・`/healthz`・glossary-server の読みと控え・「作っている途中」と書いた代わりの画面。画面は、まだ読んだ物を出さない。一覧・用語 1 つの頁・絵（星図・地図・流れ）を、段ごとに順に足す（[画面](screen.md)）。起こし方は [動かす](run.md)、版の出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- サーバーは、代わりの画面の file を配り、`/healthz` に答える（[画面が読む API](api.md)）。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- サーバーは、glossary-server の読む操作 2 つ（用語集の一覧・用語集ごとの用語の一覧）を呼び、全ての用語集と用語を短く控える（10 秒）。用語どうしの結びは、説明の中の link から拾う。glossary-server には読むだけで、書かない。聞く先は設定 `GLOSSARY_VIEW_UPSTREAM_URL`（[動かす](run.md)）。
- これから足す物: 一覧（`/`）・用語 1 つの頁（`/glossary/<項>`）。この 2 つは、サーバーが HTML を組んで返す。
- これから足す絵は、描く所を WebGL2、字と押す物を HTML にする。
- データは持たない（読んだ用語集と用語を、memory に控えるだけ。disk には書かない）。鍵も token も持たない。
- 版は `0.1.0` で、tag はまだ打っていない（release はまだ出していない）。
- license は MIT。
