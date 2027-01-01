//! glossary-view の server: 用語集（glossary）の画面を配る所。
//!
//! - 設定（[`config`]）・アクセス制御の層（`guard.rs`。断る答えの形は `errors.rs`）・`/healthz`・
//!   頁の style と tab の印・絵の画面の入口と script と wasm を配るパス（`web.rs`）・絵の画面と一緒に配る物の許しの文
//!   （`/licenses/<名>`。`licenses.rs`）。
//! - glossary-server を読む所（[`upstream`]）と、読んだ用語集と用語の控え（[`shelf`]）。
//! - 頁（`pages.rs`）: 一覧（`/`）と、用語 1 つの頁（`/glossary/<項>`）。server が HTML を組む（字は [`words`]、説明は [`markdown`]）。
//! - 絵の画面が読むパス（`/api/catalog`。[`sheet`]。控えを、絵に要る欄だけの JSON にして返す）と、
//!   それにバージョンの上がりと承認待ちの提案を足すパス（`/api/flow`。[`history`]。流れの見方が読む）。
//!
//! disk には何も書かない（読んだ答えを memory に控えるだけ）。鍵も token も持たない。
pub mod config;
mod errors;
mod guard;
pub mod history;
mod licenses;
pub mod markdown;
mod pages;
pub mod sheet;
pub mod shelf;
pub mod upstream;
mod web;
pub mod words;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Path;
use axum::http::{HeaderMap, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::compression::CompressionLayer;

pub use crate::licenses::{DEFAULT_DIR as DEFAULT_LICENSES_DIR, HTML_CSP as LICENSES_HTML_CSP};

/// 頁（一覧・用語・無い頁・読めない時）の応答に付ける Content-Security-Policy。script と通信は許さない
/// （頁は script を持たず、どこにも聞かない。人の書いた説明を HTML にして出すので、2 枚目の守りにする）。
/// 許すのは、同じ源の style・画像と、探す欄の form（同じ源の `GET /`）だけ。
/// 自分の CSP を付けない HTML の答えには、アクセス制御の層（`guard::stamp`）がこれを付ける。
pub const CSP: &str = "default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// 絵の画面の入口（`/stars`・`/map`・`/flow`）の応答に付ける Content-Security-Policy。頁の CSP に、同じ源の script と通信を足した物。
/// 絵の画面は WebAssembly で配るので、`'wasm-unsafe-eval'` で wasm を組んで動かすことだけを許す。
/// JavaScript の `eval`（`'unsafe-eval'`）と、inline の script・`<style>`・要素の `style` 属性は許さない。
pub const SCREEN_CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// 1 つの問い合わせにかけてよい長さ。過ぎれば 503 `Unavailable` で返す。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// 本文の上限（axum の既定と同じ 2 MiB）。超えれば 413 `PayloadTooLarge` で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// Router の設定。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（既定は [`REQUEST_TIMEOUT`]。試験は短くする）。
    pub timeout: Duration,
    /// glossary-server の API の聞く先（`http://<host>:<port>`。既定は [`config::DEFAULT_UPSTREAM_URL`]）。
    pub upstream: String,
    /// 読んだ控えを、読み直さずに使う長さ（既定は [`shelf::KEEP`]。試験は短くする）。
    pub keep: Duration,
    /// `/licenses/<名>` が読む folder（既定は [`DEFAULT_LICENSES_DIR`]。image の `/licenses`）。
    pub licenses_dir: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
            upstream: config::DEFAULT_UPSTREAM_URL.to_owned(),
            keep: shelf::KEEP,
            licenses_dir: PathBuf::from(DEFAULT_LICENSES_DIR),
        }
    }
}

impl Config {
    /// 読んだ設定から作る。
    pub fn from_settings(settings: &config::Settings) -> Self {
        Self {
            upstream: settings.upstream.url(),
            ..Self::default()
        }
    }
}

/// 動かす Router。
pub fn app() -> Router {
    app_with(Config::default())
}

/// 動かす Router（設定を渡す）。
pub fn app_with(config: Config) -> Router {
    let shelf = Arc::new(shelf::Shelf::with_keep(
        upstream::Upstream::new(&config.upstream),
        config.keep,
    ));
    let history = Arc::new(history::History::new(
        upstream::Upstream::new(&config.upstream),
        config.keep,
    ));
    let flow_shelf = shelf.clone();
    let licenses_dir = Arc::new(config.licenses_dir);
    let mut router = Router::new()
        .route("/healthz", get(healthz))
        .route("/", get(pages::index))
        .route("/glossary/{fqn}", get(pages::term))
        .route(glossary_view_core::sheet::API, get(sheet::sheet))
        .fallback(pages::not_found)
        .with_state(shelf)
        .route(
            glossary_view_core::sheet::FLOW_API,
            get(move || history::flow(flow_shelf.clone(), history.clone())),
        )
        .route(
            licenses::PATH,
            get(move |Path(name): Path<String>| async move {
                licenses::serve(&licenses_dir, &name).await
            }),
        );
    for (n, asset) in web::ASSETS.iter().enumerate() {
        router = router.route(
            asset.path,
            get(move |headers: HeaderMap| web::serve(n, headers)),
        );
    }
    router
        // 一番内に置く: パスの答え（画面の file・`/healthz` の JSON など）だけを、`Accept-Encoding: gzip` の問いに gzip で返す。
        // アクセス制御の層が断る答えは縮めない。`HEAD` の本文を捨てる層（guard）より内なので、`HEAD` の header は `GET` と同じ。
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(
            config.timeout,
            guard::timeout,
        ))
        .layer(middleware::from_fn(guard::guard))
        // 一番外に置く。guard が断った答えにも付く。
        .layer(middleware::from_fn(guard::stamp))
}

/// `GET /healthz`: glossary-view 自身が生きているか。glossary-server には依らない。
async fn healthz() -> Response {
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let body = serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "now": now,
        // 埋め込んだ絵の画面が、build した物（built）か、代わりの物（placeholder）か。
        "web": web::KIND,
    });
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}
