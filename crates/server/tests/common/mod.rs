//! 試験の道具: glossary-view の Router を直に呼ぶ。
// 試験ごとに使う物が違う。
#![allow(dead_code)]

pub mod glossary_server;

use std::path::Path;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

/// 試験の Router の聞く先。誰も待ち受けない口（動いている glossary-server には当てない。頁は「つながらない」の 503 になる）。
pub const NO_UPSTREAM: &str = "http://127.0.0.1:1";

/// 既定の長さの Router（聞く先は [`NO_UPSTREAM`]）。
pub fn app() -> Router {
    app_timing(glossary_view::REQUEST_TIMEOUT)
}

/// 時間切れの長さを渡す。
pub fn app_timing(timeout: Duration) -> Router {
    glossary_view::app_with(glossary_view::Config {
        timeout,
        upstream: NO_UPSTREAM.to_owned(),
        ..glossary_view::Config::default()
    })
}

/// 許しの文（`/licenses/<名>`）を読む folder を替えた Router。
pub fn app_licenses(dir: &Path) -> Router {
    glossary_view::app_with(glossary_view::Config {
        licenses_dir: dir.to_owned(),
        upstream: NO_UPSTREAM.to_owned(),
        ..glossary_view::Config::default()
    })
}

/// 聞く先を渡す（偽の glossary-server）。
pub fn app_reading(upstream: &str) -> Router {
    glossary_view::app_with(glossary_view::Config {
        upstream: upstream.to_owned(),
        ..glossary_view::Config::default()
    })
}

pub async fn send(router: &Router, request: Request) -> (StatusCode, HeaderMap, String) {
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

/// host の browser からの `GET`。
pub fn get(path: &str) -> Request {
    with_host("GET", path, "127.0.0.1:8826")
}

pub fn with_host(method: &str, path: &str, host: &str) -> Request {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, host)
        .body(Body::empty())
        .unwrap()
}

/// 誤りの答えの型の名（header `X-Amzn-Errortype`）。
pub fn error_type(headers: &HeaderMap) -> &str {
    headers
        .get("x-amzn-errortype")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

/// 断る答えの形: 種類の header・JSON の本文・`message` の字・`code`（字の鍵）と `values`（差し込む値）。`message` と `code` を返す。
pub fn refused(headers: &HeaderMap, body: &str, kind: &str) -> (String, String) {
    assert_eq!(error_type(headers), kind, "{body}");
    assert_eq!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/json"),
        "{body}"
    );
    let json: Value = serde_json::from_str(body).unwrap_or_else(|e| panic!("{e}: {body}"));
    let message = json["message"].as_str().unwrap_or_else(|| panic!("{body}"));
    let code = json["code"].as_str().unwrap_or_else(|| panic!("{body}"));
    assert!(json["values"].is_object(), "{body}");
    assert_eq!(json.as_object().unwrap().len(), 3, "{body}");
    (message.to_owned(), code.to_owned())
}

/// 決めた長さの間、何も届かない本文（送り手が本文を送り終えない形）。
pub struct Stalled(Pin<Box<tokio::time::Sleep>>);

impl Stalled {
    pub fn body(wait: Duration) -> Body {
        Body::new(Self(Box::pin(tokio::time::sleep(wait))))
    }
}

impl http_body::Body for Stalled {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        self.0.as_mut().poll(cx).map(|()| None)
    }
}
