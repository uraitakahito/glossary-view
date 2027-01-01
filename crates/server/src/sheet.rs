//! 絵の画面が読むパス: `GET /api/catalog`。
//!
//! 控え（[`Shelf`]）の用語集・用語・結びを、絵に要る欄だけの形（[`Sheet`]）にして JSON で返す。
//! - 読めた時・前の控えを返す時は 200（前の控えの時は、`stale` に読めなかった訳）。
//! - 控えが 1 度も読めていない時は 503 で、本文は読めなかった訳（[`Refusal`]）。
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use glossary_view_core::catalog::Catalog;
use glossary_view_core::sheet::{Refusal, Sheet, SheetGlossary, SheetTerm};

use crate::markdown::excerpt;
use crate::shelf::Shelf;
use crate::upstream::Trouble;

/// 用語 1 つに付ける、説明の初めの字の数。
const EXCERPT: usize = 160;

/// `GET /api/catalog`。
pub(crate) async fn sheet(State(shelf): State<Arc<Shelf>>) -> Response {
    match shelf.read().await {
        Ok(reading) => json(
            StatusCode::OK,
            serde_json::to_string(&build(&reading.catalog, reading.stale.map(refusal))),
        ),
        Err(trouble) => json(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::to_string(&refusal(trouble)),
        ),
    }
}

/// 控えを、絵に要る欄だけの形にする。
pub fn build(catalog: &Catalog, stale: Option<Refusal>) -> Sheet {
    let glossaries: Vec<SheetGlossary> = catalog
        .glossaries()
        .iter()
        .map(|glossary| SheetGlossary {
            name: glossary.name.clone(),
            display_name: glossary.display_name.clone(),
        })
        .collect();
    let terms = catalog
        .terms()
        .iter()
        .map(|term| SheetTerm {
            fqn: term.fqn.clone(),
            // 用語集の一覧に無い用語集の用語は、控えが持たない（無ければ、初めの用語集に寄せる）。
            glossary: glossaries
                .iter()
                .position(|glossary| glossary.name == term.glossary)
                .map_or(0, index),
            display_name: term.display_name.clone(),
            excerpt: excerpt(&term.description, EXCERPT),
            length: u32::try_from(term.description.chars().count()).unwrap_or(u32::MAX),
            updated_at: term.updated_at,
        })
        .collect();
    let links = catalog
        .links()
        .iter()
        .map(|link| [index(link.from), index(link.to)])
        .collect();
    Sheet {
        glossaries,
        terms,
        links,
        stale,
        ..Sheet::default()
    }
}

/// 並びの番号（控えの用語の数は、u32 に収まる）。
fn index(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

pub(crate) fn refusal(trouble: Trouble) -> Refusal {
    let (trouble, status) = match trouble {
        Trouble::Unreachable => ("unreachable", None),
        Trouble::Slow => ("slow", None),
        Trouble::Returned(status) => ("returned", Some(status)),
        Trouble::Unreadable => ("unreadable", None),
    };
    Refusal {
        trouble: trouble.to_owned(),
        status,
    }
}

/// JSON の答え。JSON にできなければ（型の作りの誤り）、500。
pub(crate) fn json(status: StatusCode, body: serde_json::Result<String>) -> Response {
    let Ok(body) = body else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    (
        status,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
        ],
        body,
    )
        .into_response()
}
