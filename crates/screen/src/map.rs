//! 地図の割り付け: 用語集を島、用語を区画にして、置く場所を決める。ブラウザには触れない（native で試験する）。
//!
//! - 島は用語集の並び（名の順）、区画は用語の並び（名の順）で、左上から右へ、段ごとに下へ並べる。
//!   場所は、答え（[`Sheet`]）と canvas の大きさだけで決まる（同じ答えと同じ大きさなら、同じ形）。
//! - 区画の広さは、説明の長さ（字の数）に合わせる。短い説明の区画も押せる広さを持ち、長い説明の区画だけが
//!   広がりすぎないように、長さに下と上の限りを置く（[`weight`]）。
//! - 区画の色は新しさ（[`Layout::fresh`]）: 答えの中で、今のバージョンになった時刻がいちばん古い用語を 0、いちばん新しい用語を 1 にする。
use glossary_view_core::sheet::Sheet;

/// canvas の縁と島の間の余白（CSS の px）。
const MARGIN: f32 = 16.0;

/// 島どうしの間（海。px）。島の四角を、この半分ずつ内へ寄せる。
const SEA: f32 = 20.0;

/// 島の頭に取る、用語集の名の帯の高さ（px）。
pub const TITLE: f32 = 26.0;

/// 島の縁と区画の間（px）。
const SHORE: f32 = 6.0;

/// 区画どうしの間（px）。区画の四角を、この半分ずつ内へ寄せる。
const LANE: f32 = 3.0;

/// 区画の広さに数える説明の長さの、下と上の限り（字の数）。
const SHORT: u32 = 80;
const LONG: u32 = 1600;

/// 四角（CSS の px。左上と、幅と高さ）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    /// 四辺を `by` ずつ内へ寄せる（幅と高さは 0 より小さくしない）。
    fn inset(self, by: f32) -> Self {
        let (w, h) = ((self.w - 2.0 * by).max(0.0), (self.h - 2.0 * by).max(0.0));
        Self {
            x: self.x + (self.w - w) / 2.0,
            y: self.y + (self.h - h) / 2.0,
            w,
            h,
        }
    }

    pub fn area(self) -> f32 {
        self.w * self.h
    }

    /// 真ん中。
    pub fn center(self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// 点が内に在るか。
    pub fn holds(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// 島 1 つ（用語の在る用語集 1 つ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Island {
    /// 用語集の番号（答えの `glossaries` の中の番号）。
    pub glossary: usize,
    pub rect: Rect,
}

/// 区画 1 つ（用語 1 つ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    /// 用語の番号（答えの `terms` の中の番号）。
    pub term: usize,
    pub rect: Rect,
    /// 新しさ（0 = 答えの中でいちばん古い、1 = いちばん新しい）。
    pub fresh: f32,
}

/// 地図 1 枚。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// 島（用語集の並びの順）。
    pub islands: Vec<Island>,
    /// 区画（用語の並びの順）。
    pub plots: Vec<Plot>,
}

/// 区画の広さに数える重み（説明の長さに、下と上の限りを置いた物）。
pub fn weight(length: u32) -> f32 {
    length.clamp(SHORT, LONG) as f32
}

/// 島と区画の数（用語の在る用語集の数と、用語の数）。canvas の大きさに依らない。
pub fn counts(sheet: &Sheet) -> (usize, usize) {
    let mut used: Vec<u32> = sheet.terms.iter().map(|term| term.glossary).collect();
    used.sort_unstable();
    used.dedup();
    (used.len(), sheet.terms.len())
}

impl Layout {
    /// 答えを、canvas（CSS の大きさ `width`・`height`）に割り付ける。
    pub fn of(sheet: &Sheet, width: f32, height: f32) -> Self {
        // 島ごとの用語（用語集の番号の順。用語は答えの並びの順）。
        let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
        for (n, term) in sheet.terms.iter().enumerate() {
            let glossary = term.glossary as usize;
            match groups.iter_mut().find(|(g, _)| *g == glossary) {
                Some((_, terms)) => terms.push(n),
                None => groups.push((glossary, vec![n])),
            }
        }
        groups.sort_by_key(|(glossary, _)| *glossary);
        let heavy = |n: usize| weight(sheet.terms[n].length);
        // 新しさ: いちばん古い時刻からいちばん新しい時刻までの、どこに在るか。全て同じ時刻なら、全て新しい。
        let times = || sheet.terms.iter().map(|term| term.updated_at);
        let (old, new) = (times().min().unwrap_or(0), times().max().unwrap_or(0));
        let fresh = |n: usize| match new - old {
            0 => 1.0,
            span => (sheet.terms[n].updated_at - old) as f32 / span as f32,
        };

        let sea = Rect {
            x: 0.0,
            y: 0.0,
            w: width,
            h: height,
        }
        .inset(MARGIN - SEA / 2.0);
        // 島の広さは、区画の重みの和。
        let lands: Vec<f32> = groups
            .iter()
            .map(|(_, terms)| terms.iter().map(|n| heavy(*n)).sum())
            .collect();
        let mut layout = Self::default();
        for ((glossary, terms), land) in groups.iter().zip(strips(&lands, sea)) {
            let rect = land.inset(SEA / 2.0);
            layout.islands.push(Island {
                glossary: *glossary,
                rect,
            });
            // 区画は、名の帯の下に敷く。
            let field = Rect {
                x: rect.x,
                y: rect.y + TITLE,
                w: rect.w,
                h: (rect.h - TITLE).max(0.0),
            }
            .inset(SHORE - LANE / 2.0);
            let weights: Vec<f32> = terms.iter().map(|n| heavy(*n)).collect();
            for (term, plot) in terms.iter().zip(strips(&weights, field)) {
                layout.plots.push(Plot {
                    term: *term,
                    rect: plot.inset(LANE / 2.0),
                    fresh: fresh(*term),
                });
            }
        }
        layout.plots.sort_by_key(|plot| plot.term);
        layout
    }

    /// 用語 `term` の区画。
    pub fn plot(&self, term: usize) -> Option<&Plot> {
        self.plots.iter().find(|plot| plot.term == term)
    }

    /// canvas の中の点（px）に在る区画の、用語の番号。海と、島の名の帯には無い。
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.plots
            .iter()
            .find(|plot| plot.rect.holds(x, y))
            .map(|plot| plot.term)
    }
}

/// `rect` を、`weights` の並びの順に、重みに合った広さの四角に分ける。左から右へ並べ、段ごとに下へ進む。
/// 段に足すのは、足した方が、段の中の四角が正方形に近くなる間だけ。
fn strips(weights: &[f32], rect: Rect) -> Vec<Rect> {
    let total: f32 = weights.iter().sum();
    if weights.is_empty() || total <= 0.0 || rect.w <= 0.0 || rect.h <= 0.0 {
        return vec![
            Rect {
                x: rect.x,
                y: rect.y,
                w: 0.0,
                h: 0.0,
            };
            weights.len()
        ];
    }
    // 重み 1 の広さ（px²）。
    let unit = rect.area() / total;
    // 段（`row`）の高さと、段の中の四角の、正方形からの遠さ（縦横の比の平均）。
    let height = |row: &[f32]| row.iter().sum::<f32>() * unit / rect.w;
    let far = |row: &[f32]| {
        let h = height(row);
        row.iter()
            .map(|weight| {
                let w = weight * unit / h;
                (w / h).max(h / w)
            })
            .sum::<f32>()
            / row.len() as f32
    };
    let mut out = Vec::with_capacity(weights.len());
    let (mut from, mut y) = (0, rect.y);
    while from < weights.len() {
        let mut until = from + 1;
        while until < weights.len() && far(&weights[from..=until]) <= far(&weights[from..until]) {
            until += 1;
        }
        let row = &weights[from..until];
        let h = height(row);
        let mut x = rect.x;
        for weight in row {
            let w = weight * unit / h;
            out.push(Rect { x, y, w, h });
            x += w;
        }
        y += h;
        from = until;
    }
    out
}

#[cfg(test)]
mod tests {
    use glossary_view_core::sheet::{SheetGlossary, SheetTerm};

    use super::*;
    use crate::state::tests::sheet;

    /// 作り物の大きな答え: 用語集 `glossaries` つ・用語 `terms` つ。説明の長さと時刻は、番号から決める。
    fn big(glossaries: u32, terms: u32) -> Sheet {
        let mut sheet = Sheet {
            glossaries: (0..glossaries)
                .map(|n| SheetGlossary {
                    name: format!("example-{n}"),
                    display_name: format!("見本 {n}"),
                })
                .collect(),
            terms: (0..terms)
                .map(|n| SheetTerm {
                    fqn: format!("example-{}.term-{n:03}", n % glossaries),
                    glossary: n % glossaries,
                    display_name: format!("見本の用語 {n}"),
                    excerpt: String::new(),
                    length: 40 + (n * 97) % 900,
                    updated_at: 1_798_243_200_000 + i64::from(n) * 3_600_000,
                })
                .collect(),
            links: Vec::new(),
            stale: None,
            ..Sheet::default()
        };
        sheet.terms.sort_by(|a, b| a.fqn.cmp(&b.fqn));
        sheet
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.w - 0.01
            && b.x < a.x + a.w - 0.01
            && a.y < b.y + b.h - 0.01
            && b.y < a.y + a.h - 0.01
    }

    #[test]
    fn 同じ答えと同じ大きさなら_同じ形() {
        let sheet = big(4, 55);
        assert_eq!(
            Layout::of(&sheet, 1200.0, 800.0),
            Layout::of(&sheet, 1200.0, 800.0)
        );
        assert_eq!(counts(&sheet), (4, 55));
        // 用語の無い用語集は、島にならない。
        assert_eq!(counts(&self::sheet()), (1, 3));
        let layout = Layout::of(&self::sheet(), 900.0, 600.0);
        assert_eq!((layout.islands.len(), layout.plots.len()), (1, 3));
        assert_eq!(layout.islands[0].glossary, 1);
    }

    #[test]
    fn 島と区画は_枠の内に在り_重ならない() {
        let layout = Layout::of(&big(4, 55), 1200.0, 800.0);
        assert_eq!((layout.islands.len(), layout.plots.len()), (4, 55));
        for (n, island) in layout.islands.iter().enumerate() {
            let r = island.rect;
            assert!(r.x >= MARGIN - 0.01 && r.y >= MARGIN - 0.01, "{r:?}");
            assert!(r.x + r.w <= 1200.0 - MARGIN + 0.01 && r.y + r.h <= 800.0 - MARGIN + 0.01);
            for other in &layout.islands[n + 1..] {
                assert!(!overlap(r, other.rect));
            }
        }
        for (n, plot) in layout.plots.iter().enumerate() {
            assert_eq!(plot.term, n);
            assert!(plot.rect.w > 8.0 && plot.rect.h > 8.0, "{:?}", plot.rect);
            for other in &layout.plots[n + 1..] {
                assert!(!overlap(plot.rect, other.rect), "{n} と {}", other.term);
            }
        }
    }

    #[test]
    fn 区画は_自分の用語集の島の_名の帯の下に在る() {
        let sheet = big(3, 30);
        let layout = Layout::of(&sheet, 1000.0, 700.0);
        for plot in &layout.plots {
            let glossary = sheet.terms[plot.term].glossary as usize;
            let island = layout
                .islands
                .iter()
                .find(|i| i.glossary == glossary)
                .unwrap();
            let (r, i) = (plot.rect, island.rect);
            assert!(r.x >= i.x && r.x + r.w <= i.x + i.w + 0.01);
            assert!(r.y >= i.y + TITLE && r.y + r.h <= i.y + i.h + 0.01);
        }
    }

    #[test]
    fn 広さは_説明の長さに合う() {
        // 分ける所だけを見る（間を取る前の四角）。
        let weights = [100.0, 300.0, 200.0, 400.0];
        let rect = Rect {
            x: 10.0,
            y: 20.0,
            w: 500.0,
            h: 200.0,
        };
        let parts = strips(&weights, rect);
        for (weight, part) in weights.iter().zip(&parts) {
            assert!((part.area() - weight * 100.0).abs() < 1.0, "{part:?}");
        }
        // 並びの順に、左から右へ、段ごとに下へ。
        for pair in parts.windows(2) {
            assert!(pair[1].y > pair[0].y || pair[1].x > pair[0].x);
        }
        // 限り: 短い説明も広さを持ち、長い説明は広がりすぎない。
        assert_eq!(
            (weight(0), weight(500), weight(99_999)),
            (80.0, 500.0, 1600.0)
        );
        // 長い説明の区画の方が広い。
        let mut sheet = sheet();
        sheet.terms[0].length = 900;
        sheet.terms[1].length = 100;
        let layout = Layout::of(&sheet, 900.0, 600.0);
        assert!(layout.plots[0].rect.area() > 3.0 * layout.plots[1].rect.area());
    }

    #[test]
    fn 新しさは_答えの中の_古い時刻から新しい時刻までの所() {
        let mut sheet = sheet();
        // 全て同じ時刻なら、全て新しい。
        assert!(
            Layout::of(&sheet, 900.0, 600.0)
                .plots
                .iter()
                .all(|p| p.fresh == 1.0)
        );
        sheet.terms[0].updated_at = 1_000;
        sheet.terms[1].updated_at = 2_000;
        sheet.terms[2].updated_at = 5_000;
        let fresh: Vec<f32> = Layout::of(&sheet, 900.0, 600.0)
            .plots
            .iter()
            .map(|p| p.fresh)
            .collect();
        assert_eq!(fresh, [0.0, 0.25, 1.0]);
    }

    #[test]
    fn 点から_区画を引く() {
        let layout = Layout::of(&big(4, 55), 1200.0, 800.0);
        for plot in &layout.plots {
            let (x, y) = plot.rect.center();
            assert_eq!(layout.hit(x, y), Some(plot.term));
            assert_eq!(layout.plot(plot.term), Some(plot));
        }
        // 縁の余白と、島の名の帯には、区画が無い。
        assert_eq!(layout.hit(2.0, 2.0), None);
        let island = layout.islands[0].rect;
        assert_eq!(layout.hit(island.x + 30.0, island.y + TITLE / 2.0), None);
    }

    #[test]
    fn 用語が無い時と_小さすぎる_canvas() {
        assert_eq!(
            Layout::of(&Sheet::default(), 800.0, 600.0),
            Layout::default()
        );
        let layout = Layout::of(&sheet(), 10.0, 10.0);
        assert_eq!(layout.plots.len(), 3);
        for plot in &layout.plots {
            let r = plot.rect;
            assert!(r.x.is_finite() && r.y.is_finite() && r.w >= 0.0 && r.h >= 0.0);
        }
    }
}
