//! 流れの割り付け: 横を時間にして、バージョンの上がりと承認待ちの提案を置く。ブラウザには触れない（native で試験する）。
//!
//! - 用語集 1 つが帯 1 本（用語か、承認待ちの提案の在る用語集だけ。名の順に上から）。帯の中に、用語 1 つが行 1 本（名の順に上から）。
//!   今の用語に無い用語への提案（新しく作る提案）と、用語集への提案は、帯のいちばん下の行に置く。
//! - 横は時間（UTC）の順。答え（[`Sheet`]）の中の、いちばん古い時刻を左の端、いちばん新しい時刻を右の端にする
//!   （全てが同じ時刻なら、真ん中に寄せる）。今の時刻は使わない（同じ答えと同じ大きさなら、同じ形）。
//! - 点どうしの横の間は、時刻の差に合わせる。ただし、点が重ならないように、隣の点との間を [`MIN_GAP`] より狭くしない
//!   （その分、空いた時間を詰める。[`spread`]）。同じ時刻（秒まで同じ）の点は、行の順（上から）に右へずらして並べ、
//!   その下に「この幅は同じ時刻」の線（[`Span`]）を引く。目盛りは、時刻ごとに 1 つ（字が重なる所と、字が前と同じ所は間引く）。
//! - 点は、バージョン 1 つ（[`Mark::Step`]）か、承認待ちの提案 1 つ（[`Mark::Pending`]）。
//! - 行の高さは [`ROW`] より低くしない。帯が枠の高さに入りきらなければ、割り付けは枠より縦に長くなり（[`Plan::tall`]）、
//!   画面が縦に送る。送った分だけ上へずらして、枠に入る所だけを残すのが [`Plan::scrolled`]。時刻の目盛りは、送っても枠の下の端に在る。
use glossary_view_core::sheet::Sheet;

use crate::map::{Rect, TITLE};

/// canvas の縁と帯の間の余白（CSS の px）。
const MARGIN: f32 = 16.0;

/// 帯どうしの間（px）。
const GAP: f32 = 10.0;

/// 下に取る、時刻の目盛りの高さ（px）。
pub const AXIS: f32 = 26.0;

/// 用語 1 つの行の高さの下の限り（px。隣の行の点と見分けられる高さ）。
pub const ROW: f32 = 18.0;

/// 帯の左右の端と、時間の端の間（px。端の点が帯からはみ出さないように）。
const PAD: f32 = 22.0;

/// 点を押せる近さ（px）。
const REACH: f32 = 12.0;

/// 隣の点との横の間の下の限り（px。点の光の芯が重ならない間）。点が多くて幅に入らなければ、幅を点の数で割った間にする。
pub const MIN_GAP: f32 = 10.0;

/// 目盛りの字どうしの間の下の限り（px）。これより近い目盛りは間引く。
const TICK_GAP: f32 = 110.0;

/// 目盛りの字の細かさ（答えの中の時刻の幅で決める）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grain {
    /// 2 日以上: `2026-12-26`。
    #[default]
    Day,
    /// 1 時間以上: `12-26 09:30`。
    Minute,
    /// 1 時間より短い: `09:30:05`（日付は書かない。字が長いと、端の目盛りが枠からはみ出す）。
    Second,
}

/// 点の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// バージョン 1 つ（答えの `steps` の中の番号）。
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
    /// 点（バージョンを先に、答えの並びの順。承認待ちの提案を後に）。
    pub dots: Vec<Dot>,
    /// 目盛り（左から）。時刻が 1 つも無ければ空。
    pub ticks: Vec<Tick>,
    /// 同じ時刻の点が 2 つ以上並ぶ所（左から）。
    pub spans: Vec<Span>,
    /// 目盛りの字を置く高さ（px。縦に送っても変わらない）。
    pub axis: f32,
    /// 割り付けの縦の長さ（px）。枠の高さより大きければ、その差だけ縦に送れる。
    pub tall: f32,
    /// 帯を描く所の下の端（px）。縦に送った時、これより下の帯と点は描かない（下は目盛りの所）。
    pub floor: f32,
    /// 目盛りの字の細かさ。
    pub grain: Grain,
}

/// 同じ時刻の点が並ぶ所（点は、行の順に右へずらしてある）。帯の下に、この幅の線を引く。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub from: f32,
    pub to: f32,
    pub y: f32,
}

/// 点の横の場所（0 から `width` まで）を決める。`times` は、古い順に並べた点の時刻。
///
/// 隣の点との間は、時刻の差に合わせる。ただし `floor` より狭い間は `floor` に広げ、その分を、広い間から同じ割合で詰める
/// （詰めた間が `floor` を下回れば、それも `floor` にして、やり直す）。全ての間が `floor` になって幅が余れば、真ん中に寄せる。
pub fn spread(times: &[i64], width: f32, floor: f32) -> Vec<f32> {
    let Some((first, last)) = times.first().zip(times.last()) else {
        return Vec::new();
    };
    let between = times.len() - 1;
    if between == 0 {
        return vec![width / 2.0];
    }
    let floor = floor.min(width / between as f32).max(0.0);
    let whole = (last - first).max(1) as f64;
    let linear: Vec<f32> = times
        .windows(2)
        .map(|pair| ((pair[1] - pair[0]) as f64 / whole * f64::from(width)) as f32)
        .collect();
    // 下の限りに合わせた間（`true`）と、残りの幅を時刻の差の割合で分ける間。
    let mut pinned = vec![false; between];
    let mut scale = 1.0_f32;
    loop {
        let fixed = pinned.iter().filter(|p| **p).count() as f32 * floor;
        let free: f32 = linear
            .iter()
            .zip(&pinned)
            .filter(|(_, p)| !**p)
            .map(|(gap, _)| *gap)
            .sum();
        scale = if free > 0.0 {
            ((width - fixed) / free).max(0.0)
        } else {
            scale
        };
        let mut changed = false;
        for (gap, pin) in linear.iter().zip(pinned.iter_mut()) {
            if !*pin && gap * scale < floor {
                *pin = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let gaps: Vec<f32> = linear
        .iter()
        .zip(&pinned)
        .map(|(gap, pin)| if *pin { floor } else { gap * scale })
        .collect();
    let total: f32 = gaps.iter().sum();
    let mut x = ((width - total) / 2.0).max(0.0);
    let mut out = Vec::with_capacity(times.len());
    out.push(x);
    for gap in gaps {
        x += gap;
        out.push(x);
    }
    out
}

/// 帯・バージョン・承認待ちの提案の数。canvas の大きさに依らない。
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
        let (left, right) = (MARGIN + PAD, (width - MARGIN - PAD).max(MARGIN + PAD));
        // 帯: 行の数に合わせて高さを分ける。
        let count =
            |(_, terms, extra): &(usize, Vec<usize>, bool)| terms.len() + usize::from(*extra);
        let total: usize = rows.iter().map(count).sum();
        let room = (height - 2.0 * MARGIN - AXIS).max(0.0);
        let gaps = GAP * (rows.len() - 1) as f32;
        let titles = TITLE * rows.len() as f32;
        // 行の高さは、枠に収まる高さ。ただし [`ROW`] より低くしない（その時は、枠より縦に長くなる）。
        let each = ((room - gaps - titles) / total.max(1) as f32).max(ROW);
        let mut plan = Self {
            axis: MARGIN + room + 6.0,
            floor: MARGIN + room,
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
        plan.tall = height.max(y - GAP + MARGIN + AXIS);
        let glossary_of = |term: usize| sheet.terms[term].glossary as usize;
        // 点: バージョン。
        for (n, step) in sheet.steps.iter().enumerate() {
            let term = step.term as usize;
            if term >= sheet.terms.len() {
                continue;
            }
            plan.dots.push(Dot {
                mark: Mark::Step(n),
                term: Some(term),
                glossary: glossary_of(term),
                x: 0.0,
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
                x: 0.0,
                y,
            });
        }
        // 点の横の場所: 古い順（同じ時刻は、行の順に上から）に並べて、間を決める。
        // 「同じ時刻」は、秒まで同じ物（目盛りの字は、細かくても秒まで）。
        let at = |dot: &Dot| match dot.mark {
            Mark::Step(n) => sheet.steps[n].at,
            Mark::Pending(n) => sheet.pending[n].at,
        };
        let mut order: Vec<usize> = (0..plan.dots.len()).collect();
        order.sort_by(|a, b| {
            let (a, b) = (&plan.dots[*a], &plan.dots[*b]);
            second(at(a))
                .cmp(&second(at(b)))
                .then(a.y.total_cmp(&b.y))
                .then(at(a).cmp(&at(b)))
        });
        let times: Vec<i64> = order
            .iter()
            .map(|n| second(at(&plan.dots[*n])) * 1000)
            .collect();
        let xs = spread(&times, right - left, MIN_GAP);
        for (n, x) in order.iter().zip(&xs) {
            plan.dots[*n].x = left + x;
        }
        // 目盛りと、同じ時刻の点が並ぶ所の線。時刻ごとに、その時刻の点の真ん中に置く。
        plan.grain = match times.first().zip(times.last()) {
            Some((first, last)) if last - first >= 2 * 86_400_000 => Grain::Day,
            Some((first, last)) if last - first >= 3_600_000 => Grain::Minute,
            _ => Grain::Second,
        };
        let mut from = 0;
        while from < times.len() {
            let until = from
                + times[from..]
                    .iter()
                    .take_while(|t| **t == times[from])
                    .count();
            let (a, b) = (left + xs[from], left + xs[until - 1]);
            plan.ticks.push(Tick {
                x: (a + b) / 2.0,
                at: times[from],
            });
            if until - from > 1 {
                plan.spans.push(Span {
                    from: a,
                    to: b,
                    y: plan.axis - 3.0,
                });
            }
            from = until;
        }
        plan.ticks = thin(&plan.ticks, plan.grain);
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
        plan
    }

    /// 縦に `scroll`（px）送った時に、枠に見える形。帯・行の線・点を上へずらし、枠の上と [`Plan::floor`] の下に出た物を外す
    /// （帯は、見える所だけに切る。帯の名は、切った帯の頭に出る）。目盛りと、同じ時刻の線は動かない。
    pub fn scrolled(&self, scroll: f32) -> Self {
        let seen = |y: f32| (0.0..=self.floor).contains(&(y - scroll));
        let lanes = self.lanes.iter().filter_map(|lane| {
            let top = (lane.rect.y - scroll).max(0.0);
            let bottom = (lane.rect.y + lane.rect.h - scroll).min(self.floor);
            (bottom > top).then_some(Lane {
                rect: Rect {
                    y: top,
                    h: bottom - top,
                    ..lane.rect
                },
                ..*lane
            })
        });
        let trails = self.trails.iter().filter(|t| seen(t.y)).map(|t| Trail {
            y: t.y - scroll,
            ..*t
        });
        let dots = self.dots.iter().filter(|d| seen(d.y)).map(|d| Dot {
            y: d.y - scroll,
            ..*d
        });
        Self {
            lanes: lanes.collect(),
            trails: trails.collect(),
            dots: dots.collect(),
            ticks: self.ticks.clone(),
            spans: self.spans.clone(),
            axis: self.axis,
            tall: self.tall,
            floor: self.floor,
            grain: self.grain,
        }
    }

    /// 縦に送れる長さ（px）。枠の高さ `height` に収まっていれば 0。
    pub fn reach(&self, height: f32) -> f32 {
        (self.tall - height).max(0.0)
    }

    /// 用語 `term` の行が枠に見えるようにする、縦の送り（px）。今の送り `scroll` で見えていれば、そのまま返す。
    /// 見えていなければ、行が帯を描く所の真ん中に来る送り（送れる範囲 0〜`reach` の内）。行の無い用語なら、そのまま。
    pub fn reveal(&self, term: usize, scroll: f32, reach: f32) -> f32 {
        let Some(y) = self.dots.iter().find(|d| d.term == Some(term)).map(|d| d.y) else {
            return scroll;
        };
        let at = y - scroll;
        if (TITLE..=self.floor - ROW / 2.0).contains(&at) {
            scroll
        } else {
            (y - self.floor / 2.0).clamp(0.0, reach.max(0.0))
        }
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

/// 時刻（UNIX のミリ秒）を、秒の単位にした値。
fn second(at: i64) -> i64 {
    at.div_euclid(1000)
}

/// 字が重なる目盛りと、字が前と同じ目盛りを間引く。左から、前に残した目盛りと [`TICK_GAP`] より離れ、字が違う物を残す。
/// 右の端の目盛りは、字が前と違えば必ず残す（近すぎる手前の目盛りを外す）。
fn thin(ticks: &[Tick], grain: Grain) -> Vec<Tick> {
    let same = |a: &Tick, b: &Tick| stamp(a.at, grain) == stamp(b.at, grain);
    let mut kept: Vec<Tick> = Vec::new();
    for tick in ticks {
        if kept
            .last()
            .is_none_or(|last| tick.x - last.x >= TICK_GAP && !same(tick, last))
        {
            kept.push(*tick);
        }
    }
    if let Some(last) = ticks.last()
        && kept.last().is_some_and(|k| !same(k, last))
    {
        while kept.last().is_some_and(|k| last.x - k.x < TICK_GAP) {
            kept.pop();
        }
        kept.push(*last);
    }
    kept
}

/// 時刻（UNIX のミリ秒）の字（UTC）。細かさ（[`Grain`]）で、`2026-12-26`・`12-26 09:30`・`09:30:05`。
pub fn stamp(at: i64, grain: Grain) -> String {
    let seconds = at.div_euclid(1000);
    let (year, month, day) = civil(seconds.div_euclid(86_400));
    let of_day = seconds.rem_euclid(86_400);
    let (hour, minute, second) = (of_day / 3600, of_day % 3600 / 60, of_day % 60);
    match grain {
        Grain::Day => format!("{year:04}-{month:02}-{day:02}"),
        Grain::Minute => format!("{month:02}-{day:02} {hour:02}:{minute:02}"),
        Grain::Second => format!("{hour:02}:{minute:02}:{second:02}"),
    }
}

/// 時刻（UNIX のミリ秒）の字（UTC。`2026-12-26 09:30 UTC`）。
pub fn when(at: i64) -> String {
    format!(
        "{} {} UTC",
        stamp(at, Grain::Day),
        &stamp(at, Grain::Minute)[6..]
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use glossary_view_core::sheet::{Pending, Step};

    use super::*;
    use crate::state::tests::sheet;

    /// 2026-12-26T00:00:00Z。
    pub(crate) const BASE: i64 = 1_798_243_200_000;
    pub(crate) const DAY: i64 = 86_400_000;

    /// 作り物の答え（`state` の試験の物）に、バージョン 4 つと、承認待ちの提案 2 つを足した物。
    /// 用語 0 はバージョン 2 つ（6 日前と今）、用語 1・2 はバージョン 1 つ。提案は、用語 2 への直しと、新しい用語。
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
    fn 帯は用語の在る用語集だけで_点はバージョンと提案の数だけ在る() {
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

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn 横は時間の順で_古い物が左_新しい物が右() {
        let plan = Plan::of(&flowing(), 800.0, 600.0);
        let x = |mark: Mark| plan.dots.iter().find(|d| d.mark == mark).unwrap().x;
        // いちばん古いバージョンが左の端、いちばん新しい提案が右の端。
        assert!(near(x(Mark::Step(0)), MARGIN + PAD));
        assert!(near(x(Mark::Pending(1)), 800.0 - MARGIN - PAD));
        assert!(x(Mark::Step(0)) < x(Mark::Step(1)));
        assert!(x(Mark::Step(3)) < x(Mark::Pending(0)));
        assert!(x(Mark::Pending(0)) < x(Mark::Pending(1)));
        // 同じ時刻のバージョン 3 つは、重ねずに、行の順（上から）に右へずらす。
        assert!(near(x(Mark::Step(2)) - x(Mark::Step(1)), MIN_GAP));
        assert!(near(x(Mark::Step(3)) - x(Mark::Step(2)), MIN_GAP));
        // その下に「この幅は同じ時刻」の線が 1 本（初めの点から終わりの点まで）。
        assert_eq!(plan.spans.len(), 1);
        assert!(near(plan.spans[0].from, x(Mark::Step(1))));
        assert!(near(plan.spans[0].to, x(Mark::Step(3))));
        // 間は時刻の差に合わせる: 6 日の間は、2 日の間のおよそ 3 倍。
        let (long, short) = (
            x(Mark::Step(1)) - x(Mark::Step(0)),
            x(Mark::Pending(1)) - x(Mark::Pending(0)),
        );
        assert!((long / short - 3.0).abs() < 0.01, "{long} {short}");
        // 目盛りは時刻ごとに 1 つ（10 日の幅なので、日付）。同じ時刻の点の目盛りは、その真ん中。
        assert_eq!(plan.grain, Grain::Day);
        let labels: Vec<String> = plan.ticks.iter().map(|t| stamp(t.at, plan.grain)).collect();
        assert_eq!(
            labels,
            ["2026-12-20", "2026-12-26", "2026-12-28", "2026-12-30"]
        );
        assert!(near(plan.ticks[1].x, x(Mark::Step(2))));
    }

    #[test]
    fn 点の間は_時刻の差に合わせ_狭い所だけ下の限りまで広げる() {
        // 間が広ければ、時刻の差のまま。
        assert_eq!(spread(&[0, 50, 100], 200.0, 10.0), [0.0, 100.0, 200.0]);
        // 同じ時刻と、近い時刻は、下の限りまで広げる。その分、広い間を詰める（端は動かない）。
        let xs = spread(&[0, 0, 1, 1000], 300.0, 10.0);
        assert!(near(xs[0], 0.0) && near(xs[1], 10.0) && near(xs[2], 20.0) && near(xs[3], 300.0));
        // 詰めた間が下の限りを下回れば、それも下の限りにする。
        let xs = spread(&[0, 0, 0, 0, 40, 1000], 100.0, 10.0);
        assert!(xs.windows(2).all(|p| p[1] - p[0] > 9.99), "{xs:?}");
        assert!(near(xs[5], 100.0));
        // 点が多くて幅に入らなければ、幅を等しく分ける。
        assert_eq!(
            spread(&[0, 0, 0, 0, 0], 20.0, 10.0),
            [0.0, 5.0, 10.0, 15.0, 20.0]
        );
        // 全てが同じ時刻で幅が余れば、真ん中に寄せる。1 つだけなら、真ん中。
        assert_eq!(spread(&[7, 7, 7], 100.0, 10.0), [40.0, 50.0, 60.0]);
        assert_eq!(spread(&[7], 100.0, 10.0), [50.0]);
        assert!(spread(&[], 100.0, 10.0).is_empty());
        assert_eq!(spread(&[1, 2], 0.0, 10.0), [0.0, 0.0]);
    }

    #[test]
    fn 字が重なる目盛りと_字が同じ目盛りは間引き_右の端は残す() {
        // 時刻は、場所 1px が 1 秒。
        let tick = |x: f32| Tick {
            x,
            at: x as i64 * 1000,
        };
        let xs = |ticks: &[Tick]| -> Vec<f32> { ticks.iter().map(|t| t.x).collect() };
        let all = [0.0, 50.0, 120.0, 200.0, 300.0, 380.0].map(tick);
        // 0 の次は 120、その次は 300。380 は 300 に近いので、300 を外して 380 を残す。
        assert_eq!(xs(&thin(&all, Grain::Second)), [0.0, 120.0, 380.0]);
        assert_eq!(xs(&thin(&[0.0, 50.0].map(tick), Grain::Second)), [50.0]);
        assert_eq!(xs(&thin(&[5.0].map(tick), Grain::Second)), [5.0]);
        assert!(thin(&[], Grain::Second).is_empty());
        // 字が同じ（分まで書く時の、同じ分の中）目盛りは、離れていても 1 つだけ残す（初めの物）。
        assert_eq!(xs(&thin(&[0.0, 30.0].map(tick), Grain::Minute)), [0.0]);
        let far = [
            tick(0.0),
            Tick {
                x: 400.0,
                at: 30_000,
            },
            Tick {
                x: 800.0,
                at: 60_000,
            },
        ];
        assert_eq!(xs(&thin(&far, Grain::Minute)), [0.0, 800.0]);
    }

    #[test]
    fn 秒まで同じ時刻は_同じ時刻として並べる() {
        let mut sheet = flowing();
        sheet.pending.clear();
        // 用語 0・1・2 のバージョンが、同じ秒の中で、行の順と逆の順に上がった。
        sheet.steps[1].at = BASE + 900;
        sheet.steps[2].at = BASE + 500;
        sheet.steps[3].at = BASE + 100;
        let plan = Plan::of(&sheet, 800.0, 600.0);
        let x = |mark: Mark| plan.dots.iter().find(|d| d.mark == mark).unwrap().x;
        assert!(x(Mark::Step(1)) < x(Mark::Step(2)) && x(Mark::Step(2)) < x(Mark::Step(3)));
        assert_eq!((plan.spans.len(), plan.ticks.len()), (1, 2));
        assert_eq!(plan.ticks[1].at, BASE);
    }

    #[test]
    fn 用語は行を持ち_用語の無い提案は帯のいちばん下の行に置く() {
        let plan = Plan::of(&flowing(), 800.0, 600.0);
        let y = |mark: Mark| plan.dots.iter().find(|d| d.mark == mark).unwrap().y;
        // 同じ用語のバージョンは同じ行。用語は、並びの順に上から。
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
    fn 全てが同じ時刻なら_真ん中に寄せて並べ_目盛りは_1_つ() {
        let mut sheet = flowing();
        sheet.steps.remove(0);
        sheet.pending.clear();
        let plan = Plan::of(&sheet, 800.0, 600.0);
        let xs: Vec<f32> = plan.dots.iter().map(|d| d.x).collect();
        assert_eq!(xs, [390.0, 400.0, 410.0]);
        assert_eq!((plan.ticks.len(), plan.spans.len()), (1, 1));
        assert_eq!(plan.ticks[0].x, 400.0);
        assert_eq!(plan.grain, Grain::Second);
        assert_eq!(stamp(plan.ticks[0].at, plan.grain), "00:00:00");
    }

    /// 用語 0 と同じ用語集に、用語を 40 足した答え（バージョンは 1 つずつ。帯 1 本に、行が 43 と、用語の無い提案の行 1 つ）。
    fn crowded() -> Sheet {
        let mut sheet = flowing();
        for n in 0..40_u32 {
            let mut term = sheet.terms[0].clone();
            term.fqn = format!("example.more-{n:02}");
            sheet.terms.push(term);
            let mut step = sheet.steps[1].clone();
            step.term = 3 + n;
            sheet.steps.push(step);
        }
        sheet
    }

    #[test]
    fn 枠に収まる時は_縦に送れず_送らない形は_元と同じ() {
        let plan = Plan::of(&flowing(), 800.0, 600.0);
        assert_eq!((plan.tall, plan.reach(600.0)), (600.0, 0.0));
        assert_eq!(plan.floor, 600.0 - MARGIN - AXIS);
        assert_eq!(plan.scrolled(0.0), plan);
        assert_eq!(plan.reveal(2, 0.0, 0.0), 0.0);
    }

    #[test]
    fn 行が多ければ_行の高さを保って_枠より縦に長くなる() {
        let plan = Plan::of(&crowded(), 800.0, 300.0);
        // 行 44 本が ROW ずつ。上と下の余白・帯の名・目盛りの高さを足した長さ。
        let lane = TITLE + 44.0 * ROW;
        assert_eq!(plan.lanes[0].rect.h, lane);
        assert_eq!(plan.tall, MARGIN + lane + MARGIN + AXIS);
        assert_eq!(plan.reach(300.0), plan.tall - 300.0);
        // 隣の行との間は ROW。
        let y = |term: usize| plan.dots.iter().find(|d| d.term == Some(term)).unwrap().y;
        assert_eq!(y(1) - y(0), ROW);
        // 目盛りと、同じ時刻の線は、枠の下の端に在る（縦の長さに依らない）。
        assert_eq!(plan.axis, 300.0 - MARGIN - AXIS + 6.0);
        assert!(plan.spans.iter().all(|s| s.y < 300.0));
    }

    #[test]
    fn 縦に送ると_上へずれて_枠に入る所だけが残る() {
        let plan = Plan::of(&crowded(), 800.0, 300.0);
        let reach = plan.reach(300.0);
        // 送る前: 帯は、目盛りの所の手前（floor）で切れる。点も、そこまで。
        let top = plan.scrolled(0.0);
        assert_eq!(top.lanes[0].rect.y, MARGIN);
        assert_eq!(top.lanes[0].rect.y + top.lanes[0].rect.h, plan.floor);
        assert!(top.dots.len() < plan.dots.len());
        assert!(top.dots.iter().all(|d| d.y <= plan.floor));
        assert!(top.trails.iter().all(|t| t.y <= plan.floor));
        // いちばん下まで送る: 帯の下の端が floor に来て、頭は枠の上の端で切れる（帯の名は、そこに出る）。
        let end = plan.scrolled(reach);
        assert_eq!(end.lanes[0].rect.y, 0.0);
        assert_eq!(end.lanes[0].rect.y + end.lanes[0].rect.h, plan.floor);
        assert!(end.dots.iter().all(|d| (0.0..=plan.floor).contains(&d.y)));
        // 用語の無い提案の行（帯のいちばん下）は、下まで送ると見える。送る前は見えない。
        let waiting = |p: &Plan| p.dots.iter().any(|d| d.mark == Mark::Pending(1));
        assert!(waiting(&end) && !waiting(&top));
        // 目盛りと線は、送っても同じ。
        assert_eq!(
            (&end.ticks, &end.spans, end.axis),
            (&plan.ticks, &plan.spans, plan.axis)
        );
        // 送った形でも、点の近くを押せば、その用語。
        let last = end.dots.iter().rfind(|d| d.term.is_some()).unwrap();
        assert_eq!(end.hit(last.x, last.y), last.term);
    }

    #[test]
    fn 選んだ用語の行が見えなければ_見える所へ送る() {
        let plan = Plan::of(&crowded(), 800.0, 300.0);
        let reach = plan.reach(300.0);
        let seen = |term: usize, scroll: f32| {
            plan.scrolled(scroll)
                .dots
                .iter()
                .any(|d| d.term == Some(term))
        };
        // 見えている行は、送らない。
        assert!(seen(0, 0.0));
        assert_eq!(plan.reveal(0, 0.0, reach), 0.0);
        // 下の行（足した用語の終わり）は、送ると見える。送った所でもう 1 度聞いても、動かない。
        let last = 42;
        assert!(!seen(last, 0.0));
        let to = plan.reveal(last, 0.0, reach);
        assert!(to > 0.0 && to <= reach && seen(last, to));
        assert_eq!(plan.reveal(last, to, reach), to);
        // 下へ送った後に上の行を選ぶと、戻る。
        assert!(!seen(0, reach));
        assert!(seen(0, plan.reveal(0, reach, reach)));
        // 行の無い用語（答えに無い番号）は、そのまま。
        assert_eq!(plan.reveal(999, 7.0, reach), 7.0);
    }

    #[test]
    fn 用語も提案も無ければ_何も置かない_狭い枠でも壊れない() {
        assert_eq!(Plan::of(&Sheet::default(), 800.0, 600.0), Plan::default());
        let plan = Plan::of(&flowing(), 10.0, 10.0);
        assert_eq!(plan.dots.len(), 6);
        assert!(plan.dots.iter().all(|d| d.x.is_finite() && d.y.is_finite()));
        // 用語の在る答えに、答えに無い番号のバージョンが混じっても、捨てる。
        let mut sheet = flowing();
        sheet.steps[0].term = 99;
        assert_eq!(Plan::of(&sheet, 800.0, 600.0).dots.len(), 5);
    }

    #[test]
    fn 時刻の字は_utc() {
        assert_eq!(stamp(BASE, Grain::Day), "2026-12-26");
        assert_eq!(stamp(BASE + 34_200_000, Grain::Minute), "12-26 09:30");
        assert_eq!(stamp(BASE + 34_205_999, Grain::Second), "09:30:05");
        assert_eq!(when(BASE + 34_200_000), "2026-12-26 09:30 UTC");
        assert_eq!(stamp(0, Grain::Day), "1970-01-01");
        // うるう年の 2 月の終わりと、年の変わり目。
        assert_eq!(stamp(1_709_164_800_000, Grain::Day), "2024-02-29");
        assert_eq!(stamp(1_798_761_599_000, Grain::Minute), "12-31 23:59");
        assert_eq!(stamp(1_798_761_600_000, Grain::Day), "2027-01-01");
    }
}
