# glossary-view

用語集（glossary）の画面。正本を持つ glossary-server の API から読む（glossary-server は別の Rust の server。Smithy の restJson1。手元では `http://127.0.0.1:8815`、container からは `http://glossary-server.box:8080` に `Host: 127.0.0.1` を付けて）。読むだけで、直す・承認する操作は持たない。課題は GLOSSARY-3。作りは resource-scheduler-view を雛形に写した。

## 作り

- `crates/server`: 画面を配る server（package `glossary-view`・binary `glossary-view-server`）。アクセス制御（断る答えの形は `src/errors.rs`）・`/healthz`・代わりの画面の file（`web-src/`）。glossary-server を呼ぶ所と、一覧・用語の頁は、まだ無い。data も鍵も token も持たない。
- `crates/core`: server と画面の両方が使う物（今は名と版だけ）。HTTP・時計・file に触れない。wasm でも build できる物だけを置く。
- 設定は `GLOSSARY_VIEW_LISTEN`（既定 `127.0.0.1:8826`）だけ。

## 見方と段

- 見方: 一覧（`/`。入口。検索付き）・用語 1 つの頁（`/glossary/<用語集の名>.<用語の名>`）・星図（`/stars`。用語を星、説明の中の用語への link を線に描く）・地図（`/map`。用語集を島、用語を区画に描く）・流れ（`/flow`。版の上がりと承認待ちの提案を時間の軸に描く）。
- 一覧と用語の頁は、server が HTML を組んで返す（script も wasm も要らない）。用語の頁の path は、ほかの道具が `<この画面の URL>/glossary/<項>` の形で link を張るので、変えない。
- 星図・地図・流れは 1 つの wasm（`crates/screen`。wasm-bindgen と web-sys で WebGL2 を直に使い、shader は GLSL ES 3.00。egui・wgpu は使わない）で描き、字・一覧・押す物は canvas に重ねた HTML。
- 段: 骨（今）→ 読み（Smithy の定義から呼ぶ側の crate・glossary-server の読みと控え・説明の link から用語の結びを拾う計算・作り物の上流）→ 頁と一覧（HTML・Markdown の出し方・e2e）→ v0.1.0（共有の `8826` に起こす）→ 絵の土台（wasm の画面の骨・見方の tab・`ci/build-web.sh`）→ 星図 → v0.2.0 → 地図 → 流れ → v0.3.0。段ごとに、要る物（読む道・部品・試験）をその段で足す。先の段の物を先に置かない。
- 共有の glossary-server（`8815`）には、読むだけの要求（GET）だけを当てる。

## 決まり

- push は `roster push`。worktree は `../glossary-view-worktrees/<branch の / を - に>` に置く。merge は squash だけ。
- macOS の runner は使わない。
- action は commit の SHA で、image は digest で留める。image は Docker Hub でなく ECR Public か quay.io から取る（CI と release の元の image だけ、ECR Public が断った時と取り直しを使い切った時に、同じ digest を `mirror.gcr.io` から取る。`ci/pull-image.sh --build-args`）。
- 共有の環境（動かしている `glossary-view` の container）は、メンバーが勝手に起こす・止めない（`.claude/roles/config.jsonc` の `infra`）。手元で試す口は、TPM が分けた帯から取り、動かしている口（`8826`）と重ならない物にする。docs と `ci/smoke-image.sh` の既定の `33826` は例なので、手元では帯の口を `GLOSSARY_VIEW_LISTEN`・`SMOKE_PORT` で渡す。
- 公開の repo。commit の文と PR の本文に session の link と『Generated with』の行を書かない。画面は、公開しない用語集も出す。試験・docs・写しのデータは作り物の用語だけにし、本物の用語集の名・用語・説明を repo に入れない。公開する写し（本・README・PR）は、作り物の上流に向けた画面から撮る。
- repo の字に、ほかの道具の名と、コンピューターを指す「機械」を書かない（`ci/check-wording.sh`。この file と `.claude/` は見ない）。全てを指す語は「全て」と書く。
