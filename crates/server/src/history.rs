//! バージョンの履歴と承認待ちの提案の控え、と、それを足した答え（`GET /api/flow`）。流れの見方が読む。disk には書かない。
//!
//! - 用語のバージョンの履歴は、用語ごとに読む（`ListTermRevisions`）。用語のバージョンが、前に履歴を読んだ時のバージョンと同じなら、読み直さない
//!   （履歴は、バージョンが上がった時だけ変わる）。だから、呼ぶ先を用語の数だけ読むのは、初めの 1 度と、バージョンが上がった用語だけ。
//! - 承認待ちの提案（`ListProposals` の `status=pending`）は、読んでから `keep` の間は読み直さない。
//! - 1 度の答えで呼ぶ先を読むのは、問い合わせが来た時から数えて [`TIMEOUT`] まで（用語集と用語の控えの読み直しと、鍵を待つ間も
//!   入れる。守りの層の時間切れより先に、読めた所までを返すため）。読み切れなかった・読めなかった時は、読めた所までを控えに残し、
//!   答えに訳（`stale`）を添える（続きは、次の答えで読む）。履歴をまだ読めていない用語は、今のバージョン 1 つだけを出す
//!   （バージョンと、そのバージョンになった時刻は、用語の控えが持っている）。
//! - 消した用語（今の用語の一覧に無い用語）の履歴は出さない。
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use axum::response::Response;
use glossary_view_core::catalog::Catalog;
use glossary_view_core::sheet::{Pending, Sheet, Step};
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::sheet::{build, json, refusal};
use crate::shelf::Shelf;
use crate::upstream::glossary_server::{Revision, Waiting};
use crate::upstream::{TIMEOUT, Trouble, Upstream};

/// 履歴と提案の控えの置き場。
#[derive(Debug)]
pub struct History {
    upstream: Upstream,
    keep: Duration,
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    /// 用語の名（`<用語集の名>.<用語の名>`）ごとの、履歴を読んだ時のバージョンと、履歴（古い順）。
    terms: HashMap<String, (String, Vec<Revision>)>,
    /// 承認待ちの提案（出した時刻の順）と、読み直さずに使える終わり。
    waiting: Vec<Waiting>,
    fresh_until: Option<Instant>,
}

/// 読んだ履歴と提案。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    /// 用語ごとのバージョン（控えの用語の並びと同じ順。どの用語にも、バージョンが 1 つは在る）。
    pub revisions: Vec<Vec<Revision>>,
    pub waiting: Vec<Waiting>,
    /// 読み切れなかった・読めなかった訳。
    pub stale: Option<Trouble>,
}

impl History {
    pub fn new(upstream: Upstream, keep: Duration) -> Self {
        Self {
            upstream,
            keep,
            state: Mutex::new(State::default()),
        }
    }

    /// `catalog` の用語の履歴と、承認待ちの提案を読む（上の決まり）。呼ぶ先を読むのは `deadline` まで。
    pub async fn read(&self, catalog: &Catalog, deadline: Instant) -> Told {
        // 読む間も鍵を持ったままにする（同じ時の問い合わせが、それぞれ呼ぶ先を読まないように）。
        // 鍵を持つ者は自分の期限までに放し、後から来た者の期限はそれより後なので、待つ者は自分の期限の前に鍵を取れる
        // （鍵は来た順）。取った時に期限まで残りが無ければ、下の読みはすぐ切れて、控えに在る所までを返す。
        let mut state = self.state.lock().await;
        let mut stale = None;
        // 今の用語に無い用語の履歴は捨てる。
        state
            .terms
            .retain(|fqn, _| catalog.terms().iter().any(|term| term.fqn == *fqn));
        for term in catalog.terms() {
            let read = state
                .terms
                .get(&term.fqn)
                .is_some_and(|(version, _)| *version == term.version);
            if read {
                continue;
            }
            let asked = self.upstream.revisions(&term.glossary, &term.name);
            match tokio::time::timeout_at(deadline, asked).await {
                Ok(Ok(revisions)) => {
                    state
                        .terms
                        .insert(term.fqn.clone(), (term.version.clone(), revisions));
                }
                Ok(Err(trouble)) => stale = Some(trouble),
                Err(_) => stale = Some(self.upstream.slow()),
            }
            if stale.is_some() {
                break;
            }
        }
        let due = state
            .fresh_until
            .is_none_or(|until| Instant::now() >= until);
        if due && stale.is_none() {
            match tokio::time::timeout_at(deadline, self.upstream.waiting()).await {
                Ok(Ok(waiting)) => {
                    state.waiting = waiting;
                    state.fresh_until = Some(Instant::now() + self.keep);
                }
                Ok(Err(trouble)) => stale = Some(trouble),
                Err(_) => stale = Some(self.upstream.slow()),
            }
        }
        let revisions = catalog
            .terms()
            .iter()
            .map(|term| match state.terms.get(&term.fqn) {
                Some((_, revisions)) if !revisions.is_empty() => revisions.clone(),
                // 履歴をまだ読めていない用語は、今のバージョンだけ。
                _ => vec![Revision {
                    version: term.version.clone(),
                    at: term.updated_at,
                    source: String::new(),
                    deleted: false,
                }],
            })
            .collect();
        Told {
            revisions,
            waiting: state.waiting.clone(),
            stale,
        }
    }
}

/// `GET /api/flow`: `/api/catalog` と同じ答えに、バージョンの上がりと承認待ちの提案を足す。
pub(crate) async fn flow(shelf: Arc<Shelf>, history: Arc<History>) -> Response {
    // 期限は、問い合わせが来た時に 1 度だけ決める（控えの読み直しに使った分は、履歴の読みから引かれる）。
    let deadline = Instant::now() + TIMEOUT;
    match shelf.read().await {
        Ok(reading) => {
            let told = history.read(&reading.catalog, deadline).await;
            let stale = reading.stale.or(told.stale).map(refusal);
            let sheet = with_flow(build(&reading.catalog, stale), &reading.catalog, &told);
            json(StatusCode::OK, serde_json::to_string(&sheet))
        }
        Err(trouble) => json(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::to_string(&refusal(trouble)),
        ),
    }
}

/// 答えに、バージョンの上がりと承認待ちの提案を足す。用語集の一覧に無い用語集への提案は出さない。
pub fn with_flow(mut sheet: Sheet, catalog: &Catalog, told: &Told) -> Sheet {
    let index = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    sheet.steps = told
        .revisions
        .iter()
        .enumerate()
        .flat_map(|(term, revisions)| {
            revisions.iter().map(move |revision| Step {
                term: index(term),
                version: revision.version.clone(),
                at: revision.at,
                source: revision.source.clone(),
                deleted: revision.deleted,
            })
        })
        .collect();
    sheet.pending = told
        .waiting
        .iter()
        .filter_map(|waiting| {
            let glossary = catalog
                .glossaries()
                .iter()
                .position(|glossary| glossary.name == waiting.glossary)?;
            let term = waiting.term.as_ref().and_then(|name| {
                catalog
                    .terms()
                    .iter()
                    .position(|term| term.glossary == waiting.glossary && term.name == *name)
            });
            Some(Pending {
                glossary: index(glossary),
                term: term.map(index),
                kind: waiting.kind.clone(),
                at: waiting.at,
            })
        })
        .collect();
    sheet
}
