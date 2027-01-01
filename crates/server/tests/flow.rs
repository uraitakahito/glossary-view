//! 流れの見方が読むパス: `GET /api/flow`。偽の呼ぶ先（作り物の用語）に向ける。
//! - `/api/catalog` と同じ答えに、バージョンの上がり（`steps`）と承認待ちの提案（`pending`）を足す。
//! - バージョンの履歴は、用語のバージョンが変わった時だけ読み直す。読めない時は、読めた所までと訳（`stale`）を返す。
mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::glossary_server::{Behavior, Fake, glossary, proposal, revision, term};
use common::{app_reading, get, send};
use glossary_view_core::sheet::{FLOW_API, Pending, Refusal, Sheet, Step};

async fn sample() -> Fake {
    let fake = Fake::start(
        vec![glossary("second"), glossary("first")],
        vec![
            term("first.alpha", "初めの用語。"),
            term("first.gamma", "次の用語。"),
            term("second.beta", "別の用語集の用語。"),
        ],
    )
    .await;
    // alpha は 2 つのバージョン（新しい順に答える）。ほかは、今のバージョン 1 つ。
    fake.set_revisions(vec![
        revision("first.alpha", "0.1", "2026-12-26T00:00:00Z", "proposal"),
        revision("first.alpha", "0.0", "2026-12-20T00:00:00Z", "import"),
    ]);
    fake.set_proposals(vec![
        proposal(
            "p3",
            "first",
            "alpha",
            "term_update",
            "approved",
            "2026-12-25T00:00:00Z",
        ),
        proposal(
            "p2",
            "first",
            "new-term",
            "term_create",
            "pending",
            "2026-12-28T00:00:00Z",
        ),
        proposal(
            "p1",
            "second",
            "beta",
            "term_update",
            "pending",
            "2026-12-27T00:00:00Z",
        ),
        proposal(
            "p0",
            "first",
            "",
            "glossary_update",
            "pending",
            "2026-12-29T00:00:00Z",
        ),
    ]);
    fake
}

async fn read(app: &axum::Router) -> Sheet {
    let (status, _, body) = send(app, get(FLOW_API)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_str(&body).unwrap()
}

const DAY: i64 = 86_400_000;
/// 2026-12-26T00:00:00Z。
const BASE: i64 = 1_798_243_200_000;

#[tokio::test]
async fn バージョンの上がりを用語ごとに古い順で_承認待ちの提案を出した順で返す() {
    let fake = sample().await;
    let sheet = read(&app_reading(&fake.api)).await;
    assert_eq!(sheet.terms.len(), 3);
    assert_eq!(sheet.stale, None);
    let step = |term: u32, version: &str, at: i64, source: &str| Step {
        term,
        version: version.to_owned(),
        at,
        source: source.to_owned(),
        deleted: false,
    };
    assert_eq!(
        sheet.steps,
        [
            step(0, "0.0", BASE - 6 * DAY, "import"),
            step(0, "0.1", BASE, "proposal"),
            step(1, "0.1", BASE, "import"),
            step(2, "0.1", BASE, "import"),
        ]
    );
    // 承認済みの提案は出さない。今の用語に無い用語への提案と、用語集への提案は、用語の番号を持たない。
    let pending = |glossary: u32, term: Option<u32>, kind: &str, days: i64| Pending {
        glossary,
        term,
        kind: kind.to_owned(),
        at: BASE + days * DAY,
    };
    assert_eq!(
        sheet.pending,
        [
            pending(1, Some(2), "term_update", 1),
            pending(0, None, "term_create", 2),
            pending(0, None, "glossary_update", 3),
        ]
    );
}

#[tokio::test]
async fn バージョンの履歴は_用語のバージョンが変わった時だけ読み直す() {
    let fake = sample().await;
    let app = glossary_view::app_with(glossary_view::Config {
        upstream: fake.api.clone(),
        keep: Duration::from_millis(50),
        ..glossary_view::Config::default()
    });
    read(&app).await;
    // 用語集 1・用語 2（用語集ごと）・履歴 3（用語ごと）・提案 1。
    assert_eq!(fake.asked(), 7);
    // 控えの長さ（試験は 50ms）を過ぎた後は、用語集と用語と提案だけを読み直す。
    tokio::time::sleep(Duration::from_millis(80)).await;
    read(&app).await;
    assert_eq!(fake.asked(), 7 + 4);
    // 用語 1 つのバージョンが上がると、その用語の履歴だけを読み直す。
    let mut newer = term("second.beta", "別の用語集の用語。");
    newer["version"] = "0.2".into();
    newer["updatedAt"] = "2026-12-30T00:00:00Z".into();
    fake.set_terms(vec![
        term("first.alpha", "初めの用語。"),
        term("first.gamma", "次の用語。"),
        newer,
    ]);
    tokio::time::sleep(Duration::from_millis(80)).await;
    let sheet = read(&app).await;
    assert_eq!(fake.asked(), 7 + 4 + 5);
    let last = sheet.steps.last().unwrap();
    assert_eq!(
        (last.term, last.version.as_str(), last.at),
        (2, "0.2", BASE + 4 * DAY)
    );
}

#[tokio::test]
async fn 控えが無ければ_503_で訳だけを返す() {
    let fake = sample().await;
    fake.behave(Behavior {
        status: Some(500),
        ..Behavior::default()
    });
    let (status, _, body) = send(&app_reading(&fake.api), get(FLOW_API)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let refusal: Refusal = serde_json::from_str(&body).unwrap();
    assert_eq!(
        (refusal.trouble.as_str(), refusal.status),
        ("returned", Some(500))
    );
}

#[tokio::test]
async fn 答えない呼ぶ先でも_守りの層の時間切れより前に_前の中身と訳を返す() {
    let fake = sample().await;
    let app = app_reading(&fake.api);
    let first = read(&app).await;
    assert_eq!((first.steps.len(), first.stale.clone()), (4, None));
    // ここから時計を止める（初めの読みは、本物の時計で読ませる。止めた時計は、通信を待つ間に先へ進むため）。
    tokio::time::pause();
    // 控えの長さ（10 秒）が過ぎた後、呼ぶ先が答えなくなる。用語集と用語の読み直しが待つ長さ（4 秒）を使い切るので、
    // 履歴と提案の読みには残りが無い。それでも、層の時間切れ（5 秒）の 503 でなく、前に読めた中身と訳を返す。
    tokio::time::advance(Duration::from_secs(11)).await;
    fake.behave(Behavior {
        delay: Some(Duration::from_secs(60)),
        ..Behavior::default()
    });
    let asked = tokio::time::Instant::now();
    let sheet = read(&app).await;
    assert!(
        asked.elapsed() < Duration::from_millis(4500),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(
        sheet.stale,
        Some(Refusal {
            trouble: "slow".to_owned(),
            status: None,
        })
    );
    assert_eq!((sheet.steps, sheet.pending), (first.steps, first.pending));
}

#[tokio::test]
async fn 履歴を読めない時は_今のバージョンだけを出し_訳を添える() {
    let fake = sample().await;
    let app = app_reading(&fake.api);
    // 用語の控えを先に読ませ（/api/catalog）、その後に呼ぶ先を誤りにする。
    let (status, _, _) = send(&app, get(glossary_view_core::sheet::API)).await;
    assert_eq!(status, StatusCode::OK);
    fake.behave(Behavior {
        status: Some(500),
        ..Behavior::default()
    });
    let sheet = read(&app).await;
    assert_eq!(
        sheet.stale,
        Some(Refusal {
            trouble: "returned".to_owned(),
            status: Some(500),
        })
    );
    // 用語ごとに、今のバージョン 1 つ（でき方は分からない）。
    assert_eq!(sheet.steps.len(), 3);
    assert!(
        sheet
            .steps
            .iter()
            .all(|s| s.version == "0.1" && s.at == BASE && s.source.is_empty())
    );
    assert!(sheet.pending.is_empty());
    // 戻れば、履歴を読む。
    fake.behave(Behavior::default());
    let sheet = read(&app).await;
    assert_eq!(sheet.stale, None);
    assert_eq!(sheet.steps.len(), 4);
    assert_eq!(sheet.pending.len(), 3);
}
