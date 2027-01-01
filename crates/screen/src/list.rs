//! 横の一覧の中身: `/api/catalog` の答えから、用語集ごとの節と、用語の行と、選んだ用語の字を組む。
//! ブラウザには触れない（native で試験する）。
use glossary_view_core::sheet::{Sheet, SheetTerm};

use crate::map::{Layout, TITLE};
use crate::paint::HUES;
use crate::stars::Chart;
use crate::words::{Lang, t, t_with};

/// 用語集 1 つの節。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// 用語集の名（`data-group` に書く）。
    pub id: String,
    pub title: String,
    /// 星の色の番号（`data-hue` に書く。色は style の file が決める）。
    pub hue: usize,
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
    /// 星図でこの用語を選ぶ link（`#<用語集の名>.<用語の名>`）と、その読み上げの字。
    pub pick: String,
    pub pick_label: String,
    /// 今、選ばれている。
    pub picked: bool,
    pub name: String,
    /// 説明の初めの字。
    pub sub: String,
}

/// 一覧の節（用語集の並びの順）。用語集が 1 つも無ければ、空。`picked` は選んだ用語の番号。
pub fn groups(sheet: &Sheet, picked: Option<usize>, lang: Lang) -> Vec<Group> {
    sheet
        .glossaries
        .iter()
        .enumerate()
        .map(|(n, glossary)| {
            let rows: Vec<Row> = sheet
                .terms
                .iter()
                .enumerate()
                .filter(|(_, term)| usize::try_from(term.glossary) == Ok(n))
                .map(|(at, term)| Row {
                    href: page(term),
                    pick: pick(term),
                    pick_label: t_with(lang, "pick", &[("name", &term.display_name)]),
                    picked: picked == Some(at),
                    name: term.display_name.clone(),
                    sub: term.excerpt.clone(),
                })
                .collect();
            Group {
                id: glossary.name.clone(),
                title: glossary.display_name.clone(),
                hue: n % HUES.len(),
                count: rows.len(),
                note: rows.is_empty().then(|| t(lang, "no-terms").to_owned()),
                rows,
            }
        })
        .collect()
}

/// 用語の頁の path。
fn page(term: &SheetTerm) -> String {
    format!("/glossary/{}", term.fqn)
}

/// 星図で用語を選ぶ link。
fn pick(term: &SheetTerm) -> String {
    format!("#{}", term.fqn)
}

/// 選んだ用語の字（一覧の頭に出す）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    /// `<用語集の名>.<用語の名>`（`data-detail` に書く）。
    pub fqn: String,
    pub name: String,
    /// 用語集の表示名と、星の色の番号。
    pub glossary: String,
    pub hue: usize,
    /// 説明の初めの字。
    pub excerpt: String,
    /// 用語の頁の path。
    pub href: String,
    /// この用語が指す用語・この用語を指す用語。
    pub points_to: Vec<Tie>,
    pub pointed_by: Vec<Tie>,
}

/// 結ばれた用語 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tie {
    pub name: String,
    /// 星図でその用語を選ぶ link。
    pub pick: String,
}

/// 用語 `picked`（答えの `terms` の中の番号）の字。
pub fn detail(sheet: &Sheet, chart: &Chart, picked: usize) -> Option<Detail> {
    let term = sheet.terms.get(picked)?;
    let ties = |stars: Vec<usize>| -> Vec<Tie> {
        stars
            .into_iter()
            .filter_map(|n| sheet.terms.get(n))
            .map(|other| Tie {
                name: other.display_name.clone(),
                pick: pick(other),
            })
            .collect()
    };
    Some(Detail {
        fqn: term.fqn.clone(),
        name: term.display_name.clone(),
        glossary: sheet
            .glossaries
            .get(term.glossary as usize)
            .map(|g| g.display_name.clone())
            .unwrap_or_default(),
        hue: term.glossary as usize % HUES.len(),
        excerpt: term.excerpt.clone(),
        href: page(term),
        points_to: ties(chart.points_to(picked)),
        pointed_by: ties(chart.pointed_by(picked)),
    })
}

/// 絵の上に出す名の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    /// 星の名（星の下に、真ん中をそろえて置く）。
    Star,
    /// 区画の名（区画の真ん中に置く）。
    Plot,
    /// 島の名（用語集の名。島の頭の帯に、左をそろえて置く）。
    Isle,
}

impl LabelKind {
    /// class の字（見た目は style の file）。
    pub fn class(self) -> &'static str {
        match self {
            Self::Star => "label",
            Self::Plot => "label plot",
            Self::Isle => "label isle",
        }
    }
}

/// 絵の上に出す名 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub name: String,
    pub kind: LabelKind,
    /// 置く所（canvas の CSS の px）と、下へ離す幅（星なら、光の大きさ）。
    pub x: f32,
    pub y: f32,
    pub gap: f32,
    /// 名の幅の上限（px。区画と島の名は、四角からはみ出さないように切る）。
    pub width: Option<f32>,
    /// 選んだ用語の名。
    pub picked: bool,
}

/// 名を出す区画の、幅と高さの下の限り（px）。これより小さい区画の名は、選んだ時と pointer を載せた時だけ出す。
const ROOM: (f32, f32) = (44.0, 20.0);

/// 地図の上に出す名: 島の名（用語集の表示名）と、名の入る広さの区画の名。
/// 選んだ区画と、pointer の下の区画（`hover`）の名は、狭くても出す（幅は切らない）。
pub fn map_labels(
    sheet: &Sheet,
    layout: &Layout,
    picked: Option<usize>,
    hover: Option<usize>,
) -> Vec<Label> {
    let isles = layout.islands.iter().filter_map(|island| {
        Some(Label {
            name: sheet.glossaries.get(island.glossary)?.display_name.clone(),
            kind: LabelKind::Isle,
            x: island.rect.x + 8.0,
            y: island.rect.y + (TITLE - 18.0) / 2.0,
            gap: 0.0,
            width: Some((island.rect.w - 16.0).max(0.0)),
            picked: false,
        })
    });
    let plots = layout.plots.iter().filter_map(|plot| {
        let marked = picked == Some(plot.term) || hover == Some(plot.term);
        let roomy = plot.rect.w >= ROOM.0 && plot.rect.h >= ROOM.1;
        if !marked && !roomy {
            return None;
        }
        let (x, y) = plot.rect.center();
        Some(Label {
            name: sheet.terms.get(plot.term)?.display_name.clone(),
            kind: LabelKind::Plot,
            x,
            y: y - 9.0,
            gap: 0.0,
            width: roomy.then_some((plot.rect.w - 6.0).max(0.0)),
            picked: picked == Some(plot.term),
        })
    });
    isles.chain(plots).collect()
}

/// 名を出す星の数の上限（選んでいない時）。
const NAMED: usize = 8;

/// 星の横に出す名。選んだ星が在れば、その星と結ばれた星。無ければ、指される数の多い星（[`NAMED`] つまで）。
/// pointer の下の星（`hover`）の名は、いつも出す。
pub fn labels(
    sheet: &Sheet,
    chart: &Chart,
    picked: Option<usize>,
    hover: Option<usize>,
    width: f32,
    height: f32,
) -> Vec<Label> {
    let mut named: Vec<usize> = match picked {
        Some(p) => (0..chart.stars.len())
            .filter(|n| *n == p || chart.tied(p, *n))
            .collect(),
        None => {
            let mut most: Vec<usize> = (0..chart.stars.len())
                .filter(|n| chart.stars[*n].pointed > 0)
                .collect();
            // 指される数の多い順（同じ数なら、名の順）。
            most.sort_by_key(|n| (std::cmp::Reverse(chart.stars[*n].pointed), *n));
            most.truncate(NAMED);
            most.sort_unstable();
            most
        }
    };
    if let Some(h) = hover.filter(|h| *h < chart.stars.len() && !named.contains(h)) {
        named.push(h);
    }
    named
        .into_iter()
        .filter_map(|n| {
            let (x, y) = chart.place(n, width, height);
            Some(Label {
                name: sheet.terms.get(n)?.display_name.clone(),
                kind: LabelKind::Star,
                width: None,
                x,
                y,
                gap: chart.glow(n) * 0.4,
                picked: picked == Some(n),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sheet;

    #[test]
    fn 用語集ごとに節を作り_用語の行は頁への_path_を持つ() {
        let groups = groups(&sheet(), Some(1), Lang::Ja);
        assert_eq!(groups.len(), 2);
        assert_eq!((groups[0].hue, groups[1].hue), (0, 1));
        assert_eq!(
            groups[1].rows.iter().map(|r| r.picked).collect::<Vec<_>>(),
            [false, true, false]
        );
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
                pick: "#example.alpha".to_owned(),
                pick_label: "星図で選ぶ: 見本の甲".to_owned(),
                picked: false,
                name: "見本の甲".to_owned(),
                sub: "見本の甲の説明。".to_owned(),
            }
        );
    }

    #[test]
    fn 用語集が無ければ_節も無い() {
        assert!(groups(&Sheet::default(), None, Lang::En).is_empty());
    }

    #[test]
    fn 地図の名は_島の名と_名の入る区画の名() {
        let sheet = sheet();
        let layout = Layout::of(&sheet, 900.0, 600.0);
        let labels = map_labels(&sheet, &layout, Some(1), None);
        let names: Vec<(&str, LabelKind, bool)> = labels
            .iter()
            .map(|l| (l.name.as_str(), l.kind, l.picked))
            .collect();
        assert_eq!(
            names,
            [
                ("見本", LabelKind::Isle, false),
                ("見本の甲", LabelKind::Plot, false),
                ("見本の乙", LabelKind::Plot, true),
                ("見本の丙", LabelKind::Plot, false),
            ]
        );
        // 島の名は島の頭の帯の内、区画の名は区画の内（幅は、四角より狭い）。
        let island = layout.islands[0].rect;
        assert!(labels[0].x > island.x && labels[0].y > island.y && labels[0].y < island.y + TITLE);
        let plot = layout.plots[0].rect;
        assert!(plot.holds(labels[1].x, labels[1].y));
        assert!(labels[1].width.unwrap() < plot.w);
        // 狭い canvas では、区画の名は出さない。選んだ区画と、pointer の下の区画の名だけは出す（幅は切らない）。
        let small = Layout::of(&sheet, 90.0, 80.0);
        assert_eq!(map_labels(&sheet, &small, None, None).len(), 1);
        let marked = map_labels(&sheet, &small, Some(0), Some(2));
        assert_eq!(marked.len(), 3);
        assert_eq!(
            (marked[1].width, marked[1].picked, marked[2].picked),
            (None, true, false)
        );
    }

    #[test]
    fn 選んだ用語の字は_説明と_結ばれた用語を持つ() {
        // 甲 → 乙、丙 → 甲。
        let (sheet, chart) = (sheet(), Chart::of(&sheet()));
        let detail = detail(&sheet, &chart, 0).unwrap();
        assert_eq!(
            (
                detail.fqn.as_str(),
                detail.name.as_str(),
                detail.glossary.as_str(),
                detail.hue
            ),
            ("example.alpha", "見本の甲", "見本", 1)
        );
        assert_eq!(
            (detail.excerpt.as_str(), detail.href.as_str()),
            ("見本の甲の説明。", "/glossary/example.alpha")
        );
        let tie = |name: &str, pick: &str| Tie {
            name: name.to_owned(),
            pick: pick.to_owned(),
        };
        assert_eq!(detail.points_to, [tie("見本の乙", "#example.beta")]);
        assert_eq!(detail.pointed_by, [tie("見本の丙", "#example.gamma")]);
        assert_eq!(super::detail(&sheet, &chart, 9), None);
    }

    #[test]
    fn 星の名は_選んだ星と結ばれた星に出し_選んでいなければ_指される星に出す() {
        let (sheet, chart) = (sheet(), Chart::of(&sheet()));
        let names = |picked, hover| -> Vec<(String, bool)> {
            labels(&sheet, &chart, picked, hover, 800.0, 600.0)
                .into_iter()
                .map(|l| (l.name, l.picked))
                .collect()
        };
        let name = |s: &str, picked: bool| (s.to_owned(), picked);
        // 選んでいない: 指される星（甲・乙）。
        assert_eq!(
            names(None, None),
            [name("見本の甲", false), name("見本の乙", false)]
        );
        // pointer の下の星（丙）の名も出す。もう出ている星は、重ねない。
        assert_eq!(names(None, Some(2)).len(), 3);
        assert_eq!(names(None, Some(0)).len(), 2);
        // 乙を選ぶ: 乙と、結ばれた甲。
        assert_eq!(
            names(Some(1), None),
            [name("見本の甲", false), name("見本の乙", true)]
        );
        // 名の場所は、星の場所。
        let label = &labels(&sheet, &chart, Some(1), None, 800.0, 600.0)[1];
        assert_eq!((label.x, label.y), chart.place(1, 800.0, 600.0));
    }
}
