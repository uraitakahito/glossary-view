//! 星図の配置: 用語を星、用語どうしの結びを線にして、置く場所を決める。ブラウザには触れない（native で試験する）。
//!
//! - 場所は、答え（[`Sheet`]）だけから計算する。乱数も時刻も使わないので、同じ答えなら、開くたびに同じ形になる。
//! - 用語集ごとに寄せ、結ばれた星を近づけ、どの星も互いに離す（決まった回数だけ繰り返して、止める）。
//! - 出来た場所は 0〜1 の枠に収める。canvas の大きさに合わせるのは [`Chart::place`]。
use glossary_view_core::sheet::Sheet;

/// 寄せて離す計算を繰り返す回数。
const STEPS: usize = 300;

/// canvas の縁と星の間の余白（CSS の px）。星の名の字が収まる幅を取る。
const MARGIN: f32 = 56.0;

/// 星を押したと見る、星の真ん中からの遠さ（CSS の px）の下限。小さい星も押せるようにする。
const REACH: f32 = 16.0;

/// 星 1 つ（用語 1 つ。並びは答えの `terms` と同じ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// 場所（0〜1）。
    pub x: f32,
    pub y: f32,
    /// 用語集の番号。
    pub glossary: usize,
    /// この用語を指す用語の数。
    pub pointed: usize,
}

/// 星図 1 枚。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub stars: Vec<Star>,
    /// 線（結ばれた 2 つの星の番号。小さい方が先）。互いに指し合う 2 つの用語も、線は 1 本。
    pub lines: Vec<[usize; 2]>,
    /// 結び（指す星・指される星）。答えの `links` のうち、在る星どうしを結ぶ物。
    links: Vec<[usize; 2]>,
}

impl Chart {
    /// 答えから、星図を作る。
    pub fn of(sheet: &Sheet) -> Self {
        let count = sheet.terms.len();
        let mut links: Vec<[usize; 2]> = sheet
            .links
            .iter()
            .map(|[from, to]| [*from as usize, *to as usize])
            .filter(|[from, to]| from != to && *from < count && *to < count)
            .collect();
        links.sort_unstable();
        links.dedup();
        let mut lines: Vec<[usize; 2]> =
            links.iter().map(|[a, b]| [*a.min(b), *a.max(b)]).collect();
        lines.sort_unstable();
        lines.dedup();

        let glossaries: Vec<usize> = sheet.terms.iter().map(|t| t.glossary as usize).collect();
        let spots = layout(&glossaries, &lines);
        let stars = spots
            .into_iter()
            .enumerate()
            .map(|(n, (x, y))| Star {
                x,
                y,
                glossary: glossaries[n],
                pointed: links.iter().filter(|[_, to]| *to == n).count(),
            })
            .collect();
        Self {
            stars,
            lines,
            links,
        }
    }

    /// 星 `n` が指す星（番号の順）。
    pub fn points_to(&self, n: usize) -> Vec<usize> {
        self.links
            .iter()
            .filter(|[from, _]| *from == n)
            .map(|[_, to]| *to)
            .collect()
    }

    /// 星 `n` を指す星（番号の順）。
    pub fn pointed_by(&self, n: usize) -> Vec<usize> {
        self.links
            .iter()
            .filter(|[_, to]| *to == n)
            .map(|[from, _]| *from)
            .collect()
    }

    /// 星 `a` と星 `b` が、線で結ばれているか。
    pub fn tied(&self, a: usize, b: usize) -> bool {
        self.lines.contains(&[a.min(b), a.max(b)])
    }

    /// 星 `n` の、canvas（CSS の大きさ `width`・`height`）の中の場所（px）。
    pub fn place(&self, n: usize, width: f32, height: f32) -> (f32, f32) {
        let star = self.stars[n];
        let span = |size: f32| (size - 2.0 * MARGIN).max(1.0);
        let start = |size: f32| (size - span(size)) / 2.0;
        (
            start(width) + star.x * span(width),
            start(height) + star.y * span(height),
        )
    }

    /// 星 `n` の光の大きさ（四角の半分の幅。px）。指される数が多いほど大きい。
    pub fn glow(&self, n: usize) -> f32 {
        (18.0 + 6.0 * (self.stars[n].pointed as f32).sqrt()).min(42.0)
    }

    /// canvas の中の点（px）に、いちばん近い星。どの星からも遠ければ、無い。
    pub fn hit(&self, x: f32, y: f32, width: f32, height: f32) -> Option<usize> {
        (0..self.stars.len())
            .map(|n| {
                let (sx, sy) = self.place(n, width, height);
                (n, (sx - x).hypot(sy - y))
            })
            // 光の芯（四角の 3 割ほど）より少し広く取る。
            .filter(|(n, far)| *far <= (self.glow(*n) * 0.4).max(REACH))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(n, _)| n)
    }
}

/// 場所を決める（0〜1）。`glossaries` は星ごとの用語集の番号、`lines` は結ばれた星の組。
fn layout(glossaries: &[usize], lines: &[[usize; 2]]) -> Vec<(f32, f32)> {
    let count = glossaries.len();
    if count == 0 {
        return Vec::new();
    }
    // 用語の在る用語集を、輪の上に並べる（1 つだけなら、真ん中）。
    let mut used: Vec<usize> = glossaries.to_vec();
    used.sort_unstable();
    used.dedup();
    let home = |glossary: usize| -> (f32, f32) {
        if used.len() < 2 {
            return (0.0, 0.0);
        }
        let turn = used.iter().position(|g| *g == glossary).unwrap_or(0) as f32 / used.len() as f32
            * std::f32::consts::TAU
            - std::f32::consts::FRAC_PI_2;
        (0.55 * turn.cos(), 0.55 * turn.sin())
    };
    // 初めの場所: 用語集の真ん中のまわりに、渦の形で置く（同じ場所に 2 つを置かない）。
    let mut spots: Vec<(f32, f32)> = Vec::with_capacity(count);
    let mut placed = vec![0usize; used.len()];
    for glossary in glossaries {
        let slot = used.iter().position(|g| g == glossary).unwrap_or(0);
        let size = glossaries.iter().filter(|g| *g == glossary).count() as f32;
        let nth = placed[slot] as f32;
        placed[slot] += 1;
        let (far, turn) = (0.3 * ((nth + 0.5) / size).sqrt(), nth * 2.399_963);
        let (cx, cy) = home(*glossary);
        spots.push((cx + far * turn.cos(), cy + far * turn.sin()));
    }
    // 星どうしの、ほどよい遠さ。
    let ease = 1.6 / (count as f32).sqrt();
    for step in 0..STEPS {
        // 動かす幅は、だんだん小さくする（止まる）。
        let heat = 0.08 * (1.0 - step as f32 / STEPS as f32);
        let mut push = vec![(0.0f32, 0.0f32); count];
        for a in 0..count {
            for b in a + 1..count {
                let (dx, dy) = (spots[a].0 - spots[b].0, spots[a].1 - spots[b].1);
                let far = dx.hypot(dy).max(1e-3);
                // 離す。
                let force = ease * ease / far;
                push[a].0 += dx / far * force;
                push[a].1 += dy / far * force;
                push[b].0 -= dx / far * force;
                push[b].1 -= dy / far * force;
            }
        }
        for [a, b] in lines {
            let (dx, dy) = (spots[*a].0 - spots[*b].0, spots[*a].1 - spots[*b].1);
            let far = dx.hypot(dy).max(1e-3);
            // 結ばれた星を近づける。
            let force = far * far / ease;
            push[*a].0 -= dx / far * force;
            push[*a].1 -= dy / far * force;
            push[*b].0 += dx / far * force;
            push[*b].1 += dy / far * force;
        }
        for (n, spot) in spots.iter_mut().enumerate() {
            // 用語集の真ん中へ寄せる。
            let (cx, cy) = home(glossaries[n]);
            let (px, py) = (
                push[n].0 + (cx - spot.0) * 0.6,
                push[n].1 + (cy - spot.1) * 0.6,
            );
            let size = px.hypot(py).max(1e-6);
            let moved = size.min(heat);
            spot.0 += px / size * moved;
            spot.1 += py / size * moved;
        }
    }
    // 0〜1 の枠に収める（幅の無い向きは、真ん中）。
    let fit = |pick: fn(&(f32, f32)) -> f32| -> (f32, f32) {
        let low = spots.iter().map(pick).fold(f32::INFINITY, f32::min);
        let high = spots.iter().map(pick).fold(f32::NEG_INFINITY, f32::max);
        (low, high - low)
    };
    let ((x0, xs), (y0, ys)) = (fit(|s| s.0), fit(|s| s.1));
    let scale = |v: f32, low: f32, span: f32| if span > 1e-6 { (v - low) / span } else { 0.5 };
    spots
        .into_iter()
        .map(|(x, y)| (scale(x, x0, xs), scale(y, y0, ys)))
        .collect()
}

#[cfg(test)]
mod tests {
    use glossary_view_core::sheet::{SheetGlossary, SheetTerm};

    use super::*;
    use crate::state::tests::sheet;

    /// 作り物の大きな答え: 用語集 `glossaries` つ・用語 `terms` つ・結びは、隣と 7 つ先へ。
    fn big(glossaries: u32, terms: u32) -> Sheet {
        Sheet {
            glossaries: (0..glossaries)
                .map(|n| SheetGlossary {
                    name: format!("example-{n}"),
                    display_name: format!("見本 {n}"),
                })
                .collect(),
            terms: (0..terms)
                .map(|n| SheetTerm {
                    fqn: format!("example-{}.term-{n}", n % glossaries),
                    glossary: n % glossaries,
                    display_name: format!("見本の用語 {n}"),
                    excerpt: String::new(),
                    length: 0,
                    updated_at: 0,
                })
                .collect(),
            links: (0..terms)
                .flat_map(|n| [[n, (n + 1) % terms], [n, (n + 7) % terms]])
                .collect(),
            stale: None,
            ..Sheet::default()
        }
    }

    #[test]
    fn 同じ答えなら_同じ形() {
        let chart = Chart::of(&sheet());
        assert_eq!(chart, Chart::of(&sheet()));
        assert_eq!(chart.stars.len(), 3);
        let big = big(4, 55);
        assert_eq!(Chart::of(&big), Chart::of(&big));
    }

    #[test]
    fn 星は枠の内に在り_重ならない() {
        let chart = Chart::of(&big(4, 55));
        assert_eq!(chart.stars.len(), 55);
        for star in &chart.stars {
            assert!((0.0..=1.0).contains(&star.x) && (0.0..=1.0).contains(&star.y));
            assert!(star.x.is_finite() && star.y.is_finite());
        }
        for a in 0..55 {
            for b in a + 1..55 {
                let (p, q) = (chart.place(a, 1200.0, 800.0), chart.place(b, 1200.0, 800.0));
                let far = (p.0 - q.0).hypot(p.1 - q.1);
                assert!(far > 12.0, "{a} と {b} が近い（{far} px）");
            }
        }
    }

    #[test]
    fn 線は_結ばれた組ごとに_1_本() {
        // 甲 → 乙、丙 → 甲。
        let chart = Chart::of(&sheet());
        assert_eq!(chart.lines, [[0, 1], [0, 2]]);
        assert_eq!(
            chart.stars.iter().map(|s| s.pointed).collect::<Vec<_>>(),
            [1, 1, 0]
        );
        assert_eq!(
            (chart.points_to(0), chart.pointed_by(0)),
            (vec![1], vec![2])
        );
        assert!(chart.tied(1, 0) && chart.tied(0, 2) && !chart.tied(1, 2));
        // 互いに指し合う組・同じ結びの重なり・自分への結び・無い星への結びは、線を増やさない。
        let mut twisted = sheet();
        twisted.links = vec![[0, 1], [1, 0], [0, 1], [2, 2], [0, 9]];
        let chart = Chart::of(&twisted);
        assert_eq!(chart.lines, [[0, 1]]);
        assert_eq!((chart.points_to(0), chart.points_to(1)), (vec![1], vec![0]));
        assert_eq!(chart.stars[2].pointed, 0);
    }

    #[test]
    fn 結ばれた星は_結ばれていない星より近い() {
        // 用語集 1 つに 12 の用語。0 と 1 だけを結ぶ。
        let mut sheet = big(1, 12);
        sheet.links = vec![[0, 1]];
        let chart = Chart::of(&sheet);
        let far = |a: usize, b: usize| {
            (chart.stars[a].x - chart.stars[b].x).hypot(chart.stars[a].y - chart.stars[b].y)
        };
        let others: f32 = (2..12).map(|n| far(0, n)).sum::<f32>() / 10.0;
        assert!(far(0, 1) < others, "{} と {}", far(0, 1), others);
    }

    #[test]
    fn 用語集ごとに寄る() {
        // 結びが無ければ、同じ用語集の星どうしの方が、違う用語集の星より近い。
        let mut sheet = big(3, 30);
        sheet.links.clear();
        let chart = Chart::of(&sheet);
        let far = |a: usize, b: usize| {
            (chart.stars[a].x - chart.stars[b].x).hypot(chart.stars[a].y - chart.stars[b].y)
        };
        let (mut same, mut other) = (Vec::new(), Vec::new());
        for a in 0..30 {
            for b in a + 1..30 {
                if chart.stars[a].glossary == chart.stars[b].glossary {
                    same.push(far(a, b));
                } else {
                    other.push(far(a, b));
                }
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        assert!(mean(&same) < mean(&other));
    }

    #[test]
    fn 星が_1_つ_も_無い時と_1_つだけの時() {
        assert_eq!(Chart::of(&Sheet::default()), Chart::default());
        let chart = Chart::of(&big(1, 1));
        assert_eq!((chart.stars[0].x, chart.stars[0].y), (0.5, 0.5));
        assert_eq!(chart.place(0, 800.0, 600.0), (400.0, 300.0));
        // 小さい canvas でも、場所は数になる。
        let (x, y) = chart.place(0, 10.0, 10.0);
        assert!(x.is_finite() && y.is_finite());
    }

    #[test]
    fn 点から_いちばん近い星を引く() {
        let chart = Chart::of(&sheet());
        for n in 0..3 {
            let (x, y) = chart.place(n, 900.0, 700.0);
            assert_eq!(chart.hit(x + 3.0, y - 3.0, 900.0, 700.0), Some(n));
        }
        // 星の無い所（縁の外の角）。
        assert_eq!(chart.hit(1.0, 1.0, 900.0, 700.0), None);
    }
}
