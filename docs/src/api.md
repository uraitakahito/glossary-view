# 画面が読む API

今は頁と一覧の段で、在る道は `/healthz`・一覧（`/`）・用語 1 つの頁（`/glossary/<項>`）と、頁が指す file 2 つ。頁は、server が glossary-server を読んで（[開発](development.md) の「呼ぶ先の定義」）、HTML を組んで返す。画面のための JSON の道は、まだ無い（絵の段で足す）。

どの道も `GET`（と `HEAD`）だけで、アクセス制御の層（下の節）を通る。

| 道 | 中身 |
|---|---|
| `GET /healthz` | glossary-view 自身が生きているか（版・今の時刻）。glossary-server には聞かない |
| `GET /` | 一覧の頁（HTML。[画面](screen.md)）。`?q=<字>` が在れば、探した結果 |
| `GET /glossary/<項>` | 用語 1 つの頁（HTML）。`<項>` は `<用語集の名>.<用語の名>` |
| `GET /app.css` | 頁の style |
| `GET /favicon.svg` | tab の印 |

- ここに無い道は 404 の頁（HTML。`/index.html`・`/healthz/` も）。アクセス制御は、無い道の前でも効く。
- `HEAD` は、`GET` と同じ状態と header で、本文だけが無い。
- `Accept-Encoding: gzip` の付いた問いには、道の答え（`/healthz` の JSON・頁・頁が指す file）を gzip で返す。アクセス制御の層が断る答えは縮めない。
- どの答えにも（断る答えにも）、`X-Content-Type-Options: nosniff` と `Referrer-Policy: no-referrer` を付ける。

## `GET /healthz`

```json
{"now":"2027-01-01T00:00:00Z","status":"ok","version":"0.1.0"}
```

- 欄は 3 つだけ。`status` はいつも `ok`、`version` は起きている版、`now` は答えた時刻（UTC。RFC 3339）。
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

## 頁が指す file

`/app.css`・`/favicon.svg` は、server の binary に埋め込んだ file を返す。

| 道 | 型 |
|---|---|
| `/app.css` | `text/css; charset=utf-8` |
| `/favicon.svg` | `image/svg+xml` |

- どちらも `Cache-Control: no-cache` と `ETag`（中身の SHA-256 の頭の 8 byte を 16 進にして `"` で囲んだ字）を付ける。`If-None-Match` が合えば、本文の無い 304 を返す（弱い印 `W/` は外して比べ、`*` はどれにも合う）。ブラウザは毎回確かめ、変わっていなければ本文を取り直さない。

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
