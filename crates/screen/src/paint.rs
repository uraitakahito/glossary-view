//! GPU で描く物の一覧。絵は、光る四角（[`Quad`]）を足し算で重ねて作る。ブラウザには触れない（native で試験する）。
//!
//! 位置は canvas の CSS の px（左上が原点、下へ y が増える）。頂点の並びは [`FLOATS`]（`glow.vert` の location の順）。
//!
//! 今の絵は下地（[`base`]）: 用語 1 つを丸い光 1 つにし、用語集の色で、名の順に格子に並べる。見方ごとの絵は、この部品で後から描く。
use glossary_view_core::sheet::Sheet;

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
    pub color: Color,
    pub shape: Shape,
    /// ゆっくり明滅させる（下地は使わない）。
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
        for (u, v) in CORNERS {
            out.extend([q.x + u * q.half_w, q.y + v * q.half_h, u, v]);
            out.extend(q.color);
            out.extend([shape, f32::from(u8::from(q.pulse))]);
        }
    }
    out
}

/// 下地。`width`・`height` は canvas の CSS の大きさ。用語を、横に長い格子に名の順で並べる。
pub fn base(sheet: &Sheet, width: f32, height: f32) -> Vec<Quad> {
    let count = sheet.terms.len();
    if count == 0 {
        return Vec::new();
    }
    // 格子の升が正方形に近くなる列の数。
    let columns = ((count as f32 * width / height).sqrt().ceil() as usize).clamp(1, count);
    let rows = count.div_ceil(columns);
    let (cell_w, cell_h) = (width / columns as f32, height / rows as f32);
    let radius = cell_w.min(cell_h) * 0.42;
    sheet
        .terms
        .iter()
        .enumerate()
        .map(|(n, term)| Quad {
            x: (n % columns) as f32 * cell_w + cell_w / 2.0,
            y: (n / columns) as f32 * cell_h + cell_h / 2.0,
            half_w: radius,
            half_h: radius,
            color: HUES[term.glossary as usize % HUES.len()],
            shape: Shape::Orb,
            pulse: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sheet;

    #[test]
    fn 四角_1_つは_頂点_6_つ() {
        let quad = Quad {
            x: 10.0,
            y: 20.0,
            half_w: 2.0,
            half_h: 3.0,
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
    fn 下地は_用語_1_つを光_1_つにして_枠の内に並べる() {
        let quads = base(&sheet(), 800.0, 600.0);
        assert_eq!(quads.len(), 3);
        for quad in &quads {
            assert_eq!((quad.shape, quad.color), (Shape::Orb, HUES[1]));
            assert!(quad.x - quad.half_w >= 0.0 && quad.x + quad.half_w <= 800.0);
            assert!(quad.y - quad.half_h >= 0.0 && quad.y + quad.half_h <= 600.0);
        }
        // 同じ答えなら、同じ場所（決まった並び）。
        assert_eq!(quads, base(&sheet(), 800.0, 600.0));
        // 重ならない場所。
        assert!(quads[0].x != quads[1].x || quads[0].y != quads[1].y);
    }

    #[test]
    fn 用語が無ければ_何も描かない() {
        assert!(base(&Sheet::default(), 800.0, 600.0).is_empty());
    }
}
