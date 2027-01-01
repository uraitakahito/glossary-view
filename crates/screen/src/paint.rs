//! GPU で描く物の一覧。絵は、光る四角（[`Quad`]）を足し算で重ねて作る。ブラウザには触れない（native で試験する）。
//!
//! 位置は canvas の CSS の px（左上が原点、下へ y が増える）。頂点の並びは [`FLOATS`]（`glow.vert` の location の順）。
//!
//! 星図（[`stars`]）: 用語 1 つを丸い光（星）1 つ、結びを細い帯（線）1 本にする。色は用語集ごと。指される数の多い星ほど
//! 大きく明るい。星を選ぶと、その星と、結ばれた星と線を明るくし、ほかを暗くする。絵は動かさない（変わった時だけ描く）。
use crate::stars::Chart;

/// 頂点 1 つの数の数: 位置 2・四角の中の位置 2・色 4・形と明滅 2。
pub const FLOATS: usize = 10;

/// 地の色（暗い青）。
pub const NIGHT: [f32; 3] = [0.035, 0.045, 0.075];

/// 色（RGBA）。
pub type Color = [f32; 4];

/// 用語集の色（用語集の並びの順に、繰り返して使う）。
pub const HUES: [Color; 6] = [
    [0.25, 0.85, 0.80, 1.0],
    [1.0, 0.72, 0.30, 1.0],
    [0.45, 0.75, 1.0, 1.0],
    [0.95, 0.45, 0.70, 1.0],
    [0.60, 0.90, 0.40, 1.0],
    [0.75, 0.60, 1.0, 1.0],
];

/// 四角の中の光り方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 帯: 太さの向きの真ん中ほど明るい。
    Bar,
    /// 丸い光: 真ん中ほど明るい。
    Orb,
}

/// 光る四角 1 つ（真ん中と、半分の幅・高さ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub x: f32,
    pub y: f32,
    pub half_w: f32,
    pub half_h: f32,
    /// 回す角（ラジアン。横の向きから、時計まわり）。
    pub turn: f32,
    pub color: Color,
    pub shape: Shape,
    /// ゆっくり明滅させる（星図は使わない）。
    pub pulse: bool,
}

/// 四角の並びを、頂点の数の並びにする（四角 1 つが三角 2 つ・頂点 6 つ）。
pub fn floats(quads: &[Quad]) -> Vec<f32> {
    const CORNERS: [(f32, f32); 6] = [
        (-1.0, -1.0),
        (1.0, -1.0),
        (1.0, 1.0),
        (-1.0, -1.0),
        (1.0, 1.0),
        (-1.0, 1.0),
    ];
    let mut out = Vec::with_capacity(quads.len() * 6 * FLOATS);
    for q in quads {
        let shape = match q.shape {
            Shape::Bar => 0.0,
            Shape::Orb => 1.0,
        };
        let (sin, cos) = q.turn.sin_cos();
        for (u, v) in CORNERS {
            let (dx, dy) = (u * q.half_w, v * q.half_h);
            out.extend([q.x + dx * cos - dy * sin, q.y + dx * sin + dy * cos, u, v]);
            out.extend(q.color);
            out.extend([shape, f32::from(u8::from(q.pulse))]);
        }
    }
    out
}

/// 選んだ星に重ねる光の色。
const PICKED: Color = [1.0, 1.0, 1.0, 0.55];

/// 色の濃さを替える。
fn dim(color: Color, alpha: f32) -> Color {
    [color[0], color[1], color[2], alpha]
}

/// 星図。`width`・`height` は canvas の CSS の大きさ。`picked` は選んだ星、`hover` は pointer の下の星。
/// 線を先に、星を後に並べる（足し算で重ねるので、順は見た目を変えない。数えやすい順にしてある）。
pub fn stars(
    chart: &Chart,
    picked: Option<usize>,
    hover: Option<usize>,
    width: f32,
    height: f32,
) -> Vec<Quad> {
    let place = |n: usize| chart.place(n, width, height);
    let hue = |n: usize| HUES[chart.stars[n].glossary % HUES.len()];
    let mut quads = Vec::with_capacity(chart.lines.len() + chart.stars.len() + 1);
    for [a, b] in &chart.lines {
        let ((ax, ay), (bx, by)) = (place(*a), place(*b));
        let (dx, dy) = (bx - ax, by - ay);
        // 選んだ星につながる線だけを明るくする。
        let (alpha, half_h) = match picked {
            None => (0.30, 1.5),
            Some(n) if n == *a || n == *b => (0.85, 2.5),
            Some(_) => (0.10, 1.5),
        };
        quads.push(Quad {
            x: (ax + bx) / 2.0,
            y: (ay + by) / 2.0,
            half_w: dx.hypot(dy) / 2.0,
            half_h,
            turn: dy.atan2(dx),
            color: dim(hue(*a), alpha),
            shape: Shape::Bar,
            pulse: false,
        });
    }
    for n in 0..chart.stars.len() {
        let (x, y) = place(n);
        // 指される数の多い星ほど明るい。
        let bright = (0.55 + 0.09 * chart.stars[n].pointed as f32).min(1.0);
        let (alpha, grow) = match picked {
            None => (bright, 1.0),
            Some(p) if p == n => (1.0, 1.35),
            Some(p) if chart.tied(p, n) => (1.0, 1.0),
            Some(_) => (bright * 0.35, 1.0),
        };
        let grow = if hover == Some(n) { grow * 1.2 } else { grow };
        let half = chart.glow(n) * grow;
        quads.push(Quad {
            x,
            y,
            half_w: half,
            half_h: half,
            turn: 0.0,
            color: dim(hue(n), alpha),
            shape: Shape::Orb,
            pulse: false,
        });
        if picked == Some(n) {
            quads.push(Quad {
                x,
                y,
                half_w: half * 1.6,
                half_h: half * 1.6,
                turn: 0.0,
                color: PICKED,
                shape: Shape::Orb,
                pulse: false,
            });
        }
    }
    quads
}

#[cfg(test)]
mod tests {
    use glossary_view_core::sheet::Sheet;

    use super::*;
    use crate::state::tests::sheet;

    #[test]
    fn 四角_1_つは_頂点_6_つ() {
        let quad = Quad {
            x: 10.0,
            y: 20.0,
            half_w: 2.0,
            half_h: 3.0,
            turn: 0.0,
            color: [0.1, 0.2, 0.3, 0.4],
            shape: Shape::Orb,
            pulse: true,
        };
        let out = floats(&[quad]);
        assert_eq!(out.len(), 6 * FLOATS);
        // 初めの頂点は左上。
        assert_eq!(
            &out[..FLOATS],
            [8.0, 17.0, -1.0, -1.0, 0.1, 0.2, 0.3, 0.4, 1.0, 1.0]
        );
        // 3 つ目は右下。
        assert_eq!(&out[2 * FLOATS..2 * FLOATS + 4], [12.0, 23.0, 1.0, 1.0]);
        assert!(floats(&[]).is_empty());
    }

    #[test]
    fn 回した四角は_真ん中のまわりに回る() {
        // 横に長い帯を、4 分の 1 回す（下へ向く）。
        let quad = Quad {
            x: 100.0,
            y: 100.0,
            half_w: 10.0,
            half_h: 1.0,
            turn: std::f32::consts::FRAC_PI_2,
            color: [1.0; 4],
            shape: Shape::Bar,
            pulse: false,
        };
        let out = floats(&[quad]);
        // 右下の角（u = 1, v = 1）は、真ん中の下の左へ。
        let (x, y) = (out[2 * FLOATS], out[2 * FLOATS + 1]);
        assert!(
            (x - 99.0).abs() < 1e-3 && (y - 110.0).abs() < 1e-3,
            "{x} {y}"
        );
    }

    #[test]
    fn 星図は_線を先に_星を後に並べ_枠の内に置く() {
        let chart = Chart::of(&sheet());
        let quads = stars(&chart, None, None, 800.0, 600.0);
        assert_eq!(quads.len(), 2 + 3);
        assert!(quads[..2].iter().all(|q| q.shape == Shape::Bar));
        assert!(quads[2..].iter().all(|q| q.shape == Shape::Orb));
        for quad in &quads[2..] {
            assert_eq!(&quad.color[..3], &HUES[1][..3]);
            assert!(quad.x >= 0.0 && quad.x <= 800.0 && quad.y >= 0.0 && quad.y <= 600.0);
        }
        // 線は、結ぶ 2 つの星の間に在り、長さは星の遠さ。
        let ((ax, ay), (bx, by)) = (chart.place(0, 800.0, 600.0), chart.place(1, 800.0, 600.0));
        let line = quads[0];
        assert!((line.x - (ax + bx) / 2.0).abs() < 1e-3 && (line.y - (ay + by) / 2.0).abs() < 1e-3);
        assert!((line.half_w * 2.0 - (bx - ax).hypot(by - ay)).abs() < 1e-3);
        // 指される星（甲・乙）は、指されない星（丙）より明るく大きい。
        assert!(quads[2].color[3] > quads[4].color[3] && quads[2].half_w > quads[4].half_w);
        // 同じ答えなら、同じ絵。
        assert_eq!(quads, stars(&chart, None, None, 800.0, 600.0));
    }

    #[test]
    fn 選んだ星と_結ばれた星と線を明るくし_ほかを暗くする() {
        // 甲 → 乙、丙 → 甲。乙を選ぶと、甲と「甲 — 乙」の線が明るく、丙と「甲 — 丙」の線は暗い。
        let chart = Chart::of(&sheet());
        let plain = stars(&chart, None, None, 800.0, 600.0);
        let quads = stars(&chart, Some(1), None, 800.0, 600.0);
        // 選んだ星に、光を 1 つ重ねる。
        assert_eq!(quads.len(), plain.len() + 1);
        assert!(quads[0].color[3] > plain[0].color[3] && quads[1].color[3] < plain[1].color[3]);
        let (alpha, beta, halo, gamma) = (quads[2], quads[3], quads[4], quads[5]);
        assert_eq!((alpha.color[3], beta.color[3]), (1.0, 1.0));
        assert!(beta.half_w > plain[3].half_w);
        assert_eq!((halo.color, halo.x, halo.y), (PICKED, beta.x, beta.y));
        assert!(gamma.color[3] < plain[4].color[3]);
        // pointer の下の星は、少し大きい。
        let hover = stars(&chart, None, Some(2), 800.0, 600.0);
        assert!(hover[4].half_w > plain[4].half_w && hover[2] == plain[2]);
    }

    #[test]
    fn 用語が無ければ_何も描かない() {
        assert!(stars(&Chart::of(&Sheet::default()), None, None, 800.0, 600.0).is_empty());
    }
}
