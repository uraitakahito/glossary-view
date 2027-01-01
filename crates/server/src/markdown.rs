//! 用語と用語集の説明（Markdown）を、頁に出す HTML にする。
//!
//! 説明は呼ぶ先から読んだ字で、人が書く。頁に script を入れさせないために、次のとおりにする（CSP も script を許さない）。
//!
//! - 生の HTML（`<b>`・`<script>` など）は、HTML として出さず、字のまま出す。
//! - link の行き先は、`http://`・`https://` で始まる物と、この画面の中の道（`/` で始まる。`//` は除く）・頁の中の所（`#`）だけ。
//!   ほかの行き先（`javascript:`・`data:` など）の link は、link にせず、字だけを出す。
//! - 画像は出さない（代わりの字だけを出す。CSP が、ほかの源の画像を止める）。
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};

/// 説明を HTML にする。
pub fn render(source: &str) -> String {
    let mut out = String::with_capacity(source.len() * 2);
    html::push_html(&mut out, safe(source));
    out
}

/// 説明の初めの段落の字（飾りと link を外した字）。`limit` 字を越えたら、切って `…` を付ける。
pub fn excerpt(source: &str, limit: usize) -> String {
    let mut text = String::new();
    let mut started = false;
    for event in Parser::new_ext(source, options()) {
        match event {
            Event::Text(t) | Event::Code(t) | Event::Html(t) | Event::InlineHtml(t) => {
                started = true;
                text.push_str(&t);
            }
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item) if started => break,
            _ => {}
        }
    }
    let text = text.trim();
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(limit).collect();
    cut.push('…');
    cut
}

fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH
}

/// 上の決まりを当てた出来事の列。
fn safe(source: &str) -> impl Iterator<Item = Event<'_>> {
    // 開いている link・画像ごとに、開く tag を出したか。
    let mut kept: Vec<bool> = Vec::new();
    Parser::new_ext(source, options()).filter_map(move |event| match event {
        Event::Html(text) | Event::InlineHtml(text) => Some(Event::Text(text)),
        Event::Start(Tag::Link { ref dest_url, .. }) => {
            let keep = allowed(dest_url);
            kept.push(keep);
            keep.then_some(event)
        }
        Event::Start(Tag::Image { .. }) => {
            kept.push(false);
            None
        }
        Event::End(TagEnd::Link | TagEnd::Image) => kept.pop().unwrap_or(false).then_some(event),
        event => Some(event),
    })
}

/// link にしてよい行き先か。
fn allowed(destination: &str) -> bool {
    destination.starts_with("https://")
        || destination.starts_with("http://")
        || destination.starts_with('#')
        || (destination.starts_with('/') && !destination.starts_with("//"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 段落_強調_一覧_表_code_を出す() {
        let html = render(
            "見本の **強い** 字と `code`。\n\n- 甲\n- 乙\n\n| 名 | 値 |\n|---|---|\n| a | 1 |\n",
        );
        assert!(
            html.contains("<p>見本の <strong>強い</strong> 字と <code>code</code>。</p>"),
            "{html}"
        );
        assert!(html.contains("<li>甲</li>"), "{html}");
        assert!(
            html.contains("<table>") && html.contains("<td>1</td>"),
            "{html}"
        );
    }

    #[test]
    fn 生の_html_は_字のまま出す() {
        let html = render("前 <script>alert(1)</script> 後\n\n<div onclick=\"x()\">塊</div>\n");
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("<div"), "{html}");
        assert!(
            html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"),
            "{html}"
        );
        assert!(html.contains("&lt;div onclick="), "{html}");
    }

    #[test]
    fn link_は_決まった行き先だけ() {
        let html = render(
            "[外](https://docs.example/a) [中](/glossary/example.sample-term) [所](#top) \
             [悪](javascript:alert(1)) [悪](data:text/html,x) [悪](//evil.example/x) [隣](other.html)",
        );
        assert!(
            html.contains("<a href=\"https://docs.example/a\">外</a>"),
            "{html}"
        );
        assert!(
            html.contains("<a href=\"/glossary/example.sample-term\">中</a>"),
            "{html}"
        );
        assert!(html.contains("<a href=\"#top\">所</a>"), "{html}");
        assert_eq!(html.matches("<a ").count(), 3, "{html}");
        assert!(!html.contains("javascript:"), "{html}");
        assert!(!html.contains("evil.example"), "{html}");
        assert!(html.contains("隣"), "{html}");
    }

    #[test]
    fn link_の字と行き先の中の字は_escape_する() {
        let html = render("[a<c>b](https://docs.example/?y=1&z=2) と a < b & c");
        assert!(!html.contains("<c>"), "{html}");
        assert!(html.contains("a &lt; b &amp; c"), "{html}");
        assert!(html.contains("y=1&amp;z=2"), "{html}");
    }

    #[test]
    fn 画像は_代わりの字だけを出す() {
        let html = render(
            "![見本の絵](https://docs.example/a.png) と [![中の絵](/a.png)](/glossary/example.a)",
        );
        assert!(!html.contains("<img"), "{html}");
        assert!(html.contains("見本の絵"), "{html}");
        assert!(
            html.contains("<a href=\"/glossary/example.a\">中の絵</a>"),
            "{html}"
        );
    }

    #[test]
    fn 初めの段落の字() {
        assert_eq!(
            excerpt(
                "初めの **段落** と [link](/glossary/example.a)。\n続きの行。\n\n次の段落。",
                100
            ),
            "初めの 段落 と link。 続きの行。"
        );
        assert_eq!(excerpt("# 見出し\n\n本文。", 100), "見出し");
        assert_eq!(excerpt("あいうえお", 3), "あいう…");
        assert_eq!(excerpt("", 10), "");
        assert_eq!(excerpt("<b>生</b>", 10), "<b>生</b>");
    }
}
