//! 横の一覧の中身: `/api/catalog` の答えから、用語集ごとの節と、用語の行を組む。ブラウザには触れない（native で試験する）。
use glossary_view_core::sheet::Sheet;

use crate::words::{Lang, t};

/// 用語集 1 つの節。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// 用語集の名（`data-group` に書く）。
    pub id: String,
    pub title: String,
    /// 用語の数。
    pub count: usize,
    /// 行が無い時の字。
    pub note: Option<String>,
    pub rows: Vec<Row>,
}

/// 用語 1 つの行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// 用語の頁の path（`/glossary/<用語集の名>.<用語の名>`）。
    pub href: String,
    pub name: String,
    /// 説明の初めの字。
    pub sub: String,
}

/// 一覧の節（用語集の並びの順）。用語集が 1 つも無ければ、空。
pub fn groups(sheet: &Sheet, lang: Lang) -> Vec<Group> {
    sheet
        .glossaries
        .iter()
        .enumerate()
        .map(|(n, glossary)| {
            let rows: Vec<Row> = sheet
                .terms
                .iter()
                .filter(|term| usize::try_from(term.glossary) == Ok(n))
                .map(|term| Row {
                    href: format!("/glossary/{}", term.fqn),
                    name: term.display_name.clone(),
                    sub: term.excerpt.clone(),
                })
                .collect();
            Group {
                id: glossary.name.clone(),
                title: glossary.display_name.clone(),
                count: rows.len(),
                note: rows.is_empty().then(|| t(lang, "no-terms").to_owned()),
                rows,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sheet;

    #[test]
    fn 用語集ごとに節を作り_用語の行は頁への_path_を持つ() {
        let groups = groups(&sheet(), Lang::Ja);
        assert_eq!(groups.len(), 2);
        assert_eq!(
            (
                groups[0].id.as_str(),
                groups[0].title.as_str(),
                groups[0].count
            ),
            ("empty", "空の見本", 0)
        );
        assert_eq!(
            groups[0].note.as_deref(),
            Some("この用語集に、用語はまだありません。")
        );
        assert_eq!((groups[1].count, groups[1].note.as_deref()), (3, None));
        assert_eq!(
            groups[1].rows[0],
            Row {
                href: "/glossary/example.alpha".to_owned(),
                name: "見本の甲".to_owned(),
                sub: "見本の甲の説明。".to_owned(),
            }
        );
    }

    #[test]
    fn 用語集が無ければ_節も無い() {
        assert!(groups(&Sheet::default(), Lang::En).is_empty());
    }
}
