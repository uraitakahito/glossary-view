//! glossary-server を呼ぶ所（決まりは [`super`]）。使うのは、読む操作 4 つ（`ListGlossaries`・`ListTerms`・
//! `ListTermRevisions`・`ListProposals`）。
//!
//! 生成した client の型を、芯の型（[`glossary_view_core::catalog`]）に写す。生成した client は、答えに無い要る欄を
//! 空の字・1970-01-01・0 で埋めるので（`serde_util.rs` の `*_correct_errors`）、名の形・時刻（0 も）・数（負の数）を
//! 確かめ、合わなければ読めない答えとする。
use aws_smithy_types::DateTime;
use glossary_server_client::types;
use glossary_view_core::catalog::{Catalog, Glossary, Term};
use glossary_view_core::links::{is_name, split_fqn};

use super::{TIMEOUT, Trouble, Upstream, ask};

/// 一覧の 1 ページの数（呼ぶ先の上限）。
const PAGE: i32 = 100;

/// 一覧 1 つで読むページの上限。越えたら、読めない答えとする（次のページの印が終わらない呼ぶ先で、読み続けないため）。
/// 送った印と同じ印が返った時も、読めない答えとする。
const MAX_PAGES: usize = 1000;

/// 操作を 1 つ呼ぶ（`Host` を付け替えて送り、聞けなければ決まった訳にする）。
macro_rules! call {
    ($upstream:expr, $operation:ident $(, $set:ident($value:expr))*) => {
        $upstream
            .client
            .$operation()
            $(.$set($value))*
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| $upstream.trouble(&e))
    };
}

impl Upstream {
    /// 全ての用語集と用語を読み、控えにする。全体で [`TIMEOUT`] まで待つ。
    pub async fn catalog(&self) -> Result<Catalog, Trouble> {
        let read = async {
            let glossaries = self.glossaries().await?;
            let mut terms = Vec::new();
            for glossary in &glossaries {
                terms.extend(self.terms(&glossary.name).await?);
            }
            Ok(Catalog::new(glossaries, terms))
        };
        match tokio::time::timeout(TIMEOUT, read).await {
            Ok(result) => result,
            Err(_) => Err(self.slow()),
        }
    }

    /// 全ての用語集（`ListGlossaries` を、次のページが無くなるまで）。
    pub async fn glossaries(&self) -> Result<Vec<Glossary>, Trouble> {
        let bad = || self.unreadable("ListGlossaries");
        let mut all = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let sent = token.take();
            let out = call!(
                self,
                list_glossaries,
                max_results(PAGE),
                set_next_token(sent.clone())
            )?;
            for g in out.glossaries {
                all.push(glossary(g).ok_or_else(bad)?);
            }
            match next_page(sent, out.next_token) {
                Page::Next(next) => token = Some(next),
                Page::End => return Ok(all),
                Page::Stuck => break,
            }
        }
        Err(bad())
    }

    /// 用語集 1 つの全ての用語（`ListTerms` を、次のページが無くなるまで）。
    pub async fn terms(&self, of: &str) -> Result<Vec<Term>, Trouble> {
        let bad = || self.unreadable("ListTerms");
        let mut all = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let sent = token.take();
            let out = call!(
                self,
                list_terms,
                glossary(of),
                max_results(PAGE),
                set_next_token(sent.clone())
            )?;
            for t in out.terms {
                all.push(term(t).filter(|t| t.glossary == of).ok_or_else(bad)?);
            }
            match next_page(sent, out.next_token) {
                Page::Next(next) => token = Some(next),
                Page::End => return Ok(all),
                Page::Stuck => break,
            }
        }
        Err(bad())
    }

    /// 用語 1 つのバージョンの履歴（`ListTermRevisions` を、次のページが無くなるまで。古い順に並べ直す）。
    pub async fn revisions(&self, glossary: &str, term: &str) -> Result<Vec<Revision>, Trouble> {
        let bad = || self.unreadable("ListTermRevisions");
        let mut all = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let sent = token.take();
            let out = call!(
                self,
                list_term_revisions,
                glossary(glossary),
                term(term),
                max_results(PAGE),
                set_next_token(sent.clone())
            )?;
            for r in out.revisions {
                let of_term = r.glossary == glossary && r.name == term;
                all.push(revision(r).filter(|_| of_term).ok_or_else(bad)?);
            }
            match next_page(sent, out.next_token) {
                Page::Next(next) => token = Some(next),
                Page::End => {
                    all.sort_by_key(|r| r.at);
                    return Ok(all);
                }
                Page::Stuck => break,
            }
        }
        Err(bad())
    }

    /// 承認待ちの提案（`ListProposals` の `status=pending` を、次のページが無くなるまで。出した時刻の順に並べ直す）。
    pub async fn waiting(&self) -> Result<Vec<Waiting>, Trouble> {
        let bad = || self.unreadable("ListProposals");
        let mut all = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let sent = token.take();
            let out = call!(
                self,
                list_proposals,
                status(types::ProposalStatus::Pending),
                max_results(PAGE),
                set_next_token(sent.clone())
            )?;
            for p in out.proposals {
                all.push(waiting(p).ok_or_else(bad)?);
            }
            match next_page(sent, out.next_token) {
                Page::Next(next) => token = Some(next),
                Page::End => {
                    all.sort_by_key(|w| w.at);
                    return Ok(all);
                }
                Page::Stuck => break,
            }
        }
        Err(bad())
    }
}

/// 用語のバージョン 1 つ（絵に要る欄だけ）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    pub version: String,
    /// そのバージョンができた時刻（UNIX のミリ秒）。
    pub at: i64,
    /// バージョンのでき方（呼ぶ先の字のまま）。
    pub source: String,
    pub deleted: bool,
}

/// 承認待ちの提案 1 つ（絵に要る欄だけ。出した者・訳・中身は持たない）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub glossary: String,
    /// 用語の名（用語集への提案では無い）。
    pub term: Option<String>,
    /// 提案の種類（呼ぶ先の字のまま）。
    pub kind: String,
    /// 出した時刻（UNIX のミリ秒）。
    pub at: i64,
}

/// 一覧の続き方。
enum Page {
    /// 次のページの印。
    Next(String),
    /// 終わり。
    End,
    /// 送った印と同じ印が返った（進まない）。
    Stuck,
}

fn next_page(sent: Option<String>, returned: Option<String>) -> Page {
    match returned {
        None => Page::End,
        Some(next) if Some(&next) == sent.as_ref() => Page::Stuck,
        Some(next) => Page::Next(next),
    }
}

fn glossary(g: types::Glossary) -> Option<Glossary> {
    Some(Glossary {
        name: Some(g.name).filter(|name| is_name(name))?,
        display_name: filled(g.display_name)?,
        description: g.description,
        revision: u32::try_from(g.revision).ok().filter(|&n| n > 0)?,
        updated_at: time(&g.updated_at)?,
    })
}

fn term(t: types::Term) -> Option<Term> {
    let (glossary, name) = split_fqn(&t.fully_qualified_name)?;
    if glossary != t.glossary || name != t.name {
        return None;
    }
    Some(Term {
        display_name: filled(t.display_name)?,
        description: t.description,
        synonyms: t.synonyms,
        status: filled(t.status)?,
        version: filled(t.version)?,
        updated_at: time(&t.updated_at)?,
        glossary: t.glossary,
        name: t.name,
        fqn: t.fully_qualified_name,
    })
}

fn revision(r: types::TermRevision) -> Option<Revision> {
    Some(Revision {
        version: filled(r.version)?,
        at: time(&r.created_at)?,
        source: r.source,
        deleted: r.deleted,
    })
}

fn waiting(p: types::Proposal) -> Option<Waiting> {
    if p.status != types::ProposalStatus::Pending {
        return None;
    }
    Some(Waiting {
        glossary: Some(p.glossary).filter(|name| is_name(name))?,
        term: match p.term {
            Some(term) => Some(Some(term).filter(|name| is_name(name))?),
            None => None,
        },
        kind: p.kind.as_str().to_owned(),
        at: time(&p.created_at)?,
    })
}

/// 時刻（UNIX のミリ秒）。生成した client が埋めた 1970-01-01（0）は、欄の無い答えとして読まない。
fn time(at: &DateTime) -> Option<i64> {
    at.to_millis().ok().filter(|&ms| ms != 0)
}

/// 空でない字（生成した client が埋めた空の字は、欄の無い答えとして読まない）。
fn filled(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}
