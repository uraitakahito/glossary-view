//! 用語の説明（Markdown）の中の link から、ほかの用語への結びを拾う。
//!
//! 拾うのは inline の link（`[字](行き先)`）の行き先だけ。行き先が次の 3 つの形のどれかなら、用語の名
//! （`<用語集の名>.<用語の名>`）として読む。origin（`http://…`・`https://…`）は、在っても無くてもよい。
//!
//! | 形 | 例 | 読む名 |
//! |---|---|---|
//! | 用語の頁 | `/glossary/example.sample-term` | `example.sample-term` |
//! | 本の用語集の頁（file） | `https://docs.example/example/glossary.html#sample-term` | `example.sample-term` |
//! | 本の用語集の頁（folder） | `https://docs.example/example/glossary/#sample-term` | `example.sample-term` |
//!
//! 読んだ名の用語が在るかは、ここでは見ない（見るのは [`crate::catalog::Catalog`]。無い用語への link は結ばない）。

/// 説明の中の link が指す用語の名。出た順で、同じ名は 1 度だけ。
pub fn targets(description: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = description;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        let end = rest
            .find(|c: char| c == ')' || c.is_whitespace())
            .unwrap_or(rest.len());
        if let Some(fqn) = term_of(&rest[..end])
            && !out.contains(&fqn)
        {
            out.push(fqn);
        }
        rest = &rest[end..];
    }
    out
}

/// link の行き先 1 つを、用語の名として読む（上の 3 つの形でなければ `None`）。
pub fn term_of(destination: &str) -> Option<String> {
    let destination = destination
        .strip_prefix('<')
        .and_then(|d| d.strip_suffix('>'))
        .unwrap_or(destination);
    let local = local_part(destination)?;
    let (before, fragment) = match local.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (local, None),
    };
    let path = before.split_once('?').map_or(before, |(path, _)| path);
    if let Some(fqn) = path.strip_prefix("/glossary/") {
        let (glossary, term) = fqn.split_once('.')?;
        return (is_name(glossary) && is_name(term)).then(|| fqn.to_owned());
    }
    let folder = path
        .strip_suffix("/glossary.html")
        .or_else(|| path.strip_suffix("/glossary/"))?;
    let glossary = folder.rsplit('/').next()?;
    let term = fragment?;
    (is_name(glossary) && is_name(term)).then(|| format!("{glossary}.{term}"))
}

/// 行き先から origin を除いた残り（`/` で始まる path と、その後ろ）。`http://`・`https://` のほかの scheme と、
/// `/` で始まらない行き先（隣の頁への相対の link など）は読まない。
fn local_part(destination: &str) -> Option<&str> {
    let rest = destination
        .strip_prefix("https://")
        .or_else(|| destination.strip_prefix("http://"));
    match rest {
        Some(rest) => rest.find('/').map(|at| &rest[at..]),
        None => destination.starts_with('/').then_some(destination),
    }
}

/// 用語集の名・用語の名の形（英小文字・数字で始まり、英小文字・数字・`-` が続く。63 字まで）。
pub fn is_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    let head = bytes
        .first()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    head && bytes.len() <= 63
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// 用語の名（`<用語集の名>.<用語の名>`）を、2 つの名に分ける。形が違えば `None`。
pub fn split_fqn(fqn: &str) -> Option<(&str, &str)> {
    let (glossary, term) = fqn.split_once('.')?;
    (is_name(glossary) && is_name(term)).then_some((glossary, term))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 形_3_つを読む() {
        for (destination, want) in [
            ("/glossary/example.sample-term", "example.sample-term"),
            (
                "http://127.0.0.1:8826/glossary/example.sample-term",
                "example.sample-term",
            ),
            (
                "/glossary/example.sample-term?x=1#top",
                "example.sample-term",
            ),
            (
                "https://docs.example/example/glossary.html#sample-term",
                "example.sample-term",
            ),
            (
                "https://docs.example/books/example/glossary/#sample-term",
                "example.sample-term",
            ),
            ("</glossary/example.sample-term>", "example.sample-term"),
        ] {
            assert_eq!(term_of(destination).as_deref(), Some(want), "{destination}");
        }
    }

    #[test]
    fn ほかの行き先は読まない() {
        for destination in [
            "",
            "glossary/example.sample-term",
            "/glossary/example",
            "/glossary/Example.sample-term",
            "/glossary/example.sample-term/more",
            "/glossary/example.a.b",
            "/terms/example.sample-term",
            "https://docs.example/example/glossary.html",
            "https://docs.example/example/glossary.html#Sample",
            "https://docs.example/example/api.html#sample-term",
            "https://docs.example/glossary.html#sample-term",
            "https://docs.example",
            "mailto:someone@example.com",
            "ftp://docs.example/glossary/example.sample-term",
            "#sample-term",
        ] {
            assert_eq!(term_of(destination), None, "{destination}");
        }
    }

    #[test]
    fn 説明から出た順に拾い_同じ名は_1_度だけ() {
        let description = "[甲](/glossary/example.first) と [乙](https://docs.example/example/glossary.html#second \"題\") と\n\
            [外](https://other.example/page) と [甲](/glossary/example.first)、閉じない [丙](/glossary/example.third";
        assert_eq!(
            targets(description),
            ["example.first", "example.second", "example.third"]
        );
        assert!(targets("link の無い説明。").is_empty());
    }

    #[test]
    fn 名の形() {
        assert!(is_name("a"));
        assert!(is_name("0-a"));
        assert!(is_name(&"a".repeat(63)));
        assert!(!is_name(""));
        assert!(!is_name("-a"));
        assert!(!is_name("A"));
        assert!(!is_name("a_b"));
        assert!(!is_name(&"a".repeat(64)));
        assert_eq!(
            split_fqn("example.sample-term"),
            Some(("example", "sample-term"))
        );
        assert_eq!(split_fqn("example"), None);
        assert_eq!(split_fqn("example.a.b"), None);
    }
}
