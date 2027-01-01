# 画面が読む API

在る道は `/healthz`・一覧（`/`）・用語 1 つの頁（`/glossary/<項>`）・絵の画面の入口（`/stars`・`/map`・`/flow`）・絵の画面が読む `/api/catalog` と `/api/flow`・頁と絵の画面が指す file・絵の画面と一緒に配る物の許しの文（`/licenses/<名>`）。頁は、server が glossary-server を読んで（[開発](development.md) の「呼ぶ先の定義」）、HTML を組んで返す。絵の画面は、ブラウザの中の WebAssembly が `/api/catalog`（流れは `/api/flow`）を読んで描く。

どの道も `GET`（と `HEAD`）だけで、アクセス制御の層（下の節）を通る。

| 道 | 中身 |
|---|---|
| `GET /healthz` | glossary-view 自身が生きているか（バージョン・今の時刻・埋め込んだ絵の画面の種類）。glossary-server には聞かない |
| `GET /` | 一覧の頁（HTML。[画面](screen.md)）。`?q=<字>` が在れば、探した結果 |
| `GET /glossary/<項>` | 用語 1 つの頁（HTML）。`<項>` は `<用語集の名>.<用語の名>` |
| `GET /stars`・`GET /map`・`GET /flow` | 絵の画面の入口（HTML。星図・地図・流れ。同じ HTML で、見方は画面が path から決める） |
| `GET /api/catalog` | 絵の画面が読む JSON（用語集・用語・結び） |
| `GET /api/flow` | 流れが読む JSON（上の答えに、バージョンの上がりと承認待ちの提案を足した物） |
| `GET /app.css` | 頁と絵の画面の style |
| `GET /favicon.svg` | tab の印 |
| `GET /boot.js`・`/screen.js`・`/screen_bg.wasm` | 絵の画面を起こす script と、WebAssembly |
| `GET /licenses/<名>` | 絵の画面と一緒に配る物の許しの文 |

- ここに無い道は 404 の頁（HTML。`/index.html`・`/healthz/`・`/stars/`・`/flow/` も）。アクセス制御は、無い道の前でも効く。
- `HEAD` は、`GET` と同じ状態と header で、本文だけが無い。
- `Accept-Encoding: gzip` の付いた問いには、道の答え（`/healthz`・`/api/catalog`・`/api/flow` の JSON・頁・配る file）を gzip で返す。アクセス制御の層が断る答えは縮めない。
- どの答えにも（断る答えにも）、`X-Content-Type-Options: nosniff` と `Referrer-Policy: no-referrer` を付ける。

## `GET /healthz`

```json
{"now":"2027-01-01T00:00:00Z","status":"ok","version":"0.1.0","web":"built"}
```

- 欄は 4 つだけ。`status` はいつも `ok`、`version` は起きているバージョン、`now` は答えた時刻（UTC。RFC 3339）、`web` は埋め込んだ絵の画面が build した物（`built`）か、代わりの物（`placeholder`。画面を作らずに server を build した時）か。release の image は、いつも `built`。
- 型は `application/json`。
- 見るのは glossary-view 自身だけ。glossary-server が止まっていても `ok` を返す。

## 頁（`/` と `/glossary/<項>`）

server が、控え（glossary-server から読んだ全ての用語集と用語。10 秒は読み直さない）から HTML を組んで返す。中身は [画面](screen.md)。

| 時 | 状態 | 出る物 |
|---|---|---|
| 読めた | 200 | 一覧・探した結果・用語の頁 |
| 用語が無い（`/glossary/<項>` の `<項>` が控えに無い） | 404 | 「まだ取り込まれていません」の頁 |
| `<項>` が名の形（`<用語集の名>.<用語の名>`。どちらも英小文字・数字・`-`）でない | 404 | 名の形を書いた頁（glossary-server には聞かない） |
| 道が無い | 404 | 「頁はありません」の頁（glossary-server には聞かない） |
| glossary-server を読めず、前の控えも無い | 503 | 読めない訳（つながらない・時間の内に答えない・誤りを返した（状態の数）・答えを読めない）を書いた頁 |
| glossary-server を読み直せないが、前の控えが在る | 200（無い用語は 404） | 前の控えの中身と、頁の頭に読み直せない訳（無い用語の 404 の頁にも出す） |

- 型は `text/html; charset=utf-8`。`Cache-Control: no-cache`（`ETag` は付けない）。
- 言語は、要求の `Accept-Language` に並んだ言語のうち、初めに出る日本語（`ja`）か英語（`en`）。重み（`q`）は読まない。どちらも無ければ日本語。答えに `Vary: Accept-Language` と `Content-Language` を付ける。用語の名・表示名・説明は、glossary-server の字のまま（訳さない）。
- `?q=<字>` は、空白で分けた語の全てを、名・表示名・同義語・説明のどれかに含む用語を返す（英字の大文字・小文字は問わない）。読むのは初めの `q` だけで（2 つ目からは読まない）、200 字まで。空の字・読めない字（UTF-8 でない `%XX`）は、一覧を返す。
- 読めない訳に、聞く先の URL と、glossary-server の答えの本文は出さない。
- 頁の答えには、次の CSP を付ける。script と通信は許さない（頁は script を持たず、どこにも聞かない）。form は、探す欄（同じ源の `GET /`）だけ。

  ```text
  default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'
  ```

- 絵の画面の入口（`/stars`・`/map`）の答えだけは、同じ源の script と通信を足した CSP を付ける。`'wasm-unsafe-eval'` は、絵の画面の WebAssembly を組んで動かすことだけを許す（JavaScript の `eval` と、inline の script・`<style>`・`style` 属性は許さない）。

  ```text
  default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'
  ```

## `GET /api/catalog`

絵の画面が読む。控え（頁と同じ物）の用語集・用語・結びを、絵に要る欄だけにして返す。

```json
{
  "glossaries": [{"name": "example", "displayName": "見本"}],
  "terms": [{"fqn": "example.sample-term", "glossary": 0, "displayName": "見本の用語", "excerpt": "説明の初めの段落の字。", "length": 120, "updatedAt": 1798243200000}],
  "links": [[0, 0]],
  "stale": null
}
```

- `glossaries` は名の順、`terms` は `fqn`（`<用語集の名>.<用語の名>`）の順。`terms[].glossary` は、`glossaries` の中の番号（0 から）。
- `terms[].excerpt` は、説明の初めの段落の字（飾りと link を外した字。160 字まで。越えたら `…`）。全文は、用語の頁で読む。
- `terms[].length` は、説明の全文の字の数。`terms[].updatedAt` は、今のバージョンになった時刻（UNIX のミリ秒）。地図が、区画の広さと色に使う。
- `links` は、説明の中の link から拾った結び（[開発](development.md) の「用語の結び」）。`[指す用語, 指される用語]` で、どちらも `terms` の中の番号。
- `stale` は、glossary-server を読み直せず、前の控えを返した時だけ入る。読めなかった訳で、`{"trouble": "<種類>", "status": <数か null>}`。`trouble` は `unreachable`（つながらない）・`slow`（時間の内に答えない）・`returned`（誤りを返した。`status` に HTTP の状態）・`unreadable`（答えを読めない）。
- 控えが 1 度も読めていない時は 503 で、本文は上の訳だけ（`{"trouble": …, "status": …}`）。
- 型は `application/json`。`Cache-Control: no-cache`。

## `GET /api/flow`

流れが読む。`/api/catalog` と同じ答えに、欄を 2 つ足す。

```json
{
  "glossaries": [{"name": "example", "displayName": "見本"}],
  "terms": [{"fqn": "example.sample-term", "glossary": 0, "displayName": "見本の用語", "excerpt": "説明の初めの段落の字。", "length": 120, "updatedAt": 1798243200000}],
  "links": [[0, 0]],
  "stale": null,
  "steps": [{"term": 0, "version": "0.1", "at": 1798243200000, "source": "import", "deleted": false}],
  "pending": [{"glossary": 0, "term": 0, "kind": "term_update", "at": 1798416000000}]
}
```

- `steps` は、バージョンの上がり。用語ごとに古い順で、用語は `terms` の順。`term` は `terms` の中の番号、`version` はバージョン、`at` はそのバージョンになった時刻（UNIX のミリ秒）、`source` はでき方（glossary-server の字のまま。`import`・`proposal`）、`deleted` は消した時のバージョンか。どの用語にも、バージョンが 1 つは在る。
- `pending` は、承認待ちの提案（出した時刻の順）。`glossary` は `glossaries` の中の番号、`term` は `terms` の中の番号（今の用語に無い用語への提案と、用語集への提案では `null`）、`kind` は提案の種類（glossary-server の字のまま。`term_create`・`term_update` など）、`at` は出した時刻。提案した人・訳・中身は出さない。
- バージョンの履歴は、用語ごとに glossary-server から読み、用語のバージョンが上がった時だけ読み直す。承認待ちの提案は 10 秒だけ控える。1 度の答えで glossary-server を読むのは、問い合わせが来た時から数えて 4 秒まで（用語集と用語の控えの読み直しも入れる）。読み切れない・読めない時は、読めた所までを返し、`stale` に訳を入れる（続きは、次の答えで読む）。履歴をまだ読めていない用語は、今のバージョン 1 つだけ（`source` は空の字）。
- 用語集と用語の控えが 1 度も読めていない時の 503・型・`Cache-Control` は、`/api/catalog` と同じ。

## 配る file

server の binary に埋め込んだ file を返す。`/screen.js` と `/screen_bg.wasm` は、画面の crate を build した物（[開発](development.md) の「絵の画面を作る」）。

| 道 | 型 |
|---|---|
| `/app.css` | `text/css; charset=utf-8` |
| `/favicon.svg` | `image/svg+xml` |
| `/stars`・`/map`・`/flow` | `text/html; charset=utf-8` |
| `/boot.js`・`/screen.js` | `text/javascript; charset=utf-8` |
| `/screen_bg.wasm` | `application/wasm` |

- どれも `Cache-Control: no-cache` と `ETag`（中身の SHA-256 の頭の 8 byte を 16 進にして `"` で囲んだ字）を付ける。`If-None-Match` が合えば、本文の無い 304 を返す（弱い印 `W/` は外して比べ、`*` はどれにも合う）。ブラウザは毎回確かめ、変わっていなければ本文を取り直さない。

## `GET /licenses/<名>`

絵の画面（WebAssembly）には、第三者の crate と Rust の std の code が入る。その許しの文を、image の `/licenses` から読んで返す（image の外で起こした時は 404）。

| 名 | 型 | 中身 |
|---|---|---|
| `glossary-view-web.third-party.txt` | `text/plain; charset=utf-8` | 絵の画面に入る crate の一覧と、許しの文 |
| `rust-std-COPYRIGHT.html` | `text/html; charset=utf-8` | Rust の std と、その依存の許しの文。頁より狭い CSP（`default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'`）で返す |

- ほかの名は 404（名から path を組み立てない）。server の binary だけに入る物の一覧は、image の `/licenses` にだけ置く。

## アクセス制御

host（glossary-view を動かす環境）の中からの、読む要求だけを受ける。どの道の前にも（無い道の前にも）掛かる。

| 断る時 | 状態 | 型 | `code` |
|---|---|---|---|
| `Host` が `127.0.0.1`・`localhost` でない（port は問わない） | 403 | `Forbidden` | `errors.host` |
| `GET`・`HEAD` のほかの要求に `Origin` が付いている | 403 | `Forbidden` | `errors.origin` |
| `GET`・`HEAD` のほかの要求（`Origin` が無い） | 405 | `MethodNotAllowed` | `errors.method` |
| 本文が 2 MiB を超える | 413 | `PayloadTooLarge` | `errors.tooLarge` |
| 本文を読めない（送り手が途中で切った、など） | 400 | `SerializationException` | `errors.unreadableBody` |
| 答えの頭までに 5 秒を超える | 503 | `Unavailable` | `errors.tooSlow.seconds` |

- 見る順は、`Host` → `Origin` と method → 時間切れ → 本文の上限。
- 405 の答えには `Allow: GET, HEAD` を付ける。書く道は無い。
- `Host`・`Origin`・method で断った要求は、記録（stdout）に 1 行残す（訳・method・道・`Host`・`Origin`）。問い合わせごとの行は出さない。

## 断る答えの形

アクセス制御の層が断る答えは、header `X-Amzn-Errortype` に型の名を付け、本文を JSON の `{"message":…,"code":…,"values":{…}}` にする（型は `application/json`）。`message` は日本語の字、`code` はその字の鍵、`values` は差し込む値（無ければ空）。

```json
{"code":"errors.host","message":"Host は 127.0.0.1 か localhost だけを受ける","values":{}}
```

```json
{"code":"errors.tooLarge","message":"本文は 2 MiB まで","values":{"n":2}}
```

無い道の 404 と、glossary-server を読めない時の 503 は、この形でない（HTML の頁）。アクセス制御の時間切れの 503（`Unavailable`）は、この形。
