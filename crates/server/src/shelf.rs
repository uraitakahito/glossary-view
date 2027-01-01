//! 控え: 呼ぶ先から読んだ全ての用語集と用語を、memory に持つ所。disk には書かない。
//!
//! - 読んでから [`KEEP`] の間は、呼ぶ先に聞かずに、持っている控えを返す（頁を開くたびに、呼ぶ先を読み直さない）。
//! - 過ぎていれば読み直す。同じ時に来た問い合わせは、1 つが読み直すのを待ち、その結果を使う（読めた時は同じ控え、
//!   読めなかった時は同じ訳。待った問い合わせが、順に呼ぶ先を読み直すことはしない）。
//! - 読み直せなかった時は、前の控えが在ればそれを返し、読めなかった訳を添える（[`Reading::stale`]）。
//!   その後に来た問い合わせで、また読み直す。前の控えが無ければ、訳だけを返す。
use std::sync::Arc;
use std::time::Duration;

use glossary_view_core::catalog::Catalog;
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::upstream::{Trouble, Upstream};

/// 読んだ控えを、読み直さずに使う長さ。
pub const KEEP: Duration = Duration::from_secs(10);

/// 控えの置き場。
#[derive(Debug)]
pub struct Shelf {
    upstream: Upstream,
    keep: Duration,
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    kept: Option<Kept>,
    /// いちばん後の読み直しが読めなかった時の、終わった時刻と訳（読めたら消す）。
    failed: Option<(Instant, Trouble)>,
}

#[derive(Debug)]
struct Kept {
    /// 読み直さずに使える終わり（読み直せなかった後は、過ぎた時刻のまま）。
    fresh_until: Instant,
    catalog: Arc<Catalog>,
}

/// 読んだ控え。
#[derive(Clone, Debug)]
pub struct Reading {
    pub catalog: Arc<Catalog>,
    /// 今は読み直せず、前の控えを返した時の、読めなかった訳。
    pub stale: Option<Trouble>,
}

impl Shelf {
    pub fn new(upstream: Upstream) -> Self {
        Self::with_keep(upstream, KEEP)
    }

    /// 使う長さを渡す（試験は短くする）。
    pub fn with_keep(upstream: Upstream, keep: Duration) -> Self {
        Self {
            upstream,
            keep,
            state: Mutex::new(State::default()),
        }
    }

    /// 控えを読む（上の決まり）。
    pub async fn read(&self) -> Result<Reading, Trouble> {
        let asked = Instant::now();
        // 読み直す間も鍵を持ったままにする（同じ時の問い合わせが、それぞれ呼ぶ先を読まないように）。
        let mut state = self.state.lock().await;
        if let Some(kept) = state.kept.as_ref()
            && Instant::now() < kept.fresh_until
        {
            return Ok(Reading {
                catalog: kept.catalog.clone(),
                stale: None,
            });
        }
        // 鍵を待つ間に、ほかの問い合わせの読み直しが読めずに終わっていれば、その訳を使う（読み直さない）。
        if let Some((at, trouble)) = state.failed
            && asked <= at
        {
            return state.stale(trouble);
        }
        match self.upstream.catalog().await {
            Ok(catalog) => {
                let catalog = Arc::new(catalog);
                state.kept = Some(Kept {
                    fresh_until: Instant::now() + self.keep,
                    catalog: catalog.clone(),
                });
                state.failed = None;
                Ok(Reading {
                    catalog,
                    stale: None,
                })
            }
            Err(trouble) => {
                state.failed = Some((Instant::now(), trouble));
                state.stale(trouble)
            }
        }
    }
}

impl State {
    /// 読めなかった時の答え: 前の控えが在れば、訳を添えて返す。無ければ、訳だけ。
    fn stale(&self, trouble: Trouble) -> Result<Reading, Trouble> {
        match self.kept.as_ref() {
            Some(kept) => Ok(Reading {
                catalog: kept.catalog.clone(),
                stale: Some(trouble),
            }),
            None => Err(trouble),
        }
    }
}
