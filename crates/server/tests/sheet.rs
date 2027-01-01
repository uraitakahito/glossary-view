//! 絵の画面が読むパス: `GET /api/catalog`。偽の呼ぶ先（作り物の用語）に向ける。
//! - 用語集・用語・結びを、絵に要る欄だけの JSON で返す（説明は、初めの段落の字だけ）。
//! - 読み直せない時は、前の控えに訳（`stale`）を添えて 200。控えが 1 度も無ければ 503 で、訳だけ。
mod common;

use axum::http::{StatusCode, header};
use common::glossary_server::{Behavior, Fake, glossary, term};
use common::{app, app_reading, get, send};
use glossary_view_core::sheet::{API, Refusal, Sheet};
use serde_json::{Value, json};

async fn sample() -> Fake {
    Fake::start(
        vec![glossary("second"), glossary("first"), glossary("empty")],
        vec![
            term(
                "first.alpha",
                "初めの **用語**。[乙](/glossary/second.beta) を見る。\n\n次の段落。",
            ),
            term("first.gamma", "結びの無い用語。"),
            term("second.beta", "[甲](/glossary/first.alpha) の仲間。"),
        ],
    )
    .await
}

#[tokio::test]
async fn 用語集と用語と結びを_絵に要る欄だけの_json_で返す() {
    let fake = sample().await;
    let (status, headers, body) = send(&app_reading(&fake.api), get(API)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-cache");
    assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_none());
    let json: Value = serde_json::from_str(&body).unwrap();
    // 用語集は名の順、用語は fqn の順。用語の `glossary` は、用語集の並びの番号。
    let names: Vec<&str> = json["glossaries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["empty", "first", "second"]);
    assert_eq!(
        json["terms"][0],
        json!({
            "fqn": "first.alpha",
            "glossary": 1,
            "displayName": json["terms"][0]["displayName"],
            "excerpt": "初めの 用語。乙 を見る。",
            // 説明の全文の字の数と、今のバージョンになった時刻（2026-12-26T00:00:00Z）。
            "length": 49,
            "updatedAt": 1798243200000_i64,
        })
    );
    assert_eq!(json["terms"][2]["fqn"], "second.beta");
    assert_eq!(json["terms"][2]["glossary"], 2);
    // 結びは、指す用語と指される用語の番号（甲 → 乙、乙 → 甲）。
    let mut links: Vec<[u32; 2]> = serde_json::from_value(json["links"].clone()).unwrap();
    links.sort();
    assert_eq!(links, [[0, 2], [2, 0]]);
    assert_eq!(json["stale"], Value::Null);
    // 芯の型で読める（画面と同じ読み方）。
    let sheet: Sheet = serde_json::from_str(&body).unwrap();
    assert_eq!((sheet.glossaries.len(), sheet.terms.len()), (3, 3));
}

#[tokio::test]
async fn 読み直せない時は_前の控えに訳を添えて返す() {
    let fake = sample().await;
    let app = glossary_view::app_with(glossary_view::Config {
        upstream: fake.api.clone(),
        keep: std::time::Duration::from_millis(1),
        ..glossary_view::Config::default()
    });
    let (status, _, _) = send(&app, get(API)).await;
    assert_eq!(status, StatusCode::OK);
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    fake.behave(Behavior {
        status: Some(500),
        ..Behavior::default()
    });
    let (status, _, body) = send(&app, get(API)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let sheet: Sheet = serde_json::from_str(&body).unwrap();
    assert_eq!(sheet.terms.len(), 3);
    assert_eq!(
        sheet.stale,
        Some(Refusal {
            trouble: "returned".to_owned(),
            status: Some(500),
        })
    );
}

#[tokio::test]
async fn 控えが無ければ_503_で訳だけを返す() {
    let (status, headers, body) = send(&app(), get(API)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let refusal: Refusal = serde_json::from_str(&body).unwrap();
    assert_eq!(
        refusal,
        Refusal {
            trouble: "unreachable".to_owned(),
            status: None,
        }
    );
}
