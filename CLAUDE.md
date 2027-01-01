# glossary-view

用語集（glossary）の画面。正本を持つ glossary-server の API から読む（glossary-server は別の Rust の server。Smithy の restJson1。手元では `http://127.0.0.1:8815`、container からは `http://glossary-server.box:8080` に `Host: 127.0.0.1` を付けて）。読むだけで、直す・承認する操作は持たない。課題は GLOSSARY-3。作りは resource-scheduler-view を雛形に写した。

## 作り

- `crates/server`: 画面を配る server（package `glossary-view`・binary `glossary-view-server`）。アクセス制御（断る答えの形は `src/errors.rs`）・`/healthz`・頁が指す file（`web-src/` の style と tab の印）・glossary-server を呼ぶ所（`src/upstream.rs`・`src/upstream/glossary_server.rs`。読む操作 4 つだけ: 用語集の一覧・用語の一覧・用語のバージョンの履歴・提案の一覧。`Host: 127.0.0.1` を付け、4 秒で切り、送り直さない。token は送らない）・読んだ用語集と用語の控え（`src/shelf.rs`。10 秒。読み直せない時は前の控えに訳を添える）・用語のバージョンの履歴と承認待ちの提案の控えと `/api/flow`（`src/history.rs`。履歴は、用語のバージョンが上がった時だけ読み直す。提案は番号・種類・時刻だけを使う）・頁（`src/pages.rs`。一覧 `/`・探した結果 `/?q=`・用語 1 つ `/glossary/<項>`・無い頁の 404・読めない時の 503 を HTML に組む。字は `src/words.rs` の日本語と英語、説明は `src/markdown.rs` で HTML にし、生の HTML は字のまま・link は http/https/`/`/`#` だけ・画像は出さない）。試験の呼ぶ先は、偽の glossary-server（`tests/common/glossary_server.rs`。作り物の用語）。disk には書かない。鍵も token も持たない。
- `crates/core`: server と画面の両方が使う物（名とバージョン・用語集と用語の控えの型と結びの `catalog.rs`・説明の link から指す用語の名を拾う `links.rs`）。HTTP・時計・file に触れない。wasm でも build できる物だけを置く。
- `crates/glossary-server-client`: glossary-server を呼ぶ側の crate（package `glossary_server_client`）。`model/` の定義から `ci/gen.sh` が作った物で、手で直さない。workspace の member だが default-members の外（試験は `cargo test --locked -p glossary_server_client`）。
- `model/`: glossary-server の定義（`glossary-server/glossary-server.smithy`。release の tag から取り、`ci/gen.sh` の PINS の digest で固める。バージョンは `ci/upstream.env`）・`smithy-build.json`・`smithy-lock.json`。`ci/gen.sh` で取り直して作り直し、`--check` で確かめ（CI の job `model`）、`--lock` で jar の一覧を作り直す。上げ方は `docs/src/development.md` の「呼ぶ先のバージョンを上げる時」。
- `crates/screen`: 絵の画面（package `glossary-view-screen`）。wasm にして server が埋め込んで配る（`ci/build-web.sh` が `crates/server/web/` に置く。無ければ server は代わりの物を埋め込み、`/healthz` の `web` が `placeholder`）。読むのは同じ server の `/api/catalog`（`crates/server/src/sheet.rs`）と、流れの `/api/flow`（`crates/server/src/history.rs`）だけ（型は `crates/core/src/sheet.rs`）。画面の今の状態は `document.body` の `data-` の欄に出す（ブラウザの試験 `e2e/` が読む。作り物の上流は `e2e/stub.mjs`）。
- 設定は 2 つ: `GLOSSARY_VIEW_LISTEN`（既定 `127.0.0.1:8826`）と `GLOSSARY_VIEW_UPSTREAM_URL`（既定 `http://127.0.0.1:8815`。`http://<host>:<port>` の形だけで、形が違えば起きない）。
- 用語どうしの結びは glossary-server の欄に無いので、説明の中の link から拾う（形は `docs/src/development.md` の「用語の結び」。無い用語への link は結ばない）。

## 見方と段

- 見方: 一覧（`/`。入口。検索付き）・用語 1 つの頁（`/glossary/<用語集の名>.<用語の名>`）・星図（`/stars`。用語を星、説明の中の用語への link を線に描く）・地図（`/map`。用語集を島、用語を区画に描く）・流れ（`/flow`。バージョンの上がりと承認待ちの提案を時間の軸に描く）。
- 一覧と用語の頁は、server が HTML を組んで返す（script も wasm も要らない）。用語の頁の path は、ほかの道具が `<この画面の URL>/glossary/<項>` の形で link を張るので、変えない。
- 星図・地図・流れは 1 つの wasm（`crates/screen`。wasm-bindgen と web-sys で WebGL2 を直に使い、shader は GLSL ES 3.00。egui・wgpu は使わない）で描き、字・一覧・押す物は canvas に重ねた HTML。
- 段: 骨 → 読み（Smithy の定義から呼ぶ側の crate・glossary-server の読みと控え・説明の link から用語の結びを拾う計算・作り物の上流）→ 頁と一覧（HTML・Markdown の出し方）→ v0.1.0（共有の `8826` に起こす）→ 絵の土台（wasm の画面の骨・`ci/build-web.sh`・ブラウザの試験。見方の tab の切り替えは、2 つ目の見方が出来る地図の段で足す）→ 星図（配置は `crates/screen/src/stars.rs`。選んだ用語は URL の `#<項>` が持つ）→ v0.2.0 → 地図（割り付けは `crates/screen/src/map.rs`。見方の tab はふつうの link で、選んだ用語の `#<項>` を持って行く）→ 流れ（割り付けは `crates/screen/src/flow.rs`）→ v0.3.0 → v0.3.1（流れの点の並べ方の直し）→ v0.3.2（流れの縦の送り・version を指す字を「バージョン」に。今）。段ごとに、要る物（読む道・部品・試験）をその段で足す。先の段の物を先に置かない。
- 共有の glossary-server（`8815`）には、読むだけの要求（GET）だけを当てる。

## 決まり

- push は `roster push`。worktree は `../glossary-view-worktrees/<branch の / を - に>` に置く。merge は squash だけ。
- macOS の runner は使わない。
- action は commit の SHA で、image は digest で留める。image は Docker Hub でなく ECR Public か quay.io から取る（CI と release の元の image だけ、ECR Public が断った時と取り直しを使い切った時に、同じ digest を `mirror.gcr.io` から取る。`ci/pull-image.sh --build-args`）。
- 共有の環境（動かしている `glossary-view` の container）は、メンバーが勝手に起こす・止めない（`.claude/roles/config.jsonc` の `infra`）。手元で試す口は、TPM が分けた帯から取り、動かしている口（`8826`）と重ならない物にする。docs と `ci/smoke-image.sh` の既定の `33826` は例なので、手元では帯の口を `GLOSSARY_VIEW_LISTEN`・`SMOKE_PORT` で渡す。
- 公開の repo。commit の文と PR の本文に session の link と『Generated with』の行を書かない。画面は、公開しない用語集も出す。試験・docs・写しのデータは作り物の用語だけにし、本物の用語集の名・用語・説明を repo に入れない。公開する写し（本・README・PR）は、作り物の上流に向けた画面から撮る。
- repo の字に、ほかの道具の名と、コンピューターを指す「機械」を書かない（`ci/check-wording.sh`。この file と `.claude/` は見ない）。全てを指す語は「全て」と書く。
