//! 頁（一覧・用語 1 つ・無い頁・読めない時）の試験。偽の呼ぶ先（作り物の用語）に向ける。
mod common;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use common::glossary_server::{Behavior, Fake, glossary, term};
use common::{app, app_reading, send};

async fn sample() -> Fake {
    let mut second = glossary("second");
    second["description"] = "2 つ目の **用語集**。".into();
    let mut alpha = term(
        "first.alpha",
        "初めの用語。[乙](/glossary/second.beta) を見る。\n\n<script>alert(1)</script>\n\n前の [悪](javascript:alert(1)) の後。",
    );
    alpha["displayName"] = "甲 <Alpha> & \"co\"".into();
    alpha["synonyms"] = serde_json::json!(["first letter", "<b>太</b>"]);
    Fake::start(
        vec![glossary("first"), second, glossary("empty")],
        vec![
            alpha,
            term("first.gamma", "結びの無い用語。"),
            term("second.beta", "[甲](/glossary/first.alpha) の仲間。"),
        ],
    )
    .await
}

fn ask(path: &str, language: Option<&str>) -> Request {
    let mut request = Request::builder()
        .uri(path)
        .header(header::HOST, "127.0.0.1:8826");
    if let Some(language) = language {
        request = request.header(header::ACCEPT_LANGUAGE, language);
    }
    request.body(Body::empty()).unwrap()
}

async fn get(app: &Router, path: &str) -> (StatusCode, HeaderMap, String) {
    send(app, ask(path, None)).await
}

fn text<'a>(headers: &'a HeaderMap, name: &header::HeaderName) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// 頁の決まり: HTML・CSP・no-cache・言語の header・script と inline の style が無い・配る file を指す。
fn page(headers: &HeaderMap, html: &str, lang: &str) {
    assert_eq!(
        text(headers, &header::CONTENT_TYPE),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        text(headers, &header::CONTENT_SECURITY_POLICY),
        Some(glossary_view::CSP)
    );
    assert_eq!(text(headers, &header::CACHE_CONTROL), Some("no-cache"));
    assert_eq!(text(headers, &header::VARY), Some("Accept-Language"));
    assert_eq!(text(headers, &header::CONTENT_LANGUAGE), Some(lang));
    assert!(html.starts_with("<!doctype html>"), "{html}");
    assert!(html.contains(&format!("<html lang=\"{lang}\">")), "{html}");
    assert!(
        html.contains("<link rel=\"stylesheet\" href=\"/app.css\">"),
        "{html}"
    );
    assert!(
        html.contains("<link rel=\"icon\" type=\"image/svg+xml\" href=\"/favicon.svg\">"),
        "{html}"
    );
    // 上の帯に、絵の見方（星図・地図）への link。
    assert!(html.contains("<a href=\"/stars\">"), "{html}");
    assert!(html.contains("<a href=\"/map\">"), "{html}");
    assert!(html.contains("<a href=\"/flow\">"), "{html}");
    assert!(!html.contains("<script"), "{html}");
    assert!(!html.contains("<style"), "{html}");
    assert!(!html.contains("style="), "{html}");
    // 出来事の属性（onload など）が無い。
    let handler = html.split(" on").skip(1).any(|rest| {
        rest.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase())
        })
    });
    assert!(!handler, "{html}");
    assert!(!html.contains("javascript:"), "{html}");
}

#[tokio::test]
async fn 一覧は_用語集ごとに_用語を名の順で出す() {
    let fake = sample().await;
    let app = app_reading(&fake.api);
    let (status, headers, html) = get(&app, "/").await;
    assert_eq!(status, StatusCode::OK, "{html}");
    page(&headers, &html, "ja");
    assert!(
        html.contains("<title>用語集 - glossary-view</title>"),
        "{html}"
    );
    // 用語集 3 つ（名の順: empty・first・second）と、その用語。
    let at = |needle: &str| {
        html.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {html}"))
    };
    assert!(at("<section id=\"empty\">") < at("<section id=\"first\">"));
    assert!(at("<section id=\"first\">") < at("<section id=\"second\">"));
    assert!(at("href=\"/glossary/first.alpha\"") < at("href=\"/glossary/first.gamma\""));
    assert!(at("href=\"/glossary/first.gamma\"") < at("href=\"/glossary/second.beta\""));
    assert!(
        html.contains("用語集 first <span class=\"count\">2 語</span>"),
        "{html}"
    );
    assert!(
        html.contains("この用語集に、用語はまだありません。"),
        "{html}"
    );
    assert!(
        html.contains("<p>2 つ目の <strong>用語集</strong>。</p>"),
        "{html}"
    );
    // 表示名は escape し、説明は初めの段落の字だけ。
    assert!(
        html.contains("甲 &lt;Alpha&gt; &amp; &quot;co&quot;"),
        "{html}"
    );
    assert!(html.contains("<p>初めの用語。乙 を見る。</p>"), "{html}");
    // 探す欄。
    assert!(
        html.contains("<form action=\"/\" method=\"get\" role=\"search\"><input type=\"search\" name=\"q\" value=\"\""),
        "{html}"
    );
}

#[tokio::test]
async fn 用語集が無ければ_そう出す() {
    let fake = Fake::start(Vec::new(), Vec::new()).await;
    let (status, _, html) = get(&app_reading(&fake.api), "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("用語集は、まだありません。"), "{html}");
}

#[tokio::test]
async fn 探すと_当たる用語だけを出し_探した字を欄に残す() {
    let fake = sample().await;
    let app = app_reading(&fake.api);
    let (status, headers, html) = get(&app, "/?q=first+LETTER").await;
    assert_eq!(status, StatusCode::OK);
    page(&headers, &html, "ja");
    assert!(
        html.contains("「first LETTER」を含む用語 <span class=\"count\">1 語</span>"),
        "{html}"
    );
    assert!(html.contains("href=\"/glossary/first.alpha\""), "{html}");
    assert!(!html.contains("href=\"/glossary/first.gamma\""), "{html}");
    assert!(html.contains("name=\"q\" value=\"first LETTER\""), "{html}");
    assert!(html.contains("<a href=\"/\">一覧へ戻る</a>"), "{html}");

    // 当たらない時と、探す字の escape。
    let (_, _, html) = get(&app, "/?q=%3Cb%3E%22x").await;
    assert!(html.contains("当たる用語はありません。"), "{html}");
    assert!(html.contains("value=\"&lt;b&gt;&quot;x\""), "{html}");
    assert!(!html.contains("<b>"), "{html}");

    // 空の字・読めない字は、一覧。
    for path in ["/?q=", "/?q=+++", "/?q=%ZZ", "/?x=1"] {
        let (status, _, html) = get(&app, path).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(html.contains("<section id=\"first\">"), "{path}: {html}");
    }
}

#[tokio::test]
async fn 用語の頁は_欄と説明と結びを出す() {
    let fake = sample().await;
    let app = app_reading(&fake.api);
    let (status, headers, html) = get(&app, "/glossary/first.alpha").await;
    assert_eq!(status, StatusCode::OK, "{html}");
    page(&headers, &html, "ja");
    assert!(
        html.contains("<title>甲 &lt;Alpha&gt; &amp; &quot;co&quot; - glossary-view</title>"),
        "{html}"
    );
    assert!(
        html.contains("<h1>甲 &lt;Alpha&gt; &amp; &quot;co&quot;</h1>"),
        "{html}"
    );
    assert!(
        html.contains("<a href=\"/#first\">用語集 first</a>"),
        "{html}"
    );
    assert!(html.contains("<code>first.alpha</code>"), "{html}");
    // 星図で、この用語を選んで開く link。
    assert!(
        html.contains("<a class=\"on-stars\" href=\"/stars#first.alpha\">星図で見る</a> <a class=\"on-map\" href=\"/map#first.alpha\">地図で見る</a> <a class=\"on-flow\" href=\"/flow#first.alpha\">流れで見る</a>"),
        "{html}"
    );
    assert!(html.contains("<dt>状態</dt><dd>Approved</dd>"), "{html}");
    assert!(html.contains("<dt>バージョン</dt><dd>0.1</dd>"), "{html}");
    assert!(
        html.contains("<time datetime=\"2026-12-26T00:00:00Z\">2026-12-26T00:00:00Z</time>"),
        "{html}"
    );
    assert!(
        html.contains("<dt>同義語</dt><dd>first letter・&lt;b&gt;太&lt;/b&gt;</dd>"),
        "{html}"
    );
    // 説明: link は残り、生の HTML は字になり、悪い行き先は link にならない。
    assert!(
        html.contains("<a href=\"/glossary/second.beta\">乙</a>"),
        "{html}"
    );
    assert!(
        html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"),
        "{html}"
    );
    assert!(html.contains("<p>前の 悪 の後。</p>"), "{html}");
    // 結び（両方の向き）。
    let out = html.find("この用語が指す用語").unwrap();
    let inward = html.find("この用語を指す用語").unwrap();
    assert!(out < inward);
    assert_eq!(
        html[out..]
            .matches("<a href=\"/glossary/second.beta\">用語 beta</a>")
            .count(),
        2,
        "{html}"
    );

    // 結びの無い用語。
    let (_, _, html) = get(&app, "/glossary/first.gamma").await;
    assert_eq!(
        html.matches("<p class=\"mute\">ありません。</p>").count(),
        2,
        "{html}"
    );
}

#[tokio::test]
async fn 無い用語と_名の形でない道と_無い道は_404_の頁() {
    let fake = sample().await;
    let app = app_reading(&fake.api);
    let (status, headers, html) = get(&app, "/glossary/first.missing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    page(&headers, &html, "ja");
    assert!(
        html.contains("用語「first.missing」は、まだ取り込まれていません。"),
        "{html}"
    );
    assert!(html.contains("<a href=\"/\">一覧へ戻る</a>"), "{html}");
    let asked = fake.asked();
    for path in [
        "/glossary/first",
        "/glossary/First.alpha",
        "/glossary/first.alpha.more",
        "/glossary/%3Cb%3E.x",
    ] {
        let (status, headers, html) = get(&app, path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        page(&headers, &html, "ja");
        assert!(
            html.contains("用語の名は「&lt;用語集の名&gt;.&lt;用語の名&gt;」の形です。"),
            "{path}: {html}"
        );
    }
    for path in [
        "/no/such",
        "/glossary",
        "/glossary/",
        "/glossary/first.alpha/",
        "/index.html",
    ] {
        let (status, headers, html) = get(&app, path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        page(&headers, &html, "ja");
        assert!(
            html.contains("この道に、頁はありません。"),
            "{path}: {html}"
        );
    }
    // 名の形でない道と無い道では、呼ぶ先に聞かない。
    assert_eq!(fake.asked(), asked);
}

#[tokio::test]
async fn 言語は_accept_language_で選ぶ() {
    let fake = sample().await;
    let app = app_reading(&fake.api);
    let (_, headers, html) = send(&app, ask("/", Some("en-US,en;q=0.9"))).await;
    page(&headers, &html, "en");
    assert!(html.contains("<h1>Glossaries</h1>"), "{html}");
    assert!(
        html.contains("<span class=\"count\">2 terms</span>"),
        "{html}"
    );
    let (_, headers, html) = send(&app, ask("/glossary/first.alpha", Some("en"))).await;
    page(&headers, &html, "en");
    assert!(html.contains("<dt>Status</dt>"), "{html}");
    assert!(html.contains("Terms that refer to this term"), "{html}");
    assert!(html.contains("Show on the star map"), "{html}");
    assert!(html.contains("Show on the map"), "{html}");
    assert!(html.contains("Show on the timeline"), "{html}");
    let (status, headers, html) = send(&app, ask("/glossary/first.missing", Some("en"))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    page(&headers, &html, "en");
    assert!(
        html.contains("The term “first.missing” has not been imported yet."),
        "{html}"
    );
    let (_, headers, html) = send(&app, ask("/", Some("fr"))).await;
    page(&headers, &html, "ja");
}

#[tokio::test]
async fn 呼ぶ先を読めなければ_503_の頁で_訳を出す() {
    // つながらない（試験の既定の聞く先は、誰も待ち受けない口）。
    for path in ["/", "/glossary/first.alpha", "/?q=a"] {
        let (status, headers, html) = get(&app(), path).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        page(&headers, &html, "ja");
        assert!(
            html.contains("<h1>用語集を読めません</h1>"),
            "{path}: {html}"
        );
        assert!(
            html.contains("用語集のサーバーにつながりません。"),
            "{path}: {html}"
        );
        // 聞く先の URL は出さない。
        assert!(!html.contains("127.0.0.1:1"), "{path}: {html}");
    }
    let fake = sample().await;
    fake.behave(Behavior {
        status: Some(500),
        ..Behavior::default()
    });
    let (status, _, html) = send(&app_reading(&fake.api), ask("/", Some("en"))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        html.contains("The glossary server returned an error (500)."),
        "{html}"
    );
    // 本文の字は出さない。
    assert!(!html.contains("本文の字"), "{html}");
}

#[tokio::test]
async fn 読み直せない時は_前の控えを出し_頁の頭に訳を出す() {
    let fake = sample().await;
    let app = glossary_view::app_with(glossary_view::Config {
        upstream: fake.api.clone(),
        keep: std::time::Duration::from_millis(1),
        ..glossary_view::Config::default()
    });
    let (status, _, html) = get(&app, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(!html.contains("class=\"notice\""), "{html}");
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    fake.behave(Behavior {
        status: Some(500),
        ..Behavior::default()
    });
    let notice = "<p class=\"notice\" role=\"status\">今は用語集を読み直せないので、前に読んだ中身を出しています。 用語集のサーバーが、誤りを返しました（500）。</p>";
    for path in ["/", "/?q=alpha", "/glossary/first.alpha"] {
        let (status, headers, html) = get(&app, path).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        page(&headers, &html, "ja");
        assert!(html.contains(notice), "{path}: {html}");
        assert!(html.contains("first.alpha"), "{path}: {html}");
    }
    // 無い用語の頁（404）にも、知らせを出す。
    let (status, _, html) = get(&app, "/glossary/first.missing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(html.contains(notice), "{html}");
    assert!(html.contains("まだ取り込まれていません"), "{html}");
}

#[tokio::test]
async fn head_は_get_と同じ状態と_header_で_本文なし() {
    let fake = sample().await;
    let app = app_reading(&fake.api);
    for (path, want) in [
        ("/", StatusCode::OK),
        ("/glossary/first.alpha", StatusCode::OK),
        ("/glossary/first.missing", StatusCode::NOT_FOUND),
    ] {
        let mut head = ask(path, None);
        *head.method_mut() = axum::http::Method::HEAD;
        let (status, headers, body) = send(&app, head).await;
        assert_eq!(status, want, "{path}");
        assert!(body.is_empty(), "{path}");
        let (_, get_headers, get_body) = get(&app, path).await;
        assert_eq!(
            text(&headers, &header::CONTENT_LENGTH),
            Some(get_body.len().to_string().as_str()),
            "{path}"
        );
        assert_eq!(
            headers.get(header::CONTENT_TYPE),
            get_headers.get(header::CONTENT_TYPE),
            "{path}"
        );
    }
}
