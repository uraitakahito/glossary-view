//! 頁: 一覧（`/`）と、用語 1 つの頁（`/glossary/<用語集の名>.<用語の名>`）。server が HTML を組んで返す。
//!
//! - script は持たない（CSP も許さない）。style は `/app.css` だけ。inline の `<style>` と `style` 属性は書かない。
//! - 呼ぶ先から読んだ字（名・表示名・同義語・状態・バージョン）は、全て escape して出す。説明（Markdown）は [`crate::markdown`] で HTML にする。
//! - 言語は `Accept-Language` で選ぶ（[`crate::words`]）。答えに `Vary: Accept-Language` と `Content-Language` を付ける。
//! - 控えを読めない時（前の控えも無い）は 503 の頁、用語が無い時は 404 の頁。前の控えを出す時は、頁の頭にその訳を出す。
//! - 答えは `Cache-Control: no-cache`（ブラウザに古い頁を持たせない）。
use std::fmt::Write;
use std::sync::Arc;

use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use glossary_view_core::NAME;
use glossary_view_core::catalog::{Catalog, Glossary, Term};
use glossary_view_core::links::split_fqn;

use crate::markdown;
use crate::shelf::{Reading, Shelf};
use crate::upstream::Trouble;
use crate::words::{Lang, Words};

/// 一覧の行に出す、説明の初めの字の数。
const EXCERPT: usize = 120;

/// 探す字の上限（字の数）。越えた分は読まない。
const QUERY_LIMIT: usize = 200;

/// `GET /`: 一覧。`?q=<字>` が在れば、探した結果。
pub(crate) async fn index(
    State(shelf): State<Arc<Shelf>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    let lang = lang_of(&headers);
    let words = lang.words();
    let q = query
        .as_deref()
        .and_then(|query| param(query, "q"))
        .map(|q| q.trim().chars().take(QUERY_LIMIT).collect::<String>())
        .filter(|q| !q.is_empty());
    let reading = match shelf.read().await {
        Ok(reading) => reading,
        Err(trouble) => return troubled(lang, trouble),
    };
    let mut body = String::new();
    stale(&mut body, &reading, words);
    match &q {
        Some(q) => results(&mut body, &reading.catalog, q, words),
        None => list(&mut body, &reading.catalog, words),
    }
    page(StatusCode::OK, lang, words.glossaries, q.as_deref(), &body)
}

/// `GET /glossary/<項>`: 用語 1 つの頁。
pub(crate) async fn term(
    State(shelf): State<Arc<Shelf>>,
    headers: HeaderMap,
    Path(fqn): Path<String>,
) -> Response {
    let lang = lang_of(&headers);
    let words = lang.words();
    if split_fqn(&fqn).is_none() {
        return missing(lang, "", &escape(words.bad_name));
    }
    let reading = match shelf.read().await {
        Ok(reading) => reading,
        Err(trouble) => return troubled(lang, trouble),
    };
    let catalog = &reading.catalog;
    let mut body = String::new();
    stale(&mut body, &reading, words);
    let Some(term) = catalog.term(&fqn) else {
        // 前の控えで答えている時は、無い用語の頁にも知らせを出す（読み直せない間に足された用語かもしれない）。
        let message = words.not_imported.replace("{name}", &escape(&fqn));
        return missing(lang, &body, &message);
    };
    let glossary_name = catalog
        .glossary(&term.glossary)
        .map_or(term.glossary.as_str(), |g| g.display_name.as_str());
    let _ = write!(
        body,
        r##"<article><p class="crumb"><a href="/#{anchor}">{glossary}</a></p><h1>{title}</h1><p class="name"><code>{fqn}</code> <a class="on-stars" href="/stars#{fqn}">{on_stars}</a> <a class="on-map" href="/map#{fqn}">{on_map}</a> <a class="on-flow" href="/flow#{fqn}">{on_flow}</a></p><dl class="facts"><dt>{l_status}</dt><dd>{status}</dd><dt>{l_version}</dt><dd>{version}</dd><dt>{l_updated}</dt><dd><time datetime="{updated}">{updated}</time></dd>"##,
        anchor = escape(&term.glossary),
        glossary = escape(glossary_name),
        title = escape(&term.display_name),
        fqn = escape(&term.fqn),
        on_stars = words.on_stars,
        on_map = words.on_map,
        on_flow = words.on_flow,
        l_status = words.status,
        status = escape(&term.status),
        l_version = words.version,
        version = escape(&term.version),
        l_updated = words.updated,
        updated = instant(term.updated_at),
    );
    if !term.synonyms.is_empty() {
        let synonyms: Vec<String> = term.synonyms.iter().map(|s| escape(s)).collect();
        let _ = write!(
            body,
            "<dt>{}</dt><dd>{}</dd>",
            words.synonyms,
            synonyms.join("・")
        );
    }
    let _ = write!(
        body,
        r#"</dl><div class="prose">{}</div>"#,
        markdown::render(&term.description)
    );
    related(
        &mut body,
        words.links_out,
        &catalog.linked_from(&fqn),
        words,
    );
    related(&mut body, words.links_in, &catalog.linking_to(&fqn), words);
    body.push_str("</article>");
    page(StatusCode::OK, lang, &term.display_name, None, &body)
}

/// 無い道の頁（404）。
pub(crate) async fn not_found(headers: HeaderMap) -> Response {
    let lang = lang_of(&headers);
    missing(lang, "", lang.words().no_page)
}

fn lang_of(headers: &HeaderMap) -> Lang {
    Lang::from_header(
        headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok()),
    )
}

/// 一覧（用語集ごと）。
fn list(out: &mut String, catalog: &Catalog, words: &Words) {
    let _ = write!(out, "<h1>{}</h1>", words.glossaries);
    if catalog.glossaries().is_empty() {
        let _ = write!(out, r#"<p class="mute">{}</p>"#, words.no_glossaries);
        return;
    }
    if catalog.glossaries().len() > 1 {
        out.push_str(r#"<nav class="jump"><ul>"#);
        for glossary in catalog.glossaries() {
            let _ = write!(
                out,
                r##"<li><a href="#{}">{}</a></li>"##,
                escape(&glossary.name),
                escape(&glossary.display_name)
            );
        }
        out.push_str("</ul></nav>");
    }
    for glossary in catalog.glossaries() {
        section(out, catalog, glossary, words);
    }
}

fn section(out: &mut String, catalog: &Catalog, glossary: &Glossary, words: &Words) {
    let terms: Vec<&Term> = catalog.terms_of(&glossary.name).collect();
    let _ = write!(
        out,
        r#"<section id="{name}"><h2>{title} <span class="count">{count}</span></h2><p class="name"><code>{name}</code></p><div class="prose">{description}</div>"#,
        name = escape(&glossary.name),
        title = escape(&glossary.display_name),
        count = words.term_count.replace("{n}", &terms.len().to_string()),
        description = markdown::render(&glossary.description),
    );
    if terms.is_empty() {
        let _ = write!(out, r#"<p class="mute">{}</p>"#, words.no_terms);
    } else {
        rows(out, &terms);
    }
    out.push_str("</section>");
}

/// 探した結果。
fn results(out: &mut String, catalog: &Catalog, q: &str, words: &Words) {
    let found = catalog.search(q);
    let _ = write!(
        out,
        r#"<h1>{} <span class="count">{}</span></h1>"#,
        words.results_for.replace("{q}", &escape(q)),
        words.term_count.replace("{n}", &found.len().to_string()),
    );
    if found.is_empty() {
        let _ = write!(out, r#"<p class="mute">{}</p>"#, words.no_results);
    } else {
        rows(out, &found);
    }
    let _ = write!(out, r#"<p><a href="/">{}</a></p>"#, words.back_to_list);
}

/// 用語の行の並び（表示名・名・説明の初めの字）。
fn rows(out: &mut String, terms: &[&Term]) {
    out.push_str(r#"<ul class="terms">"#);
    for term in terms {
        let _ = write!(
            out,
            r#"<li><a href="/glossary/{fqn}">{title}</a> <code>{fqn}</code><p>{excerpt}</p></li>"#,
            fqn = escape(&term.fqn),
            title = escape(&term.display_name),
            excerpt = escape(&markdown::excerpt(&term.description, EXCERPT)),
        );
    }
    out.push_str("</ul>");
}

/// 結んだ用語の並び（用語の頁の下）。
fn related(out: &mut String, title: &str, terms: &[&Term], words: &Words) {
    let _ = write!(out, r#"<section class="related"><h2>{title}</h2>"#);
    if terms.is_empty() {
        let _ = write!(out, r#"<p class="mute">{}</p>"#, words.none);
    } else {
        out.push_str("<ul>");
        for term in terms {
            let _ = write!(
                out,
                r#"<li><a href="/glossary/{fqn}">{title}</a> <code>{fqn}</code></li>"#,
                fqn = escape(&term.fqn),
                title = escape(&term.display_name),
            );
        }
        out.push_str("</ul>");
    }
    out.push_str("</section>");
}

/// 前の控えを出している時の、頁の頭の知らせ。
fn stale(out: &mut String, reading: &Reading, words: &Words) {
    if let Some(trouble) = reading.stale {
        let _ = write!(
            out,
            r#"<p class="notice" role="status">{} {}</p>"#,
            words.stale,
            reason(trouble, words)
        );
    }
}

/// 読めなかった訳の字。
fn reason(trouble: Trouble, words: &Words) -> String {
    match trouble {
        Trouble::Unreachable => words.unreachable.to_owned(),
        Trouble::Slow => words.slow.to_owned(),
        Trouble::Returned(status) => words.returned.replace("{status}", &status.to_string()),
        Trouble::Unreadable => words.unreadable.to_owned(),
    }
}

/// 控えを読めない時の頁（503）。
fn troubled(lang: Lang, trouble: Trouble) -> Response {
    let words = lang.words();
    let body = format!(
        r#"<h1>{}</h1><p class="notice" role="alert">{}</p><p class="mute">{}</p>"#,
        words.trouble_title,
        reason(trouble, words),
        words.try_later
    );
    page(
        StatusCode::SERVICE_UNAVAILABLE,
        lang,
        words.trouble_title,
        None,
        &body,
    )
}

/// 無い頁（404）。`notice` は頁の頭に出す HTML（無ければ空）、`message` は escape 済みの字。
fn missing(lang: Lang, notice: &str, message: &str) -> Response {
    let words = lang.words();
    let body = format!(
        r#"{notice}<h1>{}</h1><p>{message}</p><p><a href="/">{}</a></p>"#,
        words.not_found_title, words.back_to_list
    );
    page(
        StatusCode::NOT_FOUND,
        lang,
        words.not_found_title,
        None,
        &body,
    )
}

/// 頁の殻（頭・探す欄・本体）に入れて返す。`title` は escape 前の字、`body` は組んだ HTML。
fn page(status: StatusCode, lang: Lang, title: &str, q: Option<&str>, body: &str) -> Response {
    let words = lang.words();
    let html = format!(
        r#"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} - {NAME}</title>
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="stylesheet" href="/app.css">
</head>
<body>
<header><a class="brand" href="/">{NAME}</a><nav class="views" aria-label="{views}"><a href="/stars">{stars}</a><a href="/map">{map}</a><a href="/flow">{flow}</a></nav><form action="/" method="get" role="search"><input type="search" name="q" value="{q}" maxlength="{QUERY_LIMIT}" placeholder="{hint}" aria-label="{hint}"><button type="submit">{search}</button></form></header>
<main>{body}</main>
</body>
</html>
"#,
        lang = lang.id(),
        title = escape(title),
        q = escape(q.unwrap_or("")),
        hint = words.search_hint,
        views = words.views,
        stars = words.view_stars,
        map = words.view_map,
        flow = words.view_flow,
        search = words.search,
    );
    (
        status,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
            (header::VARY, HeaderValue::from_static("Accept-Language")),
            (
                header::CONTENT_LANGUAGE,
                HeaderValue::from_static(lang.id()),
            ),
        ],
        html,
    )
        .into_response()
}

/// HTML の字と属性の値に入れる字にする。
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// 時刻（UNIX のミリ秒）を、UTC の `2026-12-26T00:00:00Z` の形にする。
fn instant(millis: i64) -> String {
    let Ok(at) = time::OffsetDateTime::from_unix_timestamp(millis.div_euclid(1000)) else {
        return String::new();
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

/// query（`a=1&b=2`）から、名 `name` の初めの値を取り出す（`+` は空白、`%XX` は byte に戻す。UTF-8 でなければ `None`）。
fn param(query: &str, name: &str) -> Option<String> {
    query
        .split('&')
        .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
        .find(|(key, _)| *key == name)
        .and_then(|(_, value)| decode(value))
}

fn decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = value.get(at + 1..at + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                at += 2;
            }
            b => out.push(b),
        }
        at += 1;
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_は_html_の_5_つの字を替える() {
        assert_eq!(
            escape(r#"<a href="x">&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;"
        );
        assert_eq!(escape("見本 sample-term"), "見本 sample-term");
    }

    #[test]
    fn 時刻は_utc_の字() {
        assert_eq!(instant(1_798_243_200_000), "2026-12-26T00:00:00Z");
        assert_eq!(instant(1_798_243_200_999), "2026-12-26T00:00:00Z");
    }

    #[test]
    fn query_から値を取り出す() {
        assert_eq!(param("q=sample+term", "q").as_deref(), Some("sample term"));
        assert_eq!(
            param("x=1&q=%E8%A6%8B%E6%9C%AC&q=2", "q").as_deref(),
            Some("見本")
        );
        assert_eq!(param("q", "q").as_deref(), Some(""));
        assert_eq!(param("qq=1", "q"), None);
        assert_eq!(param("q=%ZZ", "q"), None);
        assert_eq!(param("q=%ZZ&q=2", "q"), None);
        assert_eq!(param("q=%E8", "q"), None);
        assert_eq!(param("q=%", "q"), None);
    }
}
