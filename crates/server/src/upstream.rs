//! 呼ぶ先（glossary-server）。その定義（Smithy）から作った client で呼ぶ（`crates/glossary-server-client/`）。
//!
//! - 呼ぶのは読む操作だけ（`upstream/glossary_server.rs`）。token は持たず、送らない（読む操作は、認証が要らない）。
//! - HTTP の client は、TLS の無い HTTP/1.1。呼ぶ先は同じ host の中の `http://` だけなので、TLS を話す crate は build しない。
//!   接続は使い回さない（1 度ごとにつなぐ。古い接続で落ちて送り直す、が起きない）。
//! - 待つのは、操作 1 つごとに [`TIMEOUT`]（つなぐ・送る・答えを読み終えるまでの全部）。送り直さない。
//! - 呼ぶ先は、`Host` が 127.0.0.1・localhost でない要求を断る。だから、つなぐ先がどこでも `Host: 127.0.0.1` で送る（[`ask`]）。
//!   ブラウザの header は渡さない（`Origin` も付けない）。
//! - 聞けなかった時は、聞く先・操作・誤りの訳を記録（stdout）に 1 行残す。答えの本文の字は、記録に出さない。
//!   画面には、決まった訳（[`Trouble`]）だけを返す（聞く先の URL と、中の誤りの字は出さない）。
pub mod glossary_server;

use std::time::Duration;

use aws_smithy_http_client::Builder;
use aws_smithy_runtime_api::client::http::SharedHttpClient;
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::result::SdkError;
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use glossary_server_client::Client;

/// 待つ長さ。server 自身の時間切れ（[`crate::REQUEST_TIMEOUT`]）より短くする（呼ぶ先が答えない時に、守りの層の
/// 時間切れより先に、どこが答えないかを返すため）。操作 1 つにも、控えを 1 度読み直す全体にも、この長さを当てる。
pub const TIMEOUT: Duration = Duration::from_secs(4);

/// 呼ぶ先に聞けなかった訳（画面に出す、決まった訳）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// つながらない。
    Unreachable,
    /// 待つ長さの内に答えない。
    Slow,
    /// 誤りの答え（HTTP の状態）。
    Returned(u16),
    /// 読めない答え（形が違う・要る欄が無い）。
    Unreadable,
}

/// 呼ぶ先の、聞く先と client。
#[derive(Clone, Debug)]
pub struct Upstream {
    /// 聞く先（`http://<host>:<port>`）。
    pub api: String,
    pub client: Client,
}

impl Upstream {
    /// `api` は、聞く先（`http://<host>:<port>`）。
    pub fn new(api: &str) -> Self {
        use glossary_server_client::config::{
            BehaviorVersion, retry::RetryConfig, timeout::TimeoutConfig,
        };
        let config = glossary_server_client::Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .endpoint_url(api)
            .http_client(http_client())
            .retry_config(RetryConfig::disabled())
            .timeout_config(TimeoutConfig::builder().operation_timeout(TIMEOUT).build())
            .build();
        Self {
            api: api.to_owned(),
            client: Client::from_conf(config),
        }
    }
}

/// 呼ぶ先に渡す HTTP の client。
fn http_client() -> SharedHttpClient {
    Builder::new().pool_max_idle_per_host(0).build_http()
}

/// 頼みに付ける header（`.customize().mutate_request(ask())`）: `Host: 127.0.0.1`（上の決まり）。
pub(crate) fn ask() -> impl Fn(&mut HttpRequest) + Send + Sync + 'static {
    |request| {
        request.headers_mut().insert("host", "127.0.0.1");
    }
}

impl Upstream {
    /// 聞けなかった訳。詳しい字は、ここで記録に書く。
    pub(crate) fn trouble<E>(&self, e: &SdkError<E, HttpResponse>) -> Trouble
    where
        E: std::error::Error + ProvideErrorMetadata + 'static,
    {
        self.log(operation::<E>(), cause(e));
        let returned = e.raw_response().map(|r| r.status().as_u16());
        match e {
            SdkError::TimeoutError(_) => Trouble::Slow,
            SdkError::DispatchFailure(e) if e.is_timeout() => Trouble::Slow,
            SdkError::DispatchFailure(_) => Trouble::Unreachable,
            _ => match returned {
                Some(status) if !(200..300).contains(&status) => Trouble::Returned(status),
                _ => Trouble::Unreadable,
            },
        }
    }

    /// 読めない答え（JSON の形は合うが、要る欄が無い・値が違う）の訳。
    pub(crate) fn unreadable(&self, operation: &str) -> Trouble {
        self.log(operation, "unreadable answer");
        Trouble::Unreadable
    }

    /// 控えを読み直す全体が、待つ長さを越えた時の訳。
    pub(crate) fn slow(&self) -> Trouble {
        self.log("（全ての用語集と用語）", "timed out");
        Trouble::Slow
    }

    fn log(&self, operation: &str, error: impl std::fmt::Display) {
        tracing::warn!(api = self.api, operation, %error, "呼ぶ先に聞けない");
    }
}

/// 操作の名（`ListTerms`）。生成した client の、操作ごとの誤りの型の名（`…::ListTermsError`）から引く。
fn operation<E>() -> &'static str {
    let name = std::any::type_name::<E>();
    let name = name.rsplit("::").next().unwrap_or(name);
    name.strip_suffix("Error").unwrap_or(name)
}

/// 記録に書く字。
///
/// - 誤りの答え（2xx でない）は、HTTP の状態と、誤りの型の名まで。呼ぶ先の誤りの `message` は本文の字なので、書かない。
/// - 読めない答え（2xx）は、状態と、訳の鎖（合わない所の位置と種類）。
/// - 答えが無ければ（つながらない・時間切れ）、訳の鎖。
///
/// `DisplayErrorContext` は、答えの本文まで書くので使わない。
fn cause<E>(e: &SdkError<E, HttpResponse>) -> String
where
    E: std::error::Error + ProvideErrorMetadata + 'static,
{
    let mut out = String::new();
    if let Some(response) = e.raw_response() {
        let status = response.status();
        out = format!("{} ", status.as_u16());
        if !status.is_success() {
            let code = e.as_service_error().and_then(|e| e.code());
            return out + code.unwrap_or("（型の名が無い）");
        }
    }
    out + &chain(e)
}

/// 誤りと、その訳の鎖（`client error (Connect): tcp connect error: …`）。
fn chain(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut source = e.source();
    while let Some(e) = source {
        out.push_str(": ");
        out.push_str(&e.to_string());
        source = e.source();
    }
    out
}
