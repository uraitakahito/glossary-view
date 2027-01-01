//! 頁に出す字（日本語と英語）。
//!
//! 言語は、要求の `Accept-Language` に並んだ言語のうち、初めに出る日本語か英語（重みの `q` は読まない）。
//! どちらも無ければ日本語。

/// 言語。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ja,
    En,
}

impl Lang {
    /// `Accept-Language` の値から選ぶ。
    pub fn from_header(value: Option<&str>) -> Self {
        for range in value.unwrap_or("").split(',') {
            let tag = range
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let primary = tag.split('-').next().unwrap_or("");
            match primary {
                "ja" => return Self::Ja,
                "en" => return Self::En,
                _ => {}
            }
        }
        Self::Ja
    }

    /// 言語の印（HTML の `lang`・`Content-Language`）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
        }
    }

    pub fn words(self) -> &'static Words {
        match self {
            Self::Ja => &JA,
            Self::En => &EN,
        }
    }
}

/// 頁の字。
#[derive(Debug)]
pub struct Words {
    /// 一覧の題。
    pub glossaries: &'static str,
    pub search: &'static str,
    /// 上の帯の、絵の見方への link の並びの名と、星図の名。
    pub views: &'static str,
    pub view_stars: &'static str,
    pub view_map: &'static str,
    pub view_flow: &'static str,
    pub search_hint: &'static str,
    /// 検索の結果の題（`{q}` に探した字）。
    pub results_for: &'static str,
    pub no_results: &'static str,
    pub back_to_list: &'static str,
    /// 用語の数（`{n}` に数）。
    pub term_count: &'static str,
    pub no_glossaries: &'static str,
    pub no_terms: &'static str,
    pub status: &'static str,
    pub version: &'static str,
    pub updated: &'static str,
    pub synonyms: &'static str,
    pub glossary: &'static str,
    pub links_out: &'static str,
    pub links_in: &'static str,
    /// 用語の頁から、星図でその用語を選んで開く link の字。
    pub on_stars: &'static str,
    /// 用語の頁から、地図でその用語を選んで開く link の字。
    pub on_map: &'static str,
    /// 用語の頁から、流れでその用語を選んで開く link の字。
    pub on_flow: &'static str,
    pub none: &'static str,
    pub not_found_title: &'static str,
    /// 用語が無い（`{name}` に用語の名）。
    pub not_imported: &'static str,
    pub bad_name: &'static str,
    pub no_page: &'static str,
    pub trouble_title: &'static str,
    pub stale: &'static str,
    pub unreachable: &'static str,
    pub slow: &'static str,
    /// 誤りの答え（`{status}` に HTTP の状態）。
    pub returned: &'static str,
    pub unreadable: &'static str,
    pub try_later: &'static str,
}

const JA: Words = Words {
    glossaries: "用語集",
    search: "探す",
    views: "見方",
    view_stars: "星図",
    view_map: "地図",
    view_flow: "流れ",
    search_hint: "用語を探す",
    results_for: "「{q}」を含む用語",
    no_results: "当たる用語はありません。",
    back_to_list: "一覧へ戻る",
    term_count: "{n} 語",
    no_glossaries: "用語集は、まだありません。",
    no_terms: "この用語集に、用語はまだありません。",
    status: "状態",
    version: "バージョン",
    updated: "更新",
    synonyms: "同義語",
    glossary: "用語集",
    links_out: "この用語が指す用語",
    links_in: "この用語を指す用語",
    on_stars: "星図で見る",
    on_map: "地図で見る",
    on_flow: "流れで見る",
    none: "ありません。",
    not_found_title: "頁がありません",
    not_imported: "用語「{name}」は、まだ取り込まれていません。",
    bad_name: "用語の名は「<用語集の名>.<用語の名>」の形です。",
    no_page: "この道に、頁はありません。",
    trouble_title: "用語集を読めません",
    stale: "今は用語集を読み直せないので、前に読んだ中身を出しています。",
    unreachable: "用語集のサーバーにつながりません。",
    slow: "用語集のサーバーが、時間の内に答えません。",
    returned: "用語集のサーバーが、誤りを返しました（{status}）。",
    unreadable: "用語集のサーバーの答えを読めません。",
    try_later: "少し待ってから、読み込み直してください。",
};

const EN: Words = Words {
    glossaries: "Glossaries",
    search: "Search",
    views: "Views",
    view_stars: "Star map",
    view_map: "Map",
    view_flow: "Timeline",
    search_hint: "Search terms",
    results_for: "Terms containing “{q}”",
    no_results: "No terms match.",
    back_to_list: "Back to the list",
    term_count: "{n} terms",
    no_glossaries: "There are no glossaries yet.",
    no_terms: "This glossary has no terms yet.",
    status: "Status",
    version: "Version",
    updated: "Updated",
    synonyms: "Synonyms",
    glossary: "Glossary",
    links_out: "Terms this term refers to",
    links_in: "Terms that refer to this term",
    on_stars: "Show on the star map",
    on_map: "Show on the map",
    on_flow: "Show on the timeline",
    none: "None.",
    not_found_title: "Page not found",
    not_imported: "The term “{name}” has not been imported yet.",
    bad_name: "A term name has the form “<glossary name>.<term name>”.",
    no_page: "There is no page at this path.",
    trouble_title: "Cannot read the glossaries",
    stale: "The glossaries cannot be refreshed right now, so this page shows what was read earlier.",
    unreachable: "Cannot connect to the glossary server.",
    slow: "The glossary server did not answer in time.",
    returned: "The glossary server returned an error ({status}).",
    unreadable: "Cannot read the answer from the glossary server.",
    try_later: "Wait a moment and reload.",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 初めに出る日本語か英語を選び_無ければ日本語() {
        for (value, want) in [
            (None, Lang::Ja),
            (Some(""), Lang::Ja),
            (Some("ja"), Lang::Ja),
            (Some("en-US,en;q=0.9,ja;q=0.8"), Lang::En),
            (Some("fr, EN-gb;q=0.8, ja"), Lang::En),
            (Some("fr,de"), Lang::Ja),
            (Some("ja-JP,en"), Lang::Ja),
            (Some("*"), Lang::Ja),
        ] {
            assert_eq!(Lang::from_header(value), want, "{value:?}");
        }
        assert_eq!(Lang::Ja.id(), "ja");
        assert_eq!(Lang::En.words().search, "Search");
    }
}
