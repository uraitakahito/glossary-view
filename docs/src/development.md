# 開発

在るのは、絵の画面（WebAssembly（wasm）にして server に埋め込む。見方は星図・地図・流れ）と、それを配る server（アクセス制御・`/healthz`・glossary-server の読みと控え・一覧と用語の頁・絵の画面が読む `/api/catalog` と `/api/flow`）と、glossary-server の定義から作った呼ぶ側の crate と、芯（製品の名とバージョン・用語集と用語の控えの型・用語の結びを拾う計算・`/api/catalog` と `/api/flow` の答えの型）と、画面のブラウザの試験。

## 道具

Rust は `rustup` で入れる（Homebrew の `rust` は `rust-toolchain.toml` を読まない）。バージョンは `rust-toolchain.toml` が決め、この repo の中で `cargo` を打つと、そのバージョンと、絵の画面を WebAssembly にする時の target（`wasm32-unknown-unknown`）が入って使われる。

Rust のバージョンを上げる時は、`Containerfile` の build の段の image（`rust:<バージョン>-alpine`）の tag と digest も一緒に替える。この image は、Docker Hub でなく ECR Public（`public.ecr.aws/docker/library/rust`。Docker の公式の image の写し）から取る。digest は `docker buildx imagetools inspect public.ecr.aws/docker/library/rust:<バージョン>-alpine` の `Digest`。CI と release は、ECR Public が送り元の IP の月の上限（login 無しで 500 GB。GitHub の runner は IP を共用する）で断った時と、取り直しを使い切った時に、同じ digest を予備の `mirror.gcr.io/library/rust`（Google の、Docker Hub の公式の image の写し）から取って build する（`ci/pull-image.sh --build-args`）。予備は写し（cache）で、古い digest やまだ写していない digest を持たないことがあるので、替えたら `docker buildx imagetools inspect mirror.gcr.io/library/rust@<digest>` が同じ digest を返すかも見る。

CI と image の build が使う道具は、release の binary をバージョンと checksum で固定して置く。上げる時は、バージョンと checksum を一緒に替える。

| 道具 | 使う所 | 替える所 |
|---|---|---|
| cargo-deny | CI の job `advisories` | `.github/workflows/ci.yml` の `CARGO_DENY_VERSION` と `CARGO_DENY_SHA256`（checksum は、[cargo-deny の release](https://github.com/EmbarkStudios/cargo-deny/releases) に付いている `…-x86_64-unknown-linux-musl.tar.gz.sha256` の値） |
| gitleaks | CI の job `image` と release の `check`（秘密の走査） | `.github/workflows/ci.yml` と `.github/workflows/release.yml` の `GITLEAKS_VERSION` と `GITLEAKS_SHA256`（2 つの file を同じ値にする。checksum は linux arm64 の file の物） |
| mdbook | `docs.yml` の job `docs` | `.github/workflows/docs.yml` の `MDBOOK_VERSION` と `MDBOOK_SHA256`（checksum は linux x86_64 の file の物） |
| cargo-about | `Containerfile` の build の段（許しの文の一覧） | `Containerfile` のバージョンと、arch ごとの 2 つの digest（release の `*.sha256` の字） |
| wasm-bindgen の CLI | `ci/build-web.sh`（手元・CI の job `web` と `e2e`・`Containerfile` の build の段） | バージョンは `Cargo.lock` の crate の `wasm-bindgen` と同じ物を使う（違うと動かない）。crate のバージョンが上がったら、`ci/build-web.sh` の表（`sha_for`）に、そのバージョンの target ごとの digest を足す（[wasm-bindgen の release](https://github.com/wasm-bindgen/wasm-bindgen/releases) の `…tar.gz` を `shasum -a 256` で量り、並ぶ `…sha256sum` の値と同じことを見る）。表に無いバージョンは、取らずに止まる |
| Node・pnpm・Playwright | 画面のブラウザの試験（`e2e/`。CI の job `e2e`） | `e2e/.node-version`・`e2e/package.json` の `packageManager` と `@playwright/test`・`e2e/pnpm-lock.yaml` |

依存の crate は、公開から 2 日たっていないバージョンを新しく選ばない（`.cargo/config.toml`。`Cargo.lock` にあるバージョンは、そのまま使う）。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown -p glossary-view-screen -- -D warnings   # wasm の時だけ build する code（絵の画面のブラウザの入口）
cargo test --locked              # 絵の画面（wasm）は build せず、代わりの物を埋め込んだ server で流す。呼ぶ先は、試験の中の偽の glossary-server（crates/server/tests/common/glossary_server.rs。作り物の用語）
cargo test --locked -p glossary_server_client   # 定義の例から作った、呼ぶ側の crate の試験（既定の命令の外）
ci/gen.sh --check                # 取った定義が digest と合い、定義（model/）から作り直した crate が入れてある物と同じか（下の「呼ぶ先の定義」）
ci/check-wording.sh              # repo の字に、1 台の環境や人の手元を指す言い方と、コンピューターを指す「機械」と、ほかの道具の名が無いか
ci/test-check-wording.sh         # 上の見張りが、悪い例を当てるか
ci/test-docs-only.sh             # PR が文書だけを変えたかの判じ（ci/docs-only.sh。CI の job changes が使う）の試験
ci/test-docs-build.sh --with-mdbook   # 本の作りの検査（ci/docs-build.sh）の試験（偽の mdbook と、本物の mdbook で欠けた本の写し）
ci/test-pull-image.sh            # image の取りのやり直し（ci/pull-image.sh）の試験（偽の docker で打つ）
ci/test-push-image.sh            # release の image の置きのやり直し（ci/push-image.sh）の試験（偽の docker で打つ）
ci/test-check-release-version.sh # release の tag とバージョン・CHANGELOG.md の節の突き合わせ（ci/check-release-version.sh）の試験
ci/test-check-image-absent.sh    # 同じ tag の image が無いかの確かめ（ci/check-image-absent.sh）の試験（偽の docker で打つ）
ci/test-is-newest-release.sh     # release が名 latest も付けるかの判じ（ci/is-newest-release.sh）の試験
cargo deny --workspace check advisories licenses   # 依存の弱点と license（cargo-deny が要る。CI の job advisories）
ci/build-web.sh                  # 絵の画面を WebAssembly にして、server が埋め込む置き場に置く（下の「絵の画面を作る」）
(cd e2e && pnpm install --frozen-lockfile && pnpm test)   # 画面のブラウザの試験（下の「ブラウザの試験」。先に ci/build-web.sh）
ci/docs-build.sh                 # この本を作る（mdbook build docs。ERROR・WARN の行が出たら落とす）
shellcheck ci/*.sh               # ci/ の script の書き方
```

手元で起こして見る時の命令は、[動かす](run.md) の「手元で試す」にある。

## 置き場所

| 所 | 中身 |
|---|---|
| `crates/server/` | server（package `glossary-view`・binary `glossary-view-server`）。`src/main.rs` 起こす所（設定を読む・待ち受ける・起きた時の記録の行・止める合図）・`src/config.rs` 設定（待ち受ける所と、聞く先）・`src/guard.rs` アクセス制御（時間切れ・本文の上限も）・`src/errors.rs` 断る答えの形と字・`src/lib.rs` パス（`/healthz`・頁の道・`/api/catalog`・`/api/flow` と、層の重ね方）と CSP・時間切れ・本文の上限の値・`src/pages.rs` 頁（一覧・探した結果・用語 1 つ・無い頁・読めない時）を組む所・`src/words.rs` 頁の字（日本語と英語）と言語の選び方・`src/markdown.rs` 説明（Markdown）を HTML にする所（生の HTML・link の行き先・画像の扱い）・`src/web.rs` 頁と絵の画面が指す file を配るパス（`/app.css`・`/favicon.svg`・絵の画面の入口 `/stars`・`/map`・`/flow`・`/boot.js`・`/screen.js`・`/screen_bg.wasm`）・`src/sheet.rs` `/api/catalog`（控えを、絵に要る欄だけの JSON にする所）・`src/history.rs` 用語のバージョンの履歴と承認待ちの提案の控えと、`/api/flow`（上の答えに、バージョンの上がりと提案を足す所）・`src/licenses.rs` 許しの文のパス（`/licenses/<名>`）・`build.rs` build した絵の画面（無ければ代わりの物）を埋め込む支度・`src/upstream.rs` 呼ぶ先を呼ぶ決まり（`Host` の付け替え・待つ長さ・聞けなかった訳）・`src/upstream/glossary_server.rs` 読む操作と、答えを芯の型に写す所・`src/shelf.rs` 読んだ用語集と用語の控え（使う長さ・読み直せない時）・`tests/` server の試験（アクセス制御・`/healthz`・頁と絵の画面が指す file・許しの文・読みと控え・頁・`/api/catalog`・`/api/flow`。`tests/common/glossary_server.rs` は偽の glossary-server） |
| `crates/server/web-src/` | 頁と絵の画面が指す file（style の `app.css`・tab の印の `favicon.svg`・絵の画面の入口の HTML の `screen.html`・wasm を起こす script の `boot.js`）。server が binary に埋め込む。頁の HTML は `src/pages.rs` が組む。inline の script・`<style>`・`style` 属性は書かない（CSP が断る） |
| `crates/server/web/` | build した絵の画面（`screen.js`・`screen_bg.wasm`）。`ci/build-web.sh` が置く（2 つのうち 1 つでも無ければ、server は 2 つとも代わりの物を埋め込む）。**git には入れない** |
| `crates/screen/` | 絵の画面（package `glossary-view-screen`）。WebAssembly にして server が配る。wasm-bindgen と web-sys で、WebGL2 と HTML を直に使う。`src/web.rs` ブラウザの入口・`src/page.rs` HTML の字・`src/gl.rs` WebGL2 で描く所と、その shader の `src/glow.vert`・`src/glow.frag`（ここまでは wasm の時だけ build する）・`src/stars.rs` 星図の配置（星の場所と線）・`src/map.rs` 地図の割り付け（島と区画）・`src/flow.rs` 流れの割り付け（帯・点・時刻の目盛り）・`src/paint.rs` 描く物の一覧・`src/state.rs` 画面の状態・`src/list.rs` 横の一覧の中身と、選んだ用語の字・`src/words.rs` 字（日本語と英語）。見え方は [画面](screen.md) の「絵の画面」・「星図」・「地図」・「流れ」 |
| `crates/core/` | 芯（package `glossary-view-core`）。製品の名（`NAME`）とバージョン（`VERSION`）・用語集と用語の控えの型と、用語どうしの結び（`src/catalog.rs`）・用語の説明の link から、指す用語の名を拾う計算（`src/links.rs`）・絵の画面が読む答え（`/api/catalog`・`/api/flow`）の型（`src/sheet.rs`）。HTTP・時計・file には触れない物だけを置く。server と絵の画面が使う（wasm でも build する） |
| `crates/glossary-server-client/` | glossary-server を呼ぶ側の crate（package `glossary_server_client`）。`model/` の定義から `ci/gen.sh` が作った物で、**手で直さない**。server が使う |
| `model/` | 呼ぶ先の定義（Smithy）。`glossary-server/` は、glossary-server の release の tag の `model/model/` から取った物（`ci/gen.sh` が digest で固める）、`smithy-build.json` は呼ぶ側の crate だけを作る設定、`smithy-lock.json` は生成器とその依存の jar の一覧（`ci/gen.sh --lock` が書く）。`build/` は `ci/gen.sh` が作る時の作業の folder（git には入れない） |
| `e2e/` | 画面のブラウザの試験（Playwright。下の「ブラウザの試験」）。`stub.mjs` 作り物の上流（偽の glossary-server。作り物の用語集 3 つと用語 8 つ・バージョン 9 つ・提案 3 つ。手元で画面を見る時にも使う）・`playwright.config.ts` 設定・`tests/` 試験 |
| `ci/` | CI と手元で流す script（下の表） |
| `licenses/` | image の `/licenses` に写す、手で書いた許しの文（static に入る musl libc の `musl-COPYRIGHT` と、LICENSE の file も authors も持たない crate の著作権の行の `third-party-holders.txt`） |
| `about.toml`・`about.hbs` | 第三者の crate の許しの文の一覧を作る cargo-about の設定と形 |
| `deny.toml` | cargo-deny の設定（見る target・許す license）。許す license を足す時は、`about.toml` の `accepted` にも同じ並びで足す |
| `Containerfile`・`.dockerignore` | image の作り方と、build の中に入れる物（[release を出す](release.md) の「image に入る物」） |
| `docs/` | この本（mdBook） |

バージョンは、root の `Cargo.toml` の `[workspace.package]` の `version` だけに書く（上げ方は [release を出す](release.md)）。

## 絵の画面を作る

絵の画面（`crates/screen`）は、`ci/build-web.sh` が WebAssembly にして `crates/server/web/` に置き、その後に build した server（`crates/server/build.rs`）が埋め込む。

```sh
ci/build-web.sh                                     # crates/server/web/ に screen.js と screen_bg.wasm を置き、大きさを出す
cargo build --locked --bin glossary-view-server     # 上の 2 つを埋め込んだ server
```

- `cargo build` だけでは、絵の画面は新しくならない。`crates/screen` を変えたら、`ci/build-web.sh` から流し直す。
- `crates/server/web/` の 2 つのうち 1 つでも無ければ、server は代わりの物（起こすと訳を投げる JavaScript と、中身の無い wasm）を埋め込む。だから `cargo test`・`cargo clippy` は、wasm の道具が無くても通る。どちらを埋め込んだかは `/healthz` の `web`（`built` か `placeholder`）に出る。代わりの物に戻す時は、`crates/server/web/` を消して build し直す。
- build した画面を埋め込んだ server の試験は、`GLOSSARY_VIEW_EXPECT_WEB=built cargo test --locked -p glossary-view`（代わりの物が埋め込まれていたら落ちる。CI の job `web`）。
- wasm-bindgen の CLI は、script が取って `~/.cache/glossary-view-wasm-bindgen/`（`XDG_CACHE_HOME` が在れば、その下）に置き、使うたびに digest を見る。手元の CLI を使う時は、環境変数 `WASM_BINDGEN` に path を渡す（バージョンが `Cargo.lock` と違えば止まる）。
- script が要る物: `cargo`（rustup）・`curl`・`tar`・`gzip`・`shasum` か `sha256sum`。wasm-opt は掛けない。

## ブラウザの試験

`e2e/` は、画面（一覧・用語の頁・絵の画面）を本物のブラウザ（Playwright の Chromium）で開く試験。作り物の上流（`e2e/stub.mjs`）と、同じ commit の `glossary-view-server` を、それぞれ `127.0.0.1:0` で起こし、起きた行の `listen=` から port を読んで向ける（`e2e/playwright.config.ts`）。ほかのサービスは要らない。

```sh
ci/build-web.sh
cd e2e
pnpm install --frozen-lockfile
pnpm exec playwright install --only-shell chromium   # 初めの 1 度と、Playwright のバージョンを上げた時
pnpm test
```

- 初めに、起こした server が絵の画面を埋め込んだ物か（`/healthz` の `web` が `built`）を見る（`tests/ready.setup.ts`）。違えば、ほかの試験は流れない。
- 作り物の上流の答えは、決まった作り物の用語（用語集 3 つ・用語 8 つ・結び 7 本・バージョン 9 つ・承認待ちの提案 2 つ）。試験は数を決め打ちで見るので、`stub.mjs` の用語を変えたら、`tests/screen.spec.ts` の数も合わせる。
- Node のバージョンは `e2e/.node-version`、依存は `e2e/pnpm-lock.yaml` のとおりで、公開から 2 日たっていないバージョンは入れない（`e2e/pnpm-workspace.yaml`）。
- 絵の画面の今の状態は、`document.body` の `data-` の欄で読む（起きたら `data-state` が `ready`）。console の誤り・script の例外・CSP の違反は、`tests/helpers.ts` の `collectProblems` で集める。
- 試験はやり直さず（時々落ちる試験を隠さない）、1 つずつ順に流す。
- 公開の文書・README・PR に載せる写しは、作り物の上流に向けた画面から撮る。

| 環境変数 | 中身 |
|---|---|
| `GLOSSARY_VIEW_E2E_SERVER` | 起こす server の binary（`e2e/` からの path か、絶対の path）。無ければ、`cargo build` してから `target/debug/glossary-view-server` を使う |
| `GLOSSARY_VIEW_E2E_CHANNEL` | 入っているブラウザを使う時の名（`chrome` など）。無ければ Playwright の Chromium |
| `GLOSSARY_VIEW_E2E_PORT`・`GLOSSARY_VIEW_E2E_STUB_PORT` | server と作り物の上流が取った port。設定の file が起きた行から読んで置く物で、手では渡さない |

## ci/ の script

| file | 中身 |
|---|---|
| `build-web.sh` | 絵の画面（`crates/screen`）を WebAssembly にし、wasm-bindgen で `crates/server/web/` に置く（`screen.js`・`screen_bg.wasm`）。wasm-bindgen の CLI は、`Cargo.lock` のバージョンの release の binary を、表の digest と突き合わせて取る |
| `check-wording.sh`・`test-check-wording.sh` | 字の見張りと、その試験 |
| `gen.sh` | 定義を呼ぶ先の tag から取り直し（digest で見る）、呼ぶ側の crate（`crates/glossary-server-client/`）を作り直す。`--check` は取りに行かずに、入れてある定義を digest で見て、作り直した crate を入れてある物と比べる。`--lock` は `model/smithy-lock.json` を作り直す |
| `upstream.env` | 定義を取った glossary-server のバージョン（`GLOSSARY_SERVER_VERSION`。tag は `v<バージョン>`）。`gen.sh` が読む |
| `docs-build.sh`・`test-docs-build.sh` | この本を `mdbook build docs` で作り、ERROR・WARN の行が出たら落とす（mdbook は `\{{#include …}}` の先が無くても exit 0 で終わる。SUMMARY.md の章の file が無い時は、`book.toml` の `create-missing = false` で mdbook が落ちる）と、その試験 |
| `docs-only.sh`・`test-docs-only.sh` | PR が文書（`README.md` と `docs/` の下）だけを変えたかの判じと、その試験 |
| `pull-image.sh`・`test-pull-image.sh` | `Containerfile` の元の image と、release で置いた image を、digest で取る（取り損ねたら、取りだけをやり直す。元の image は、ECR Public が断ったら予備から取る）と、その試験 |
| `check-image.sh`・`check-licenses.sh`・`scan-binary.sh`・`image-contents.txt`・`strings-deny.txt`・`strings-allow.txt` | 出す image に入ってよい物だけが入っているか（中身の一覧・設定・許しの文の一覧・秘密の走査） |
| `smoke-image.sh` | image が空の image の中で起き、`/healthz` に答え（`web` が `built`）、頁（聞く先が無いので、読めない時の頁）と頁が指す file・build した絵の画面（`/stars`・`/map`・`/flow` と、その script と wasm）・許しの文（`/licenses/`）を配り、`/api/catalog` と `/api/flow` がつながらない訳を返し（503）、断るべき物を断り、止める合図で 0 で終わり、起こし直せるか（手元で流す時は、ほかの試しと口が重ならないよう、空いている口を `SMOKE_PORT` で渡す。既定は `33826`） |
| `check-release-version.sh`・`test-check-release-version.sh` | tag のバージョンが、`Cargo.toml` のバージョンと `CHANGELOG.md` の節（`## <バージョン>`）と合うか（release の workflow が使う）と、その試験 |
| `is-newest-release.sh`・`test-is-newest-release.sh` | その tag が、rc でないバージョンのうちいちばん新しいか（`latest` を付けるかの判じ）と、その試験 |
| `check-image-absent.sh`・`test-check-image-absent.sh` | そのバージョンの image がまだ registry に無いか（同じバージョンを 2 度置かない）と、その試験 |
| `push-image.sh`・`test-push-image.sh` | release の image を registry に置く（ghcr.io が「unknown blob」などで断ったら、置くだけをやり直す）と、その試験 |

## CI が流す job

| job | 中身 |
|---|---|
| `changes` | PR が文書だけを変えたかを判じる。文書だけなら、`web`・`e2e`・`image`・`advisories` を飛ばす |
| `test` | fmt・clippy（native と wasm）・`cargo test --locked`・呼ぶ側の crate の試験（`cargo test --locked -p glossary_server_client`）・字の見張り・ci の script の試験 |
| `model` | 取った定義が digest と合い、定義から作り直した crate が入れてある物と同じか（`ci/gen.sh --check`）。Smithy の CLI の zip と生成器の jar は cache に置き、戻した物も毎回 digest と sha1 で見る |
| `web` | 絵の画面を build し、それを埋め込んだ server の試験を流す（`/healthz` の `web` が `built`） |
| `e2e` | arm64 の runner で、絵の画面を build し、それを埋め込んだ server（debug）を、作り物の上流（`e2e/stub.mjs`）に向けて起こし、Chromium で画面の試験を流す（落ちたら、報告と写しを残す） |
| `image` | arm64 の runner で `Containerfile` から image を作り（build の段で、絵の画面も作って埋め込む）、`ci/check-image.sh` と `ci/smoke-image.sh` で見る。元の image は `ci/pull-image.sh` で先に取る（ECR Public から。断られたら予備の `mirror.gcr.io` から。Docker Hub からは取らない） |
| `advisories` | cargo-deny で、依存の弱点と license を見る（PR ごとと、週に 1 度） |

## 呼ぶ先の定義

glossary-view は自分の定義を持たず、glossary-server の定義（Smithy）から作った呼ぶ側の crate で読む（呼ぶのは server だけ。ブラウザは glossary-server に聞かない。絵の画面は、同じ源の `/api/catalog` と `/api/flow` だけを読む）。

- 定義（`model/glossary-server/`）は、glossary-server の release の tag（バージョンは `ci/upstream.env`。今は `0.2.0`）の `model/model/` の file（`glossary-server.smithy`）を、1 byte も変えずに取った物。file ごとの digest は `ci/gen.sh` の `PINS` に固めてあり、`ci/gen.sh --check` は取りに行かずに、入れてある file を digest で見る。固めた file のほかの物が folder に在っても落ちる。
- 生成した crate（`crates/glossary-server-client/`）は repo に入れ、**手で直さない**。workspace の member だが、既定の命令（`default-members`）の外で、clippy は掛けない（server の crate が引くと `cargo clippy` も見るので、`ci/gen.sh` が `lib.rs` の頭に `#![allow(clippy::all)]` を足す）。fmt は `ci/gen.sh` が `rust-toolchain.toml` の rustfmt で整えた物を、`cargo fmt --all --check` が見る。試験（定義の例から作った物）は、`cargo test --locked -p glossary_server_client` と名指して流す。
- `ci/gen.sh` は、作った crate の `Cargo.toml` の既定の features から TLS の client（`rustls`・`default-https-client`）を外し、`publish = false` を足す（呼ぶのは `http://` だけ。HTTP の client は server が渡す）。
- 生成器のバージョンは `model/smithy-build.json`（Maven の物）と `ci/gen.sh`（Smithy の CLI の `SMITHY_VERSION` と digest）に書く（Smithy の CLI はバージョンと digest を固めて取る・Maven の物は公開から 2 日たった物だけ・jar は `model/smithy-lock.json` の一覧と sha1 で取る）。Smithy の CLI のバージョンは、`model/smithy-build.json` の trait の package のバージョンと同じにする。`ci/gen.sh` が要る物: `curl`（8.1 から）・`unzip`・`jq`・`shasum` か（`sha256sum` と `sha1sum`）・`rustfmt`。Java は要らない（Smithy の CLI が同梱する）。
- 定義の注には、呼ぶ先の文書の字が入るので、`model/glossary-server/` と、作った crate は、字の見張り（`ci/check-wording.sh`）の外に置く。
- server が呼ぶのは、読む操作 4 つだけ（`ListGlossaries`・`ListTerms`・`ListTermRevisions`・`ListProposals`。次のページが無くなるまで読む。後ろの 2 つは、流れの答えだけが使う）。token は送らない（この 4 つは、認証が要らない）。提案は、承認待ちの物だけを読み、番号・種類・出した時刻だけを使う（提案した人・訳・中身は、控えにも答えにも入れない）。用語のバージョンの履歴は、用語のバージョンが上がった時だけ読み直す（`crates/server/src/history.rs`）。生成した client は、答えに無い要る欄を空の字・1970-01-01・0 で埋めるので、server が名の形・時刻・数を確かめ、合わなければ読めない答えとする（`crates/server/src/upstream/glossary_server.rs`）。

### 呼ぶ先のバージョンを上げる時

1. `ci/upstream.env` の `GLOSSARY_SERVER_VERSION` を替える。
2. その tag の `model/model/` の file の sha256 を取り、`ci/gen.sh` の `PINS` の digest を替える（file が増えた・減った時は、行も合わせる）。
3. `ci/gen.sh` を流す（tag から定義を取り直し、digest を見て、crate を作り直す）。取った定義と作り直した crate を、同じ commit に入れる。
4. `model/smithy-build.json` の Maven の依存か取り先を変えた時（呼ぶ先の生成器のバージョンに合わせる時など）は、`ci/gen.sh --lock` で `model/smithy-lock.json` を作り直し、一緒に commit する。
5. `cargo test --locked` と `cargo test --locked -p glossary_server_client` と `ci/gen.sh --check` を流し、PR を出す。答えの形が変わっていれば、芯の型（`crates/core/src/catalog.rs`）・写す所・偽の glossary-server も同じ PR で直す。

## 用語の結び

用語どうしの結びは、glossary-server の欄には無い。用語の説明（Markdown）の中の link から拾う（`crates/core/src/links.rs`）。

- 拾うのは inline の link（`[字](行き先)`）だけ。行き先が、用語の頁（`/glossary/<用語集の名>.<用語の名>`）か、本の用語集の頁（`…/<用語集の名>/glossary.html#<用語の名>`・`…/<用語集の名>/glossary/#<用語の名>`）の形なら、その用語への結びと読む。origin（`http://…`・`https://…`）は、在っても無くてもよい。
- 結びには向きが在る（説明に link を書いた用語 → 指された用語）。自分を指す link と、読んだ用語の中に無い用語を指す link は結ばない。同じ 2 つの用語の間は、向きごとに 1 本。

release の tag（`v*`）では `release.yml` が image を置き、release を作る（手順は [release を出す](release.md)）。

この本は `docs.yml` が作る。job `docs` が `ci/docs-build.sh` で作り（PR と main では作れるかと、欠けた本で落ちるかを見るだけ）、release の tag と手動の起動では、job `deploy` が GitHub Pages に出す。
