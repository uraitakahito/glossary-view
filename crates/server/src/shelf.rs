//! 控え: 呼ぶ先から読んだ全ての用語集と用語を、memory に持つ所。disk には書かない。
//!
//! - 読んでから [`KEEP`] の間は、呼ぶ先に聞かずに、持っている控えを返す（頁を開くたびに、呼ぶ先を読み直さない）。
//! - 過ぎていれば読み直す。同じ時に来た問い合わせは、1 つが読み直すのを待ち、同じ控えを使う。
//! - 読み直せなかった時は、前の控えが在ればそれを返し、読めなかった訳を添える（[`Reading::stale`]）。
//!   次の問い合わせで、また読み直す。前の控えが無ければ、訳だけを返す。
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
    kept: Mutex<Option<Kept>>,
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
            kept: Mutex::new(None),
        }
    }

    /// 控えを読む（上の決まり）。
    pub async fn read(&self) -> Result<Reading, Trouble> {
        // 読み直す間も鍵を持ったままにする（同じ時の問い合わせが、それぞれ呼ぶ先を読まないように）。
        let mut kept = self.kept.lock().await;
        if let Some(kept) = kept.as_ref()
            && Instant::now() < kept.fresh_until
        {
            return Ok(Reading {
                catalog: kept.catalog.clone(),
                stale: None,
            });
        }
        match self.upstream.catalog().await {
            Ok(catalog) => {
                let catalog = Arc::new(catalog);
                *kept = Some(Kept {
                    fresh_until: Instant::now() + self.keep,
                    catalog: catalog.clone(),
                });
                Ok(Reading {
                    catalog,
                    stale: None,
                })
            }
            Err(trouble) => match kept.as_ref() {
                Some(kept) => Ok(Reading {
                    catalog: kept.catalog.clone(),
                    stale: Some(trouble),
                }),
                None => Err(trouble),
            },
        }
    }
}
