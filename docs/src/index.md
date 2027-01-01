# はじめに

glossary-view は、用語集（glossary）の画面。正本を持つ [glossary-server](https://github.com/uraitakahito/glossary-server) の API から読むだけにする（直す・承認する操作は持たない）。

作っている途中で、今は骨の段。在るのは、サーバー（`glossary-view-server`）のアクセス制御・`/healthz`・「作っている途中」と書いた代わりの画面だけで、glossary-server はまだ読まない。一覧・用語 1 つの頁・絵（星図・地図・流れ）を、段ごとに順に足す（[画面](screen.md)）。起こし方は [動かす](run.md)、版の出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- サーバーは、代わりの画面の file を配り、`/healthz` に答える（[画面が読む API](api.md)）。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- これから足す物: glossary-server を読む所と、一覧（`/`）・用語 1 つの頁（`/glossary/<項>`）。この 2 つは、サーバーが HTML を組んで返す。glossary-server には読むだけで、書かない。
- これから足す絵は、描く所を WebGL2、字と押す物を HTML にする。
- データは持たない。鍵も token も持たない。
- 版は `0.1.0` で、tag はまだ打っていない（release はまだ出していない）。
- license は MIT。
