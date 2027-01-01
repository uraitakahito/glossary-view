//! 画面の字（日本語と英語）。小さな表（[`WORDS`]）を鍵で引く。
//!
//! - 言語は、ブラウザの言葉で決める（[`Lang::from_browser`]。`ja` で始まれば日本語、ほかは英語）。
//! - 差し込みは `{ $名 }` と書く（[`t_with`]）。
//! - 引けない鍵は作りの誤り（試験と手元の debug の build で panic。release では鍵をそのまま出す）。

/// 画面の言語。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Ja,
    En,
}

impl Lang {
    /// id（`ja`・`en`。`data-lang` と、HTML の `lang` に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
        }
    }

    /// ブラウザの言葉（`navigator.language`）: `ja` で始まれば日本語、ほかは英語。
    pub fn from_browser(tag: &str) -> Self {
        if tag.to_ascii_lowercase().starts_with("ja") {
            Self::Ja
        } else {
            Self::En
        }
    }
}

/// 鍵・日本語・英語。
pub const WORDS: &[(&str, &str, &str)] = &[
    // 上の帯
    ("version", "バージョン { $version }", "Version { $version }"),
    ("views", "見方", "Views"),
    ("view-list", "一覧", "List"),
    ("view-stars", "星図", "Star map"),
    ("view-map", "地図", "Map"),
    ("view-flow", "流れ", "Timeline"),
    // 読み
    ("sheet-loading", "用語集を読んでいます…", "Loading…"),
    (
        "sheet-failed",
        "用語集を読めません（{ $why }）",
        "Cannot read the glossaries ({ $why })",
    ),
    (
        "sheet-stale",
        "読み直せません（{ $why }）。前に読めた物を出しています",
        "Cannot reload ({ $why }). Showing what was read before",
    ),
    (
        "failure-unreachable",
        "画面のサーバーが答えない",
        "the screen's server does not answer",
    ),
    (
        "failure-answered",
        "画面のサーバーが { $status } を返した",
        "the screen's server returned { $status }",
    ),
    (
        "failure-unreadable",
        "答えを読めない",
        "the answer is unreadable",
    ),
    // server が答えに書く訳（用語集の正本を読めなかった訳）
    (
        "upstream-unreachable",
        "用語集の正本につながらない",
        "the glossary source is unreachable",
    ),
    (
        "upstream-slow",
        "用語集の正本の答えが遅い",
        "the glossary source is slow to answer",
    ),
    (
        "upstream-returned",
        "用語集の正本が { $status } を返した",
        "the glossary source returned { $status }",
    ),
    (
        "upstream-unreadable",
        "用語集の正本の答えを読めない",
        "the answer from the glossary source is unreadable",
    ),
    // 絵
    (
        "canvas-label-stars",
        "星図。用語 1 つが星 1 つ、用語どうしの結びが線。同じ中身を、横の一覧で字で読める",
        "A star map: one star per term, one line per link between terms. The list beside it has the same content as text",
    ),
    (
        "canvas-label-map",
        "地図。用語集 1 つが島 1 つ、用語 1 つが区画 1 つ。区画の広さは説明の長さ、色は新しさ。同じ中身を、横の一覧で字で読める",
        "A map: one island per glossary, one plot per term. Plot size follows the length of the description, colour its freshness. The list beside it has the same content as text",
    ),
    (
        "canvas-label-flow",
        "流れ。横は時間。用語集 1 つが帯 1 本、用語 1 つが行 1 本。小さい光はバージョン、大きい光は承認待ちの提案。同じ中身を、横の一覧で字で読める",
        "A timeline: time runs left to right, one band per glossary, one row per term. A small light is a version, a large light is a pending proposal. The list beside it has the same content as text",
    ),
    (
        "canvas-off",
        "絵を描けません（このブラウザは WebGL2 を使えない）。用語は、横の一覧と、",
        "Cannot draw the picture (this browser cannot use WebGL2). Read the terms in the list beside, or in ",
    ),
    ("canvas-off-link", "一覧の頁", "the list page"),
    ("canvas-off-tail", "で読めます。", "."),
    (
        "canvas-lost",
        "絵を描く所（GPU）が止まりました。戻ったら描き直します。",
        "The GPU context was lost. The picture is redrawn when it comes back.",
    ),
    // 選んだ用語
    (
        "hint-stars",
        "星か、一覧の ◎ を押すと、その用語と結ばれた用語が光ります。",
        "Click a star, or ◎ in the list, to light up the terms linked to it.",
    ),
    (
        "pick",
        "星図で選ぶ: { $name }",
        "Select on the star map: { $name }",
    ),
    ("detail-open", "用語の頁を開く", "Open the term page"),
    ("detail-clear", "選ぶのをやめる", "Clear the selection"),
    ("detail-points-to", "この用語が指す用語", "Points to"),
    ("detail-pointed-by", "この用語を指す用語", "Pointed to by"),
    (
        "detail-none",
        "結ばれた用語はありません。",
        "No linked terms.",
    ),
    (
        "hint-map",
        "区画か、一覧の ◎ を押すと、その用語と結ばれた用語の区画が明るくなります。",
        "Click a plot, or ◎ in the list, to light up the plots of the terms linked to it.",
    ),
    (
        "legend",
        "区画の色: 今のバージョンになった時刻が古いほど青、新しいほど橙",
        "Plot colour: blue for older versions, orange for newer",
    ),
    ("legend-old", "古い", "Older"),
    ("legend-new", "新しい", "Newer"),
    (
        "hint-flow",
        "点か、一覧の ◎ を押すと、その用語のバージョンの上がりが明るくなります。横は時間（UTC）の順で、同じ時刻の点は右へずらして並べ、下に線を引いてあります。",
        "Click a dot, or ◎ in the list, to light up the versions of that term. Time (UTC) runs left to right; dots at the same time are fanned out to the right, with a line under them.",
    ),
    (
        "legend-flow",
        "点の見方: 小さい光はバージョン、大きい光は承認待ちの提案",
        "Dots: a small light is a version, a large light is a pending proposal",
    ),
    (
        "legend-step",
        "バージョン { $count }",
        "Versions { $count }",
    ),
    (
        "legend-wait",
        "承認待ちの提案 { $count }",
        "Pending proposals { $count }",
    ),
    ("waiting", "承認待ち", "Pending"),
    ("waits", "承認待ちの提案", "Pending proposals"),
    ("wait-new", "（今の用語に無い）", "(not a current term)"),
    ("detail-versions", "バージョンの履歴", "Versions"),
    ("detail-waiting", "承認待ちの提案", "Pending proposals"),
    ("step-deleted", "消した", "deleted"),
    ("source-import", "取り込み", "import"),
    ("source-proposal", "提案", "proposal"),
    ("kind-term_create", "新しい用語", "New term"),
    ("kind-term_update", "直し", "Edit"),
    ("kind-term_delete", "消す", "Delete"),
    ("kind-term_restore", "戻す", "Restore"),
    ("kind-glossary_update", "用語集の直し", "Glossary edit"),
    // 一覧
    (
        "no-glossaries",
        "用語集は、まだありません。",
        "There are no glossaries yet.",
    ),
    (
        "no-terms",
        "この用語集に、用語はまだありません。",
        "This glossary has no terms yet.",
    ),
    // 下の帯
    ("licenses", "第三者の許しの文", "Third-party licenses"),
];

/// 鍵の字。無ければ `None`。
pub fn find(lang: Lang, key: &str) -> Option<&'static str> {
    WORDS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, ja, en)| match lang {
            Lang::Ja => *ja,
            Lang::En => *en,
        })
}

/// 鍵の字。
pub fn t(lang: Lang, key: &'static str) -> &'static str {
    let found = find(lang, key);
    debug_assert!(found.is_some(), "字の表に無い鍵: {key}");
    found.unwrap_or(key)
}

/// 鍵の字に、値を差し込む（`{ $名 }`）。
pub fn t_with(lang: Lang, key: &'static str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(t(lang, key).to_owned(), |text, (name, value)| {
            text.replace(&format!("{{ ${name} }}"), value)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 言語は_ブラウザの言葉で決める() {
        for tag in ["ja", "ja-JP", "JA-jp"] {
            assert_eq!(Lang::from_browser(tag), Lang::Ja, "{tag}");
        }
        for tag in ["en-US", "fr", "", "xja"] {
            assert_eq!(Lang::from_browser(tag), Lang::En, "{tag}");
        }
        assert_eq!((Lang::Ja.id(), Lang::En.id()), ("ja", "en"));
    }

    #[test]
    fn 表の鍵は重ならず_どの字も空でなく_差し込む名は日本語と英語で同じ() {
        let names = |s: &str| {
            let mut found: Vec<String> = s
                .split("{ $")
                .skip(1)
                .filter_map(|rest| rest.split_once(" }").map(|(name, _)| name.to_owned()))
                .collect();
            found.sort();
            found.dedup();
            found
        };
        for (n, (key, ja, en)) in WORDS.iter().enumerate() {
            assert!(!ja.is_empty() && !en.is_empty(), "{key}");
            assert!(WORDS[..n].iter().all(|(k, _, _)| k != key), "{key} が 2 度");
            assert_eq!(names(ja), names(en), "{key}");
            // 差し込みの書き方の崩れ（`{$名}` など）が無い。
            assert_eq!(ja.matches('{').count(), ja.matches("{ $").count(), "{key}");
            assert_eq!(en.matches('{').count(), en.matches("{ $").count(), "{key}");
        }
    }

    #[test]
    fn 値を差し込む() {
        assert_eq!(
            t_with(Lang::Ja, "version", &[("version", "0.1.0")]),
            "バージョン 0.1.0"
        );
        assert_eq!(
            t_with(Lang::En, "upstream-returned", &[("status", "503")]),
            "the glossary source returned 503"
        );
        assert_eq!(find(Lang::Ja, "no-such-key"), None);
    }
}
