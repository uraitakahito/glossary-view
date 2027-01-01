//! 流れの割り付け: 横を時間にして、版の上がりと承認待ちの提案を置く。ブラウザには触れない（native で試験する）。
//!
//! - 用語集 1 つが帯 1 本（用語か、承認待ちの提案の在る用語集だけ。名の順に上から）。帯の中に、用語 1 つが行 1 本（名の順に上から）。
//!   今の用語に無い用語への提案（新しく作る提案）と、用語集への提案は、帯のいちばん下の行に置く。
//! - 横は時間（UTC）。答え（[`Sheet`]）の中の、いちばん古い時刻を左の端、いちばん新しい時刻を右の端にする
//!   （全てが同じ時刻なら、真ん中）。今の時刻は使わない（同じ答えと同じ大きさなら、同じ形）。
//! - 点は、版 1 つ（[`Mark::Step`]）か、承認待ちの提案 1 つ（[`Mark::Pending`]）。
use glossary_view_core::sheet::Sheet;

use crate::map::{Rect, TITLE};

/// canvas の縁と帯の間の余白（CSS の px）。
const MARGIN: f32 = 16.0;

/// 帯どうしの間（px）。
const GAP: f32 = 10.0;

/// 下に取る、時刻の目盛りの高さ（px）。
pub const AXIS: f32 = 26.0;

/// 帯の左右の端と、時間の端の間（px。端の点が帯からはみ出さないように）。
const PAD: f32 = 22.0;

/// 点を押せる近さ（px）。
const REACH: f32 = 12.0;

/// 目盛りの数（時刻に幅が在る時）。
const TICKS: usize = 5;

/// 点の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// 版 1 つ（答えの `steps` の中の番号）。
    Step(usize),
    /// 承認待ちの提案 1 つ（答えの `pending` の中の番号）。
    Pending(usize),
}

/// 点 1 つ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub mark: Mark,
    /// 用語の番号（答えの `terms` の中の番号）。用語の無い提案では無い。
    pub term: Option<usize>,
    /// 用語集の番号（色に使う）。
    pub glossary: usize,
    pub x: f32,
    pub y: f32,
}

/// 帯 1 本（用語集 1 つ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    /// 用語集の番号（答えの `glossaries` の中の番号）。
    pub glossary: usize,
    pub rect: Rect,
}

/// 用語 1 つの行の線（初めの点から終わりの点まで。点が 2 つより少なければ、長さ 0）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trail {
    pub term: usize,
    pub glossary: usize,
    pub from: f32,
    pub to: f32,
    pub y: f32,
}

/// 時刻の目盛り 1 つ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    pub x: f32,
    /// UNIX のミリ秒。
    pub at: i64,
}

/// 流れ 1 枚。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// 帯（用語集の並びの順）。
    pub lanes: Vec<Lane>,
    /// 用語の行の線（用語の並びの順）。
    pub trails: Vec<Trail>,
    /// 点（版を先に、答えの並びの順。承認待ちの提案を後に）。
    pub dots: Vec<Dot>,
    /// 目盛り（左から）。時刻が 1 つも無ければ空。
    pub ticks: Vec<Tick>,
    /// 目盛りの字を置く高さ（px）。
    pub axis: f32,
    /// 時刻の幅が 2 日より短い（目盛りに時と分まで書く）。
    pub fine: bool,
}

/// 帯・版・承認待ちの提案の数。canvas の大きさに依らない。
pub fn counts(sheet: &Sheet) -> (usize, usize, usize) {
    (rows(sheet).len(), sheet.steps.len(), sheet.pending.len())
}

/// 帯ごとの行: 用語集の番号・用語（答えの並びの順）・用語の無い提案が在るか。
fn rows(sheet: &Sheet) -> Vec<(usize, Vec<usize>, bool)> {
    let mut lanes: Vec<(usize, Vec<usize>, bool)> = Vec::new();
    let lane = |lanes: &mut Vec<(usize, Vec<usize>, bool)>, glossary: usize| -> usize {
        match lanes.iter().position(|(g, _, _)| *g == glossary) {
            Some(at) => at,
            None => {
                lanes.push((glossary, Vec::new(), false));
                lanes.len() - 1
            }
        }
    };
    for (n, term) in sheet.terms.iter().enumerate() {
        let at = lane(&mut lanes, term.glossary as usize);
        lanes[at].1.push(n);
    }
    for pending in &sheet.pending {
        let known = pending
            .term
            .is_some_and(|t| (t as usize) < sheet.terms.len());
        if !known {
            let at = lane(&mut lanes, pending.glossary as usize);
            lanes[at].2 = true;
        }
    }
    lanes.sort_by_key(|(glossary, _, _)| *glossary);
    lanes
}

impl Plan {
    /// 答えを、canvas（CSS の大きさ `width`・`height`）に割り付ける。
    pub fn of(sheet: &Sheet, width: f32, height: f32) -> Self {
        let rows = rows(sheet);
        if rows.is_empty() {
            return Self::default();
        }
        // 時間の幅。
        let times = || {
            sheet
                .steps
                .iter()
                .map(|s| s.at)
                .chain(sheet.pending.iter().map(|p| p.at))
        };
        let (start, end) = (times().min(), times().max());
        let (left, right) = (MARGIN + PAD, (width - MARGIN - PAD).max(MARGIN + PAD));
        let place = |at: i64| -> f32 {
            match (start, end) {
                (Some(start), Some(end)) if end > start => {
                    let part = (at - start) as f64 / (end - start) as f64;
                    left + (right - left) * part as f32
                }
                _ => (left + right) / 2.0,
            }
        };
        // 帯: 行の数に合わせて高さを分ける。
        let count =
            |(_, terms, extra): &(usize, Vec<usize>, bool)| terms.len() + usize::from(*extra);
        let total: usize = rows.iter().map(count).sum();
        let room = (height - 2.0 * MARGIN - AXIS).max(0.0);
        let gaps = GAP * (rows.len() - 1) as f32;
        let titles = TITLE * rows.len() as f32;
        let each = ((room - gaps - titles) / total.max(1) as f32).max(0.0);
        let mut plan = Self {
            axis: MARGIN + room + 6.0,
            fine: matches!((start, end), (Some(s), Some(e)) if e - s < 2 * 86_400_000),
            ..Self::default()
        };
        // 用語ごとの行の高さと、用語の無い提案の行の高さ（帯ごと）。
        let mut term_y = vec![0.0_f32; sheet.terms.len()];
        let mut extra_y: Vec<(usize, f32)> = Vec::new();
        let mut y = MARGIN;
        for row in &rows {
            let (glossary, terms, extra) = row;
            let h = TITLE + each * count(row) as f32;
            plan.lanes.push(Lane {
                glossary: *glossary,
                rect: Rect {
                    x: MARGIN,
                    y,
                    w: (width - 2.0 * MARGIN).max(0.0),
                    h,
                },
            });
            for (n, term) in terms.iter().enumerate() {
                term_y[*term] = y + TITLE + each * (n as f32 + 0.5);
            }
            if *extra {
                extra_y.push((*glossary, y + TITLE + each * (terms.len() as f32 + 0.5)));
            }
            y += h + GAP;
        }
        let glossary_of = |term: usize| sheet.terms[term].glossary as usize;
        // 点: 版。
        for (n, step) in sheet.steps.iter().enumerate() {
            let term = step.term as usize;
            if term >= sheet.terms.len() {
                continue;
            }
            plan.dots.push(Dot {
                mark: Mark::Step(n),
                term: Some(term),
                glossary: glossary_of(term),
                x: place(step.at),
                y: term_y[term],
            });
        }
        // 点: 承認待ちの提案。
        for (n, pending) in sheet.pending.iter().enumerate() {
            let term = pending
                .term
                .map(|t| t as usize)
                .filter(|t| *t < sheet.terms.len());
            let glossary = term.map_or(pending.glossary as usize, glossary_of);
            let y = match term {
                Some(term) => term_y[term],
                None => match extra_y.iter().find(|(g, _)| *g == glossary) {
                    Some((_, y)) => *y,
                    None => continue,
                },
            };
            plan.dots.push(Dot {
                mark: Mark::Pending(n),
                term,
                glossary,
                x: place(pending.at),
                y,
            });
        }
        // 用語の行の線。
        for (term, &y) in term_y.iter().enumerate() {
            let xs = || {
                plan.dots
                    .iter()
                    .filter(|d| d.term == Some(term))
                    .map(|d| d.x)
            };
            let (from, to) = (xs().reduce(f32::min), xs().reduce(f32::max));
            if let (Some(from), Some(to)) = (from, to) {
                plan.trails.push(Trail {
                    term,
                    glossary: glossary_of(term),
                    from,
                    to,
                    y,
                });
            }
        }
        // 目盛り。
        if let (Some(start), Some(end)) = (start, end) {
            if end > start {
                plan.ticks = (0..TICKS)
                    .map(|n| {
                        let at = start + (end - start) * n as i64 / (TICKS as i64 - 1);
                        Tick { x: place(at), at }
                    })
                    .collect();
            } else {
                plan.ticks.push(Tick {
                    x: place(start),
                    at: start,
                });
            }
        }
        plan
    }

    /// 点（`x`・`y`）にいちばん近い点の用語（[`REACH`] より遠ければ、無い。用語の無い提案の点も、無い）。
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.dots
            .iter()
            .map(|dot| ((dot.x - x).hypot(dot.y - y), dot))
            .filter(|(far, _)| *far <= REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .and_then(|(_, dot)| dot.term)
    }
}

/// 日付（`1970-01-01` からの日の数）を、年・月・日にする。
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// 時刻（UNIX のミリ秒）の字（UTC）。`fine` なら `12-26 09:30`、そうでなければ `2026-12-26`。
pub fn stamp(at: i64, fine: bool) -> String {
    let seconds = at.div_euclid(1000);
    let (year, month, day) = civil(seconds.div_euclid(86_400));
    let of_day = seconds.rem_euclid(86_400);
    if fine {
        format!(
            "{month:02}-{day:02} {:02}:{:02}",
            of_day / 3600,
            of_day % 3600 / 60
        )
    } else {
        format!("{year:04}-{month:02}-{day:02}")
    }
}

/// 時刻（UNIX のミリ秒）の字（UTC。`2026-12-26 09:30 UTC`）。
pub fn when(at: i64) -> String {
    format!("{} {} UTC", stamp(at, false), &stamp(at, true)[6..])
}

#[cfg(test)]
pub(crate) mod tests {
    use glossary_view_core::sheet::{Pending, Step};

    use super::*;
    use crate::state::tests::sheet;

    /// 2026-12-26T00:00:00Z。
    pub(crate) const BASE: i64 = 1_798_243_200_000;
    pub(crate) const DAY: i64 = 86_400_000;

    /// 作り物の答え（`state` の試験の物）に、版 4 つと、承認待ちの提案 2 つを足した物。
    /// 用語 0 は版 2 つ（6 日前と今）、用語 1・2 は版 1 つ。提案は、用語 2 への直しと、新しい用語。
    pub(crate) fn flowing() -> Sheet {
        let step = |term: u32, version: &str, at: i64| Step {
            term,
            version: version.to_owned(),
            at,
            source: "import".to_owned(),
            deleted: false,
        };
        Sheet {
            steps: vec![
                step(0, "0.0", BASE - 6 * DAY),
                step(0, "0.1", BASE),
                step(1, "0.1", BASE),
                step(2, "0.1", BASE),
            ],
            pending: vec![
                Pending {
                    glossary: 1,
                    term: Some(2),
                    kind: "term_update".to_owned(),
                    at: BASE + 2 * DAY,
                },
                Pending {
                    glossary: 1,
                    term: None,
                    kind: "term_create".to_owned(),
                    at: BASE + 4 * DAY,
                },
            ],
            ..sheet()
        }
    }

    #[test]
    fn 帯は用語の在る用語集だけで_点は版と提案の数だけ在る() {
        let sheet = flowing();
        assert_eq!(counts(&sheet), (1, 4, 2));
        let plan = Plan::of(&sheet, 800.0, 600.0);
        assert_eq!(plan.lanes.len(), 1);
        assert_eq!(plan.lanes[0].glossary, 1);
        assert_eq!(plan.dots.len(), 6);
        assert_eq!(plan.trails.len(), 3);
        // 帯は枠の内に収まり、点は帯の内に在る。
        let lane = plan.lanes[0].rect;
        assert!(lane.x >= 0.0 && lane.x + lane.w <= 800.0);
        assert!(lane.y >= 0.0 && lane.y + lane.h <= 600.0 - AXIS);
        for dot in &plan.dots {
            assert!(lane.holds(dot.x, dot.y), "{dot:?}");
        }
    }

    #[test]
    fn 横は時間で_古い物が左_新しい物が右() {
        let plan = Plan::of(&flowing(), 800.0, 600.0);
        let x = |mark: Mark| plan.dots.iter().find(|d| d.mark == mark).unwrap().x;
        // いちばん古い版が左の端、いちばん新しい提案が右の端。
        assert_eq!(x(Mark::Step(0)), MARGIN + PAD);
        assert_eq!(x(Mark::Pending(1)), 800.0 - MARGIN - PAD);
        // 同じ時刻の版は、同じ横の位置。
        assert_eq!(x(Mark::Step(1)), x(Mark::Step(2)));
        assert_eq!(x(Mark::Step(1)), x(Mark::Step(3)));
        assert!(x(Mark::Step(0)) < x(Mark::Step(1)));
        assert!(x(Mark::Step(1)) < x(Mark::Pending(0)));
        assert!(x(Mark::Pending(0)) < x(Mark::Pending(1)));
        // 10 日の幅を、日付の目盛り 5 つに分ける。
        assert!(!plan.fine);
        assert_eq!(plan.ticks.len(), 5);
        assert_eq!(stamp(plan.ticks[0].at, plan.fine), "2026-12-20");
        assert_eq!(stamp(plan.ticks[4].at, plan.fine), "2026-12-30");
    }

    #[test]
    fn 用語は行を持ち_用語の無い提案は帯のいちばん下の行に置く() {
        let plan = Plan::of(&flowing(), 800.0, 600.0);
        let y = |mark: Mark| plan.dots.iter().find(|d| d.mark == mark).unwrap().y;
        // 同じ用語の版は同じ行。用語は、並びの順に上から。
        assert_eq!(y(Mark::Step(0)), y(Mark::Step(1)));
        assert!(y(Mark::Step(1)) < y(Mark::Step(2)));
        assert!(y(Mark::Step(2)) < y(Mark::Step(3)));
        // 用語への提案は、その用語の行。新しい用語の提案は、その下の行。
        assert_eq!(y(Mark::Pending(0)), y(Mark::Step(3)));
        assert!(y(Mark::Pending(1)) > y(Mark::Step(3)));
        // 用語の行の線は、初めの点から終わりの点まで（提案も含む）。
        let trail = plan.trails[2];
        assert_eq!(trail.term, 2);
        assert!(trail.from < trail.to);
        assert_eq!(plan.trails[1].from, plan.trails[1].to);
    }

    #[test]
    fn 点の近くを押すと_その用語を返す() {
        let plan = Plan::of(&flowing(), 800.0, 600.0);
        let old = plan.dots[0];
        assert_eq!(plan.hit(old.x + 3.0, old.y - 3.0), Some(0));
        assert_eq!(plan.hit(old.x + REACH + 1.0, old.y), None);
        // 用語の無い提案の点は、用語を返さない。
        let new = plan.dots[5];
        assert_eq!(new.term, None);
        assert_eq!(plan.hit(new.x, new.y), None);
    }

    #[test]
    fn 全てが同じ時刻なら_真ん中に置き_目盛りは_1_つ() {
        let mut sheet = flowing();
        sheet.steps.remove(0);
        sheet.pending.clear();
        let plan = Plan::of(&sheet, 800.0, 600.0);
        assert!(plan.dots.iter().all(|d| d.x == 400.0));
        assert_eq!(plan.ticks.len(), 1);
        assert!(plan.fine);
        assert_eq!(stamp(plan.ticks[0].at, plan.fine), "12-26 00:00");
    }

    #[test]
    fn 用語も提案も無ければ_何も置かない_狭い枠でも壊れない() {
        assert_eq!(Plan::of(&Sheet::default(), 800.0, 600.0), Plan::default());
        let plan = Plan::of(&flowing(), 10.0, 10.0);
        assert_eq!(plan.dots.len(), 6);
        assert!(plan.dots.iter().all(|d| d.x.is_finite() && d.y.is_finite()));
        // 用語の在る答えに、答えに無い番号の版が混じっても、捨てる。
        let mut sheet = flowing();
        sheet.steps[0].term = 99;
        assert_eq!(Plan::of(&sheet, 800.0, 600.0).dots.len(), 5);
    }

    #[test]
    fn 時刻の字は_utc() {
        assert_eq!(stamp(BASE, false), "2026-12-26");
        assert_eq!(stamp(BASE + 34_200_000, true), "12-26 09:30");
        assert_eq!(when(BASE + 34_200_000), "2026-12-26 09:30 UTC");
        assert_eq!(stamp(0, false), "1970-01-01");
        // うるう年の 2 月の終わりと、年の変わり目。
        assert_eq!(stamp(1_709_164_800_000, false), "2024-02-29");
        assert_eq!(stamp(1_798_761_599_000, true), "12-31 23:59");
        assert_eq!(stamp(1_798_761_600_000, false), "2027-01-01");
    }
}
