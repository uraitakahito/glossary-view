//! 頁と絵の画面が指す file を配るパス: `/app.css`・`/favicon.svg`・絵の画面の入口 `/stars`・`/map`・`/flow`・`/boot.js`・`/screen.js`・`/screen_bg.wasm`。
//! - どれも、決まった Content-Type・`Cache-Control: no-cache`・中身の写しの `ETag`（`If-None-Match` が合えば 304）。
//! - `Accept-Encoding: gzip` の問いには gzip で返す。アクセス制御の層が断る答えは、そのまま。
//! - `HEAD` の答えの header は、`GET` と同じ。
//!
//! 絵の画面（wasm と、それを読む JavaScript）は、build した物（`ci/build-web.sh`）が在ればそれ、無ければ代わりの物が
//! 埋め込まれる。ここの試験は、どちらでも通る。環境変数 `GLOSSARY_VIEW_EXPECT_WEB=built` を付けて流すと、
//! build した物が埋め込まれていることも見る（CI の job `web`）。
mod common;

use std::io::Read as _;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, Request, StatusCode, header};
use common::{Stalled, app, app_timing, refused, with_host};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

/// 配るパスと、その Content-Type。
const ASSETS: [(&str, &str); 8] = [
    ("/app.css", "text/css; charset=utf-8"),
    // tab の印。無いと、ブラウザが /favicon.ico を取りに来て、console に 404 の誤りが出る。
    ("/favicon.svg", "image/svg+xml"),
    ("/stars", "text/html; charset=utf-8"),
    ("/map", "text/html; charset=utf-8"),
    ("/flow", "text/html; charset=utf-8"),
    ("/boot.js", "text/javascript; charset=utf-8"),
    ("/screen.js", "text/javascript; charset=utf-8"),
    ("/screen_bg.wasm", "application/wasm"),
];

/// 代わりの物に書いてある字（`crates/server/build.rs`）。
const NOT_BUILT: &str = "画面はまだ build されていません（ci/build-web.sh を流す）";

/// CSP が付くのは、HTML（絵の画面の入口）だけ。頁より広い、絵の画面の CSP。
fn csp_of(path: &str) -> Option<&'static str> {
    matches!(path, "/stars" | "/map" | "/flow").then_some(glossary_view::SCREEN_CSP)
}

/// `/healthz` の `web` の欄（`built` か `placeholder`）。
async fn web_kind(router: &Router) -> String {
    let (status, _, body) = get(router, "/healthz").await;
    assert_eq!(status, StatusCode::OK);
    let json: Value = serde_json::from_slice(&body).unwrap();
    json["web"].as_str().expect("web の欄").to_owned()
}

/// 問いを送り、本文を byte のまま返す。
async fn send(router: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Bytes) {
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    (
        parts.status,
        parts.headers,
        body.collect().await.unwrap().to_bytes(),
    )
}

/// host の browser からの問い（`headers` を足す）。
fn ask(method: &str, path: &str, headers: &[(header::HeaderName, &str)]) -> Request<Body> {
    let mut request = with_host(method, path, "127.0.0.1:8826");
    for (name, value) in headers {
        request
            .headers_mut()
            .insert(name.clone(), value.parse().unwrap());
    }
    request
}

async fn get(router: &Router, path: &str) -> (StatusCode, HeaderMap, Bytes) {
    send(router, ask("GET", path, &[])).await
}

fn text<'a>(headers: &'a HeaderMap, name: &header::HeaderName) -> Option<&'a str> {
    headers.get(name).map(|v| v.to_str().unwrap())
}

fn gunzip(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(body)
        .read_to_end(&mut out)
        .expect("gzip として読める");
    out
}

#[tokio::test]
async fn 配る道は_決まった_content_type_と_no_cache_と_etag_を付け_csp_は_html_だけ() {
    let app = app();
    let mut etags = Vec::new();
    for (path, content_type) in ASSETS {
        let (status, headers, body) = get(&app, path).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(!body.is_empty(), "{path}");
        assert_eq!(
            text(&headers, &header::CONTENT_TYPE),
            Some(content_type),
            "{path}"
        );
        assert_eq!(
            text(&headers, &header::CACHE_CONTROL),
            Some("no-cache"),
            "{path}"
        );
        assert_eq!(
            text(&headers, &header::CONTENT_LENGTH),
            Some(body.len().to_string().as_str()),
            "{path}"
        );
        // ETag は、`"` で囲んだ 16 進の 16 字（中身の SHA-256 の頭）。
        let etag = text(&headers, &header::ETAG).expect("ETag").to_owned();
        let hex = etag.trim_matches('"');
        assert_eq!(etag.len(), 18, "{path}: {etag}");
        assert!(etag.starts_with('"') && etag.ends_with('"'), "{etag}");
        assert!(
            hex.len() == 16
                && hex
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
            "{path}: {etag}"
        );
        etags.push(etag);
        // CSP は、画面（HTML）にだけ付く。型の推し量りを止める header は、どれにも付く。
        assert_eq!(
            text(&headers, &header::CONTENT_SECURITY_POLICY),
            csp_of(path),
            "{path}"
        );
        assert_eq!(
            text(&headers, &header::X_CONTENT_TYPE_OPTIONS),
            Some("nosniff"),
            "{path}"
        );
    }
    // 中身が違えば、ETag も違う（絵の画面の入口の `/stars`・`/map`・`/flow` だけは、同じ HTML なので同じ）。
    let mut unique = etags.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), etags.len() - 2, "{etags:?}");
}

#[tokio::test]
async fn if_none_match_が合えば_304_で本文を返さず_合わなければ_200() {
    let app = app();
    for (path, content_type) in ASSETS {
        let (_, headers, body) = get(&app, path).await;
        let etag = text(&headers, &header::ETAG).expect("ETag").to_owned();
        // 合う形: そのまま・弱い印・並べた中の 1 つ・`*`。
        for sent in [
            etag.clone(),
            format!("W/{etag}"),
            format!("\"0000000000000000\", {etag}"),
            "*".to_owned(),
        ] {
            let (status, headers, got) =
                send(&app, ask("GET", path, &[(header::IF_NONE_MATCH, &sent)])).await;
            assert_eq!(status, StatusCode::NOT_MODIFIED, "{path}: {sent}");
            assert!(got.is_empty(), "{path}: {sent}");
            assert_eq!(text(&headers, &header::ETAG), Some(etag.as_str()), "{path}");
            assert_eq!(
                text(&headers, &header::CACHE_CONTROL),
                Some("no-cache"),
                "{path}"
            );
        }
        // 合わない形: 古い写し・囲みの無い字。
        for sent in ["\"0000000000000000\"", etag.trim_matches('"')] {
            let (status, headers, got) =
                send(&app, ask("GET", path, &[(header::IF_NONE_MATCH, sent)])).await;
            assert_eq!(status, StatusCode::OK, "{path}: {sent}");
            assert_eq!(got, body, "{path}: {sent}");
            assert_eq!(
                text(&headers, &header::CONTENT_TYPE),
                Some(content_type),
                "{path}"
            );
        }
    }
}

#[tokio::test]
async fn tab_の印は_svg() {
    let (_, _, icon) = get(&app(), "/favicon.svg").await;
    assert!(icon.starts_with(b"<svg "), "{icon:?}");
}

#[tokio::test]
async fn accept_encoding_gzip_の問いには_配る_file_を_gzip_で返し_無ければそのまま返す() {
    let app = app();
    for (path, content_type) in ASSETS {
        let (_, plain_headers, plain) = get(&app, path).await;
        assert_eq!(
            text(&plain_headers, &header::CONTENT_ENCODING),
            None,
            "{path}"
        );
        for accept in ["gzip", "gzip, deflate, br, zstd"] {
            let (status, headers, body) =
                send(&app, ask("GET", path, &[(header::ACCEPT_ENCODING, accept)])).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(
                text(&headers, &header::CONTENT_ENCODING),
                Some("gzip"),
                "{path}: {accept}"
            );
            assert_eq!(gunzip(&body), plain, "{path}");
            // 型・写し・アクセス制御の header は、そのまま。
            assert_eq!(
                text(&headers, &header::CONTENT_TYPE),
                Some(content_type),
                "{path}"
            );
            assert_eq!(
                text(&headers, &header::ETAG),
                text(&plain_headers, &header::ETAG),
                "{path}"
            );
            assert_eq!(
                text(&headers, &header::CACHE_CONTROL),
                Some("no-cache"),
                "{path}"
            );
            assert_eq!(
                text(&headers, &header::X_CONTENT_TYPE_OPTIONS),
                Some("nosniff"),
                "{path}"
            );
            assert_eq!(
                text(&headers, &header::CONTENT_SECURITY_POLICY),
                csp_of(path),
                "{path}"
            );
            assert!(
                text(&headers, &header::VARY).is_some_and(|v| v.contains("accept-encoding")),
                "{path}: {headers:?}"
            );
        }
        // gzip を受けると言わない問い（ほかの縮め方だけ）には、そのまま返す。
        for accept in ["br", "identity", "gzip;q=0"] {
            let (_, headers, body) =
                send(&app, ask("GET", path, &[(header::ACCEPT_ENCODING, accept)])).await;
            assert_eq!(
                text(&headers, &header::CONTENT_ENCODING),
                None,
                "{path}: {accept}"
            );
            assert_eq!(body, plain, "{path}: {accept}");
        }
        // 304 は、gzip を受ける問いでも、本文が無い。
        let etag = text(&plain_headers, &header::ETAG).unwrap();
        let conditional = [
            (header::ACCEPT_ENCODING, "gzip"),
            (header::IF_NONE_MATCH, etag),
        ];
        let (status, _, body) = send(&app, ask("GET", path, &conditional)).await;
        assert_eq!(status, StatusCode::NOT_MODIFIED, "{path}");
        assert!(body.is_empty(), "{path}");
    }
}

#[tokio::test]
async fn head_の答えの_header_は_get_と同じ_gzip_の問いでも() {
    let app = app();
    for (path, _) in ASSETS {
        for extra in [vec![], vec![(header::ACCEPT_ENCODING, "gzip")]] {
            let (status, got, body) = send(&app, ask("GET", path, &extra)).await;
            let (head_status, head, head_body) = send(&app, ask("HEAD", path, &extra)).await;
            assert_eq!(head_status, status, "{path}");
            assert!(!body.is_empty(), "{path}");
            assert!(head_body.is_empty(), "{path}");
            assert_eq!(head, got, "{path}: {extra:?}");
        }
        // 304 も同じ。
        let (_, headers, _) = get(&app, path).await;
        let etag = text(&headers, &header::ETAG).expect("ETag").to_owned();
        let extra = [(header::IF_NONE_MATCH, etag.as_str())];
        let (status, got, _) = send(&app, ask("GET", path, &extra)).await;
        let (head_status, head, _) = send(&app, ask("HEAD", path, &extra)).await;
        assert_eq!(
            (head_status, status),
            (StatusCode::NOT_MODIFIED, StatusCode::NOT_MODIFIED),
            "{path}"
        );
        assert_eq!(head, got, "{path}");
    }
}

#[tokio::test]
async fn gzip_の問いでも_守りの層が断る答えは_そのままの形() {
    let gzip = [(header::ACCEPT_ENCODING, "gzip")];
    let plain = |headers: &HeaderMap, body: &Bytes, kind: &str| {
        assert_eq!(text(headers, &header::CONTENT_ENCODING), None, "{kind}");
        refused(headers, std::str::from_utf8(body).unwrap(), kind);
        assert_eq!(
            text(headers, &header::X_CONTENT_TYPE_OPTIONS),
            Some("nosniff")
        );
    };
    // 外の Host（403）と、書く method（405）。
    let mut request = with_host("GET", "/", "evil.example");
    request
        .headers_mut()
        .insert(header::ACCEPT_ENCODING, "gzip".parse().unwrap());
    let (status, headers, body) = send(&app(), request).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    plain(&headers, &body, "Forbidden");
    let (status, headers, body) = send(&app(), ask("POST", "/app.css", &gzip)).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    plain(&headers, &body, "MethodNotAllowed");
    // 本文の上限（413）。
    let mut request = ask("GET", "/", &gzip);
    *request.body_mut() = Body::from(vec![b' '; glossary_view::BODY_LIMIT + 1]);
    let (status, headers, body) = send(&app(), request).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    plain(&headers, &body, "PayloadTooLarge");
    // 時間切れ（503）。
    let slow = app_timing(Duration::from_millis(200));
    let mut request = ask("GET", "/app.css", &gzip);
    *request.body_mut() = Stalled::body(Duration::from_secs(3));
    let (status, headers, body) = send(&slow, request).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    plain(&headers, &body, "Unavailable");
}

#[tokio::test]
async fn 絵の画面の入口は_inline_の_script_と_style_を持たず_配る_file_だけを指す() {
    let app = app();
    let (_, _, body) = get(&app, "/stars").await;
    // 地図と流れの入口は、星図と同じ HTML（見方は、画面が path から決める）。
    for path in ["/map", "/flow"] {
        let (_, _, other) = get(&app, path).await;
        assert_eq!(body, other, "{path}");
    }
    let html = String::from_utf8(body.to_vec()).unwrap();
    assert!(html.starts_with("<!doctype html>"), "{html}");
    assert!(html.contains("<title>glossary-view</title>"), "{html}");
    assert!(
        html.contains("<link rel=\"stylesheet\" href=\"/app.css\">"),
        "{html}"
    );
    assert!(
        html.contains("href=\"/licenses/glossary-view-web.third-party.txt\""),
        "{html}"
    );
    assert!(
        html.contains("<link rel=\"icon\" type=\"image/svg+xml\" href=\"/favicon.svg\">"),
        "{html}"
    );
    // script は、起こす script の 1 つだけで、中身（inline の物）を持たない。
    assert_eq!(html.matches("<script").count(), 1, "{html}");
    assert!(
        html.contains("<script type=\"module\" src=\"/boot.js\"></script>"),
        "{html}"
    );
    // inline の style（要素も属性も）と、出来事の属性（onload など）は無い。
    assert!(!html.contains("<style"), "{html}");
    assert!(!html.contains("style="), "{html}");
    assert!(!html.contains(" on"), "{html}");
    // 起こす script は、build した画面の JavaScript を読む。
    let (_, _, boot) = get(&app, "/boot.js").await;
    let boot = String::from_utf8(boot.to_vec()).unwrap();
    assert!(boot.contains("from './screen.js'"), "{boot}");
    // 入口の path は、決めた物だけ。
    for path in ["/stars/", "/stars/x", "/map/", "/flow/", "/river"] {
        let (status, _, _) = get(&app, path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[tokio::test]
async fn healthz_は_絵の画面が_build_した物か代わりの物かを答え_配る中身もそのとおり() {
    let app = app();
    let kind = web_kind(&app).await;
    if std::env::var("GLOSSARY_VIEW_EXPECT_WEB").as_deref() == Ok("built") {
        assert_eq!(
            kind, "built",
            "ci/build-web.sh の後の build なのに、代わりの物が埋め込まれている"
        );
    }
    let (_, _, js) = get(&app, "/screen.js").await;
    let js = String::from_utf8(js.to_vec()).unwrap();
    let (_, _, wasm) = get(&app, "/screen_bg.wasm").await;
    // どちらも、起こす script が呼ぶ名（`start`）を持ち、wasm の頭（`\0asm`）で始まる。
    assert!(js.contains("start"), "{js}");
    assert_eq!(&wasm[..4], b"\0asm", "wasm の頭");
    match kind.as_str() {
        "placeholder" => {
            assert!(js.contains(NOT_BUILT), "{js}");
            assert!(wasm.len() < 1024, "{}", wasm.len());
        }
        "built" => {
            assert!(!js.contains(NOT_BUILT));
            assert!(wasm.len() > 10 * 1024, "{}", wasm.len());
        }
        other => panic!("web の欄は built か placeholder: {other}"),
    }
}
