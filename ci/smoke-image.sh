#!/usr/bin/env bash
# image が、空の image の中で起き、/healthz に答え、外の Host と browser からの書き込みを断り、
# 入口の HTML（/）が CSP の決まりどおりに出て、止める合図で自分から終わり、起こし直しても答えるかを見る。
# 使い方: ci/smoke-image.sh <image>
# container の名は smoke-glossary-view で始める（動いている glossary-view の設定の守りの match（--name glossary-view など）に当てないため）。
# 手元で流す時は、名と port を SMOKE_NAME・SMOKE_PORT で替えられる（既定は smoke-glossary-view と 33826。
# 動いているサービスの port（8826）とは別の port にする）。
set -euo pipefail

usage='使い方: ci/smoke-image.sh <image>'
image=${1:?$usage}
if [ $# -ne 1 ]; then
  echo "$usage" >&2
  exit 2
fi
name=${SMOKE_NAME:-smoke-glossary-view}
port=${SMOKE_PORT:-33826}
url=http://127.0.0.1:$port
tmp=${RUNNER_TEMP:-/tmp}

ng() {
  echo "NG: $*" >&2
  exit 1
}
up() {
  for _ in $(seq 1 40); do
    if curl -fsS "$url/healthz"; then return; fi
    sleep 0.5
  done
  return 1
}
# 後片付け: container を消す（落ちた時は、消す前に log を出す）。
cleanup() {
  if docker inspect "$name" >/dev/null 2>&1; then docker logs "$name" || true; fi
  docker rm -f -v "$name" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker run -d --name "$name" -p "127.0.0.1:$port:8826" "$image"
up | tee "$tmp/healthz.json"
jq -e '.status == "ok" and (.version | length > 0) and (.now | length > 0)' "$tmp/healthz.json" >/dev/null
# 埋め込んだ絵の画面が、build した物か（画面を作らずに build すると、代わりの物が埋め込まれ、ここが placeholder になる。その image は通さない）。
jq -e '.web == "built"' "$tmp/healthz.json" >/dev/null || ng "/healthz の web が built でない（絵の画面が埋め込まれていない image）: $(cat "$tmp/healthz.json")"

# アクセス制御: 外の Host は 403・Origin の付いた書く要求は 403・Origin の無い書く要求は 405（glossary-view は書くパスを持たない）。
code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
test "$(code -H 'Host: evil.example' "$url/healthz")" = 403
test "$(code -X POST -H 'Origin: https://evil.example' --data '{}' "$url/")" = 403
test "$(code -X POST --data '{}' "$url/")" = 405
# 断る答えは、restJson1 の形（header に型の名・本文は JSON の message）。
for header in 'Host: evil.example' 'Origin: https://evil.example'; do
  curl -s -D "$tmp/forbidden-head.txt" -o "$tmp/forbidden.json" -X POST -H "$header" --data '{}' "$url/"
  grep -qix 'x-amzn-errortype: forbidden' < <(tr -d '\r' <"$tmp/forbidden-head.txt")
  jq -e '.message | length > 0' "$tmp/forbidden.json" >/dev/null
done

# 入口: 聞く先（既定の 127.0.0.1:8815）は image の中に無いので、読めない時の頁（503）が出る。HTML で、CSP が付き
# （crates/server/src/lib.rs の CSP と同じ字）、script と inline の style が無い（頁は script を使わず、CSP も script と通信を許さない）。
csp="default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
status=$(curl -sS -D "$tmp/head.txt" -o "$tmp/index.html" -w '%{http_code}' "$url/")
[ "$status" = 503 ] || ng "入口が、読めない時の頁（503）でない: $status"
grep -qi '^content-type: text/html' < <(tr -d '\r' <"$tmp/head.txt")
grep -qixF "content-security-policy: $csp" < <(tr -d '\r' <"$tmp/head.txt") || ng "入口の CSP が決まりと違う"
grep -qix 'x-content-type-options: nosniff' < <(tr -d '\r' <"$tmp/head.txt")
grep -qi '<!doctype html>' "$tmp/index.html"
if grep -qiE '<script|<style|style=' "$tmp/index.html"; then
  ng "入口に script か inline の style がある"
fi
grep -qF '<link rel="stylesheet" href="/app.css">' "$tmp/index.html" || ng "入口が style の file を指していない"
# 入口が指す file: style と tab の印。
curl -fsS -D "$tmp/css-head.txt" -o /dev/null "$url/app.css"
grep -qi '^content-type: text/css' < <(tr -d '\r' <"$tmp/css-head.txt") || ng "/app.css の型が text/css でない"
curl -fsS -D "$tmp/icon-head.txt" -o /dev/null "$url/favicon.svg"
grep -qix 'content-type: image/svg+xml' < <(tr -d '\r' <"$tmp/icon-head.txt") || ng "/favicon.svg の型が image/svg+xml でない"
test "$(code "$url/no/such")" = 404
# 絵の画面の入口（/stars）: 頁の CSP に、同じ源の script・wasm・通信を足した CSP（crates/server/src/lib.rs の SCREEN_CSP と同じ字）の
# HTML で、script は src で読む 1 つだけ（inline の script と style は無い）。
screen_csp="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
curl -fsS -D "$tmp/stars-head.txt" -o "$tmp/stars.html" "$url/stars"
grep -qi '^content-type: text/html' < <(tr -d '\r' <"$tmp/stars-head.txt") || ng "/stars の型が text/html でない"
grep -qixF "content-security-policy: $screen_csp" < <(tr -d '\r' <"$tmp/stars-head.txt") || ng "/stars の CSP が決まりと違う"
if grep -qiE '<style|style=' "$tmp/stars.html"; then
  ng "/stars に inline の style がある"
fi
test "$(grep -oiE '<script[^>]*>' "$tmp/stars.html")" = '<script type="module" src="/boot.js">' || ng "/stars の script が、決まった 1 つでない"
grep -qF '<script type="module" src="/boot.js"></script>' "$tmp/stars.html" || ng "/stars に中身のある（inline の）script がある"
grep -qF 'href="/licenses/glossary-view-web.third-party.txt"' "$tmp/stars.html" || ng "/stars が許しの文の一覧を指していない"
# 地図と流れの入口（/map・/flow）は、星図と同じ HTML と、同じ CSP。
for view in map flow; do
  curl -fsS -D "$tmp/$view-head.txt" -o "$tmp/$view.html" "$url/$view"
  cmp -s "$tmp/stars.html" "$tmp/$view.html" || ng "/$view の HTML が /stars と違う"
  grep -qixF "content-security-policy: $screen_csp" < <(tr -d '\r' <"$tmp/$view-head.txt") || ng "/$view の CSP が決まりと違う"
done
curl -fsS -D "$tmp/boot-head.txt" -o /dev/null "$url/boot.js"
grep -qi '^content-type: text/javascript' < <(tr -d '\r' <"$tmp/boot-head.txt") || ng "/boot.js の型が text/javascript でない"
# 絵の画面の wasm: 型が application/wasm で、頭の 4 byte が wasm の印（\0asm）で、10 KB より大きい（代わりの物は 100 byte ほど）。
curl -fsS -D "$tmp/wasm-head.txt" -o "$tmp/screen_bg.wasm" "$url/screen_bg.wasm"
grep -qix 'content-type: application/wasm' < <(tr -d '\r' <"$tmp/wasm-head.txt") || ng "/screen_bg.wasm の型が application/wasm でない"
magic=$(head -c 4 "$tmp/screen_bg.wasm" | od -An -tx1 | tr -d ' \n')
test "$magic" = 0061736d || ng "/screen_bg.wasm の頭が wasm の印でない（${magic}）"
size=$(wc -c <"$tmp/screen_bg.wasm" | tr -d ' ')
test "$size" -gt 10240 || ng "/screen_bg.wasm が小さい（${size} byte。10 KB より大きいはず）"
# wasm を読む JavaScript: JavaScript の型で、代わりの物の字が無い。
curl -fsS -D "$tmp/js-head.txt" -o "$tmp/screen.js" "$url/screen.js"
grep -qi '^content-type: text/javascript' < <(tr -d '\r' <"$tmp/js-head.txt") || ng "/screen.js の型が text/javascript でない"
if grep -qF 'ci/build-web.sh' "$tmp/screen.js"; then
  ng "/screen.js が代わりの物"
fi
# 絵の画面が読むパス: 聞く先が image の中に無いので、503 で、読めなかった訳の JSON。
for api in catalog flow; do
  status=$(curl -sS -o "$tmp/$api.json" -w '%{http_code}' "$url/api/$api")
  [ "$status" = 503 ] || ng "/api/$api が 503 でない: $status"
  jq -e '.trouble == "unreachable"' "$tmp/$api.json" >/dev/null || ng "/api/$api の訳が違う: $(cat "$tmp/$api.json")"
done
# 絵の画面と一緒に配る物の許しの文（/licenses/<名>）: 画面の crate の一覧は text で、Rust の std の HTML は、画面より狭い CSP で返る。
# 決めた名のほか（server だけの一覧・musl の文・path の形）は 404。
licenses_csp="default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
curl -fsS -D "$tmp/lic-head.txt" -o "$tmp/web.third-party.txt" "$url/licenses/glossary-view-web.third-party.txt"
grep -qix 'content-type: text/plain; charset=utf-8' < <(tr -d '\r' <"$tmp/lic-head.txt") || ng "/licenses/glossary-view-web.third-party.txt の型が text/plain でない"
test "$(head -n 1 "$tmp/web.third-party.txt")" = "Third-party licenses" || ng "/licenses/glossary-view-web.third-party.txt の頭の行が違う"
grep -q '^  - web-sys' "$tmp/web.third-party.txt" || ng "/licenses/glossary-view-web.third-party.txt に画面の crate（web-sys）が無い"
curl -fsS -D "$tmp/std-head.txt" -o /dev/null "$url/licenses/rust-std-COPYRIGHT.html"
grep -qi '^content-type: text/html' < <(tr -d '\r' <"$tmp/std-head.txt") || ng "/licenses/rust-std-COPYRIGHT.html の型が text/html でない"
grep -qixF "content-security-policy: $licenses_csp" < <(tr -d '\r' <"$tmp/std-head.txt") || ng "/licenses/rust-std-COPYRIGHT.html の CSP が違う"
for lic in glossary-view-server.third-party.txt musl-COPYRIGHT ..%2Fglossary-view-server; do
  test "$(code "$url/licenses/$lic")" = 404 || ng "/licenses/$lic が 404 でない"
done

# 止める合図（SIGTERM）で、自分から終わるか（PID 1 は受け口が無いと合図を無視し、docker が 10 秒後に SIGKILL で落とす:
# 終わりの code が 137 になる）。起こし直しても答える。
docker stop "$name"
test "$(docker inspect -f '{{.State.ExitCode}}' "$name")" = 0 || ng "SIGTERM で 0 で終わらなかった"
docker start "$name"
up | tee "$tmp/healthz.json"
jq -e '.status == "ok" and .web == "built"' "$tmp/healthz.json" >/dev/null
# 起きた時の行に、バージョン・待ち受ける所・聞く先が出る（grep -q に pipe でつながない: grep が先に終わると、書く側が SIGPIPE で落ちる）。
logs=$(mktemp)
docker logs "$name" >"$logs" 2>&1
grep -q "glossary-view .* listen=0.0.0.0:8826 upstream=http://127.0.0.1:8815$" "$logs" || ng "起きた時の行が無い"
grep -q 'signal SIGTERM' "$logs" || ng "SIGTERM を受けた行が無い"
rm -f "$logs"
echo "image は動く: ${image}"
