//! glossary-server を読む所（`upstream`）と控え（`shelf`）の試験。偽の呼ぶ先（作り物の用語）に向ける。
mod common;

use std::time::Duration;

use common::glossary_server::{Behavior, Fake, glossary, term};
use glossary_view::shelf::Shelf;
use glossary_view::upstream::{Trouble, Upstream};
use serde_json::json;

async fn sample() -> Fake {
    Fake::start(
        vec![glossary("second"), glossary("first")],
        vec![
            term("first.alpha", "[乙](/glossary/second.beta) を見る。"),
            term("first.gamma", "結びの無い用語。"),
            term(
                "second.beta",
                "[甲](https://docs.example/first/glossary.html#alpha) の仲間。",
            ),
        ],
    )
    .await
}

#[tokio::test]
async fn 全ての用語集と用語を読み_結びを拾う() {
    let fake = sample().await;
    let catalog = Upstream::new(&fake.api).catalog().await.unwrap();
    let glossaries: Vec<_> = catalog.glossaries().iter().map(|g| &g.name).collect();
    assert_eq!(glossaries, ["first", "second"]);
    let first = catalog.glossary("first").unwrap();
    assert_eq!(first.display_name, "用語集 first");
    assert_eq!(first.revision, 1);
    assert_eq!(first.updated_at, 1_798_243_200_000);
    let terms: Vec<_> = catalog.terms().iter().map(|t| &t.fqn).collect();
    assert_eq!(terms, ["first.alpha", "first.gamma", "second.beta"]);
    let alpha = catalog.term("first.alpha").unwrap();
    assert_eq!(alpha.display_name, "用語 alpha");
    assert_eq!(alpha.synonyms, ["別の名"]);
    assert_eq!(alpha.status, "Approved");
    assert_eq!(alpha.version, "0.1");
    assert_eq!(alpha.updated_at, 1_798_243_200_000);
    assert_eq!(catalog.links().len(), 2);
    assert_eq!(catalog.linking_to("first.alpha")[0].fqn, "second.beta");
    // 用語集の一覧 1 度と、用語集ごとの用語の一覧 2 度。
    assert_eq!(fake.asked(), 3);
}

#[tokio::test]
async fn 次のページが無くなるまで読む() {
    let terms = (0..7)
        .map(|n| term(&format!("first.term-{n}"), ""))
        .collect();
    let fake = Fake::start(vec![glossary("first"), glossary("second")], terms).await;
    fake.behave(Behavior {
        page: Some(3),
        ..Behavior::default()
    });
    let catalog = Upstream::new(&fake.api).catalog().await.unwrap();
    assert_eq!(catalog.terms().len(), 7);
    // 用語集 1 ページ・first の用語 3 ページ・second の用語 1 ページ。
    assert_eq!(fake.asked(), 5);
}

#[tokio::test]
async fn 用語集も用語も無ければ_空の控え() {
    let fake = Fake::start(Vec::new(), Vec::new()).await;
    let catalog = Upstream::new(&fake.api).catalog().await.unwrap();
    assert!(catalog.glossaries().is_empty());
    assert!(catalog.terms().is_empty());
}

#[tokio::test]
async fn 聞けない訳を_決まった訳にする() {
    // つながらない（待ち受けを閉じた port）。
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    assert_eq!(
        Upstream::new(&closed).catalog().await.unwrap_err(),
        Trouble::Unreachable
    );

    let fake = sample().await;
    let upstream = Upstream::new(&fake.api);
    // 誤りの答え。
    fake.behave(Behavior {
        status: Some(503),
        ..Behavior::default()
    });
    assert_eq!(
        upstream.catalog().await.unwrap_err(),
        Trouble::Returned(503)
    );
    // 次のページの印が進まない。
    fake.behave(Behavior {
        endless: true,
        ..Behavior::default()
    });
    assert_eq!(upstream.catalog().await.unwrap_err(), Trouble::Unreadable);
}

#[tokio::test(start_paused = true)]
async fn 答えない呼ぶ先は_待つ長さで切る() {
    let fake = sample().await;
    fake.behave(Behavior {
        delay: Some(Duration::from_secs(60)),
        ..Behavior::default()
    });
    assert_eq!(
        Upstream::new(&fake.api).catalog().await.unwrap_err(),
        Trouble::Slow
    );
}

#[tokio::test]
async fn 要る欄が無い_形が違う答えは_読めない答え() {
    let fake = sample().await;
    let upstream = Upstream::new(&fake.api);
    let mut no_time = term("first.alpha", "");
    no_time.as_object_mut().unwrap().remove("updatedAt");
    let mut no_display = term("first.alpha", "");
    no_display.as_object_mut().unwrap().remove("displayName");
    // 名（fullyQualifiedName）が、用語集の欄・名の欄と合わない。
    let mut mismatch = term("first.alpha", "");
    mismatch["fullyQualifiedName"] = json!("second.alpha");
    let mut bad_name = term("first.alpha", "");
    bad_name["fullyQualifiedName"] = json!("first.Alpha");
    for bad in [no_time, no_display, mismatch, bad_name] {
        fake.set_terms(vec![bad.clone()]);
        assert_eq!(
            upstream.catalog().await.unwrap_err(),
            Trouble::Unreadable,
            "{bad}"
        );
    }
    fake.set_terms(Vec::new());
    let mut no_revision = glossary("first");
    no_revision.as_object_mut().unwrap().remove("revision");
    let mut bad_glossary = glossary("first");
    bad_glossary["name"] = json!("First");
    for bad in [no_revision, bad_glossary] {
        fake.set_glossaries(vec![bad.clone()]);
        assert_eq!(
            upstream.catalog().await.unwrap_err(),
            Trouble::Unreadable,
            "{bad}"
        );
    }
}

#[tokio::test]
async fn 控えは_使う長さの間は読み直さず_過ぎれば読み直す() {
    let fake = sample().await;
    let shelf = Shelf::with_keep(Upstream::new(&fake.api), Duration::from_millis(300));
    let first = shelf.read().await.unwrap();
    assert!(first.stale.is_none());
    assert_eq!(first.catalog.terms().len(), 3);
    let asked = fake.asked();
    let again = shelf.read().await.unwrap();
    assert!(std::sync::Arc::ptr_eq(&first.catalog, &again.catalog));
    assert_eq!(fake.asked(), asked);

    fake.set_terms(vec![term("first.alpha", "")]);
    tokio::time::sleep(Duration::from_millis(400)).await;
    let later = shelf.read().await.unwrap();
    assert!(later.stale.is_none());
    assert_eq!(later.catalog.terms().len(), 1);
    assert!(fake.asked() > asked);
}

#[tokio::test]
async fn 読み直せなければ_前の控えに訳を添え_次にまた読み直す() {
    let fake = sample().await;
    let shelf = Shelf::with_keep(Upstream::new(&fake.api), Duration::ZERO);
    let first = shelf.read().await.unwrap();
    fake.behave(Behavior {
        status: Some(500),
        ..Behavior::default()
    });
    let stale = shelf.read().await.unwrap();
    assert_eq!(stale.stale, Some(Trouble::Returned(500)));
    assert!(std::sync::Arc::ptr_eq(&first.catalog, &stale.catalog));
    fake.behave(Behavior::default());
    let back = shelf.read().await.unwrap();
    assert!(back.stale.is_none());
    assert_eq!(back.catalog.terms().len(), 3);
}

#[tokio::test]
async fn 前の控えが無ければ_訳だけを返す() {
    let fake = sample().await;
    fake.behave(Behavior {
        status: Some(500),
        ..Behavior::default()
    });
    let shelf = Shelf::new(Upstream::new(&fake.api));
    assert_eq!(shelf.read().await.unwrap_err(), Trouble::Returned(500));
}

#[tokio::test]
async fn 同じ時の問い合わせは_1_度だけ読む() {
    let fake = sample().await;
    fake.behave(Behavior {
        delay: Some(Duration::from_millis(50)),
        ..Behavior::default()
    });
    let shelf = std::sync::Arc::new(Shelf::new(Upstream::new(&fake.api)));
    let (a, b, c) = tokio::join!(shelf.read(), shelf.read(), shelf.read());
    assert!(a.is_ok() && b.is_ok() && c.is_ok());
    assert_eq!(fake.asked(), 3);
}

#[tokio::test]
async fn 同じ時の問い合わせは_読めない時も_1_度だけ読み_同じ訳を使う() {
    let fake = sample().await;
    let shelf = std::sync::Arc::new(Shelf::with_keep(
        Upstream::new(&fake.api),
        Duration::from_millis(1),
    ));
    assert!(shelf.read().await.unwrap().stale.is_none());
    let asked = fake.asked();
    tokio::time::sleep(Duration::from_millis(20)).await;
    // 控えが古くなった後に、呼ぶ先が遅れて誤りを返す: 3 つのうち 1 つだけが読み直し、全てが前の控えと同じ訳を受ける。
    fake.behave(Behavior {
        status: Some(500),
        delay: Some(Duration::from_millis(50)),
        ..Behavior::default()
    });
    let (a, b, c) = tokio::join!(shelf.read(), shelf.read(), shelf.read());
    for reading in [a, b, c] {
        let reading = reading.unwrap();
        assert_eq!(reading.stale, Some(Trouble::Returned(500)));
        assert_eq!(reading.catalog.terms().len(), 3);
    }
    assert_eq!(fake.asked(), asked + 1);
    // その後に来た問い合わせは、また読み直す。
    assert_eq!(
        shelf.read().await.unwrap().stale,
        Some(Trouble::Returned(500))
    );
    assert_eq!(fake.asked(), asked + 2);

    // 前の控えが無い時も同じ（訳だけを、全てが受ける）。
    let empty = std::sync::Arc::new(Shelf::new(Upstream::new(&fake.api)));
    let asked = fake.asked();
    let (a, b, c) = tokio::join!(empty.read(), empty.read(), empty.read());
    for reading in [a, b, c] {
        assert_eq!(reading.unwrap_err(), Trouble::Returned(500));
    }
    assert_eq!(fake.asked(), asked + 1);
}
