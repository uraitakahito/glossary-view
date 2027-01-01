//! 試験の道具: 偽の呼ぶ先（glossary-server の読む口 4 つを、作り物の用語で答える）。
//! バージョンの履歴は、持たせたバージョン（[`Fake::set_revisions`]）。持たせていない用語は、今のバージョン 1 つを答える。
//!
//! 本物と同じく、`Host` が 127.0.0.1 の要求だけを受ける（ほかは 403）。空いた port で待ち受け、受けた要求を数える。
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};

/// 偽の呼ぶ先の答え方。
#[derive(Clone, Debug, Default)]
pub struct Behavior {
    /// 全ての要求に、この状態で答える（誤りの答え）。
    pub status: Option<u16>,
    /// 答える前に待つ長さ。
    pub delay: Option<Duration>,
    /// 一覧の 1 ページの数（既定は、問いの `maxResults`）。
    pub page: Option<usize>,
    /// 次のページの印を、終わりでも返し続ける。
    pub endless: bool,
}

/// 偽の呼ぶ先。
#[derive(Clone)]
pub struct Fake {
    /// 聞く先（`http://127.0.0.1:<port>`）。
    pub api: String,
    inner: Arc<Inner>,
}

struct Inner {
    glossaries: Mutex<Vec<Value>>,
    terms: Mutex<Vec<Value>>,
    revisions: Mutex<Vec<Value>>,
    proposals: Mutex<Vec<Value>>,
    behavior: Mutex<Behavior>,
    asked: AtomicUsize,
}

/// 作り物の用語集。
pub fn glossary(name: &str) -> Value {
    json!({
        "name": name,
        "displayName": format!("用語集 {name}"),
        "description": "作り物の用語集。",
        "revision": 1,
        "updatedAt": "2026-12-26T00:00:00Z",
    })
}

/// 作り物の用語。
pub fn term(fqn: &str, description: &str) -> Value {
    let (glossary, name) = fqn.split_once('.').unwrap();
    json!({
        "fullyQualifiedName": fqn,
        "glossary": glossary,
        "name": name,
        "displayName": format!("用語 {name}"),
        "description": description,
        "synonyms": ["別の名"],
        "status": "Approved",
        "version": "0.1",
        "updatedAt": "2026-12-26T00:00:00Z",
    })
}

/// 作り物の用語のバージョン（`version` のバージョンが `at` にできた）。
pub fn revision(fqn: &str, version: &str, at: &str, source: &str) -> Value {
    let mut revision = term(fqn, "作り物のバージョン。");
    revision.as_object_mut().unwrap().remove("updatedAt");
    revision["version"] = json!(version);
    revision["deleted"] = json!(false);
    revision["source"] = json!(source);
    revision["createdAt"] = json!(at);
    revision
}

/// 作り物の提案（`term` が空なら、用語集への提案）。
pub fn proposal(id: &str, glossary: &str, term: &str, kind: &str, status: &str, at: &str) -> Value {
    let mut proposal = json!({
        "id": id,
        "glossary": glossary,
        "kind": kind,
        "reason": "作り物の訳。",
        "proposer": { "subject": "sample", "username": "sample", "issuer": "http://127.0.0.1" },
        "createdAt": at,
        "status": status,
    });
    if !term.is_empty() {
        proposal["term"] = json!(term);
    }
    proposal
}

impl Fake {
    /// 用語集と用語を持たせて起こす。
    pub async fn start(glossaries: Vec<Value>, terms: Vec<Value>) -> Self {
        let inner = Arc::new(Inner {
            glossaries: Mutex::new(glossaries),
            terms: Mutex::new(terms),
            revisions: Mutex::new(Vec::new()),
            proposals: Mutex::new(Vec::new()),
            behavior: Mutex::new(Behavior::default()),
            asked: AtomicUsize::new(0),
        });
        let router = Router::new()
            .route("/api/glossaries", get(list_glossaries))
            .route("/api/glossaries/{glossary}/terms", get(list_terms))
            .route(
                "/api/glossaries/{glossary}/terms/{term}/revisions",
                get(list_revisions),
            )
            .route("/api/proposals", get(list_proposals))
            .layer(middleware::from_fn_with_state(inner.clone(), gate))
            .with_state(inner.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Self { api, inner }
    }

    /// 答え方を替える。
    pub fn behave(&self, behavior: Behavior) {
        *self.inner.behavior.lock().unwrap() = behavior;
    }

    /// 持たせる用語を替える。
    pub fn set_terms(&self, terms: Vec<Value>) {
        *self.inner.terms.lock().unwrap() = terms;
    }

    /// 持たせるバージョンを替える（持たせた用語は、このバージョンだけを答える。新しい順に並べる）。
    pub fn set_revisions(&self, revisions: Vec<Value>) {
        *self.inner.revisions.lock().unwrap() = revisions;
    }

    /// 持たせる提案を替える。
    pub fn set_proposals(&self, proposals: Vec<Value>) {
        *self.inner.proposals.lock().unwrap() = proposals;
    }

    /// 持たせる用語集を替える。
    pub fn set_glossaries(&self, glossaries: Vec<Value>) {
        *self.inner.glossaries.lock().unwrap() = glossaries;
    }

    /// 受けた要求の数。
    pub fn asked(&self) -> usize {
        self.inner.asked.load(Ordering::SeqCst)
    }
}

/// 要求を数え、`Host` を確かめ、答え方（待つ・誤りの答え）を当てる。
async fn gate(State(inner): State<Arc<Inner>>, request: Request, next: Next) -> Response {
    inner.asked.fetch_add(1, Ordering::SeqCst);
    let behavior = inner.behavior.lock().unwrap().clone();
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok());
    if host != Some("127.0.0.1") || request.headers().contains_key(header::ORIGIN) {
        return refuse(403, "Forbidden");
    }
    if request.headers().contains_key(header::AUTHORIZATION) {
        return refuse(400, "ValidationException");
    }
    if let Some(delay) = behavior.delay {
        tokio::time::sleep(delay).await;
    }
    if let Some(status) = behavior.status {
        return refuse(status, "InternalError");
    }
    next.run(request).await
}

fn refuse(status: u16, kind: &str) -> Response {
    (
        StatusCode::from_u16(status).unwrap(),
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::HeaderName::from_static("x-amzn-errortype"), kind),
        ],
        json!({ "message": "本文の字（記録に出さない）" }).to_string(),
    )
        .into_response()
}

async fn list_glossaries(State(inner): State<Arc<Inner>>, request: Request) -> Response {
    let all = inner.glossaries.lock().unwrap().clone();
    page(&inner, "glossaries", all, request.uri().query())
}

async fn list_terms(
    State(inner): State<Arc<Inner>>,
    Path(glossary): Path<String>,
    request: Request,
) -> Response {
    let all = inner.terms.lock().unwrap().clone();
    let of: Vec<Value> = all
        .into_iter()
        .filter(|t| t["glossary"] == glossary.as_str())
        .collect();
    page(&inner, "terms", of, request.uri().query())
}

/// 用語のバージョンの履歴（新しい順）。無い用語は 404。
async fn list_revisions(
    State(inner): State<Arc<Inner>>,
    Path((glossary, name)): Path<(String, String)>,
    request: Request,
) -> Response {
    let fqn = format!("{glossary}.{name}");
    let Some(now) = inner
        .terms
        .lock()
        .unwrap()
        .iter()
        .find(|t| t["fullyQualifiedName"] == fqn.as_str())
        .cloned()
    else {
        return refuse(404, "NotFound");
    };
    let mut of: Vec<Value> = inner
        .revisions
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r["fullyQualifiedName"] == fqn.as_str())
        .cloned()
        .collect();
    if of.is_empty() {
        of.push(revision(
            &fqn,
            now["version"].as_str().unwrap(),
            now["updatedAt"].as_str().unwrap(),
            "import",
        ));
    }
    page(&inner, "revisions", of, request.uri().query())
}

/// 提案の一覧（`status` で絞る）。
async fn list_proposals(State(inner): State<Arc<Inner>>, request: Request) -> Response {
    let query = request.uri().query().unwrap_or("").to_owned();
    let status = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("status="));
    let of: Vec<Value> = inner
        .proposals
        .lock()
        .unwrap()
        .iter()
        .filter(|p| status.is_none_or(|s| p["status"] == s))
        .cloned()
        .collect();
    page(&inner, "proposals", of, Some(&query))
}

/// 一覧の 1 ページ（`maxResults` と `nextToken`。印は、次の物の番号の字）。
fn page(inner: &Inner, key: &str, all: Vec<Value>, query: Option<&str>) -> Response {
    let behavior = inner.behavior.lock().unwrap().clone();
    let param = |name: &str| {
        query
            .unwrap_or("")
            .split('&')
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
    };
    let asked: usize = param("maxResults")
        .and_then(|n| n.parse().ok())
        .unwrap_or(50);
    let size = behavior.page.unwrap_or(asked).max(1);
    let from: usize = param("nextToken").and_then(|n| n.parse().ok()).unwrap_or(0);
    let until = (from + size).min(all.len());
    let mut body = json!({ key: all.get(from..until).unwrap_or_default() });
    if behavior.endless {
        body["nextToken"] = json!("0");
    } else if until < all.len() {
        body["nextToken"] = json!(until.to_string());
    }
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}
