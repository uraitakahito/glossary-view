//! 画面の状態: 見方・読みの頼みと答え・`document.body` の `data-` の欄に書く字。ブラウザには触れない（native で試験する）。
use glossary_view_core::sheet::{API, FLOW_API, Refusal, Sheet};

use crate::stars::Chart;
use crate::words::{Lang, t, t_with};

/// 読み直す間（ミリ秒）。用語集はゆっくり変わるので、1 分ごと。
pub const REFRESH_MS: i32 = 60_000;

/// 1 度の読みを待つ上限（ミリ秒）。画面のサーバーは 5 秒で答えを切るので、それより長く取る。
/// 過ぎたら、答えが無い（[`Failure::Unreachable`]）と見る（つながったまま固まったサーバーで、古い物を黙って出し続けない）。
pub const FETCH_TIMEOUT_MS: u32 = 8_000;

/// 見方。path で決まる。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// 星図。
    #[default]
    Stars,
    /// 地図。
    Map,
    /// 流れ。
    Flow,
}

impl View {
    /// tab に並ぶ順。
    pub const ALL: [Self; 3] = [Self::Stars, Self::Map, Self::Flow];

    /// id（`data-view` に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Stars => "stars",
            Self::Map => "map",
            Self::Flow => "flow",
        }
    }

    pub fn path(self) -> &'static str {
        match self {
            Self::Stars => "/stars",
            Self::Map => "/map",
            Self::Flow => "/flow",
        }
    }

    /// 名の字の鍵。
    pub fn word(self) -> &'static str {
        match self {
            Self::Stars => "view-stars",
            Self::Map => "view-map",
            Self::Flow => "view-flow",
        }
    }

    /// 絵の読み上げの字の鍵。
    pub fn label(self) -> &'static str {
        match self {
            Self::Stars => "canvas-label-stars",
            Self::Map => "canvas-label-map",
            Self::Flow => "canvas-label-flow",
        }
    }

    /// 選び方の案内の字の鍵。
    pub fn hint(self) -> &'static str {
        match self {
            Self::Stars => "hint-stars",
            Self::Map => "hint-map",
            Self::Flow => "hint-flow",
        }
    }

    /// 読む道。流れだけは、バージョンの上がりと承認待ちの提案を足した答えを読む。
    pub fn api(self) -> &'static str {
        match self {
            Self::Stars | Self::Map => API,
            Self::Flow => FLOW_API,
        }
    }

    /// path（`location.pathname`）から。知らない path は初めの見方。
    pub fn from_path(path: &str) -> Self {
        let path = path.trim_end_matches('/');
        Self::ALL
            .into_iter()
            .find(|view| view.path() == path)
            .unwrap_or_default()
    }
}

/// 読めなかった訳（画面のサーバーとの間）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// 答えが無い。
    Unreachable,
    /// 200 でない答え。
    Answered(u16),
    /// 答えを読めない。
    Unreadable,
}

impl Failure {
    pub fn words(self, lang: Lang) -> String {
        match self {
            Self::Unreachable => t(lang, "failure-unreachable").to_owned(),
            Self::Answered(status) => {
                t_with(lang, "failure-answered", &[("status", &status.to_string())])
            }
            Self::Unreadable => t(lang, "failure-unreadable").to_owned(),
        }
    }
}

/// server が書いた訳（用語集の正本を読めなかった訳）の字。知らない種類は、そのまま出す
/// （開いたままの画面が、バージョンの新しい server の字を受けることが在る）。
pub fn refusal_words(lang: Lang, refusal: &Refusal) -> String {
    match refusal.trouble.as_str() {
        "unreachable" => t(lang, "upstream-unreachable").to_owned(),
        "slow" => t(lang, "upstream-slow").to_owned(),
        "unreadable" => t(lang, "upstream-unreadable").to_owned(),
        "returned" => t_with(
            lang,
            "upstream-returned",
            &[(
                "status",
                &refusal.status.map(|s| s.to_string()).unwrap_or_default(),
            )],
        ),
        other => other.to_owned(),
    }
}

/// 絵を描く所の様子。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Canvas {
    /// 描ける。
    #[default]
    On,
    /// WebGL2 を使えない（字の一覧だけを出す）。
    Off,
    /// 描く所（GPU の context）を失った。戻ったら描き直す。
    Lost,
}

impl Canvas {
    /// `data-canvas` に書く字。
    pub fn id(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::Lost => "lost",
        }
    }
}

/// `data-` の欄に書く字。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub lang: &'static str,
    pub view: &'static str,
    /// 絵を描けるか（`on`・`off`・`lost`）。
    pub canvas: &'static str,
    /// `loading`（まだ読めていない）・`ready`・`stale`（読み直せず、前の物を出している）・`failed`。
    pub sheet: &'static str,
    /// 用語集・用語・結びの数（読めていなければ空）。
    pub glossaries: String,
    pub terms: String,
    pub links: String,
    /// 選んだ用語の名（`<用語集の名>.<用語の名>`。選んでいない・答えに無い時は空）。
    pub selected: String,
}

/// 画面の状態。
#[derive(Debug, Default)]
pub struct Screen {
    pub lang: Lang,
    pub view: View,
    pub canvas: Canvas,
    sheet: Option<Sheet>,
    /// 答えから作った星図（答えが替わった時だけ作り直す）。
    chart: Option<Chart>,
    /// 選ぶよう頼まれた用語の名（URL の `#` の後ろ）。答えに無い間は、選んでいないと見る。
    wanted: Option<String>,
    failure: Option<Failure>,
    /// 出した頼みの番号と、使った答えの番号（遅れて届いた古い答えを捨てる）。
    asked: u64,
    used: u64,
}

impl Screen {
    pub fn new(lang: Lang, path: &str) -> Self {
        Self {
            lang,
            view: View::from_path(path),
            ..Self::default()
        }
    }

    /// 読む頼みを 1 つ出す（番号を返す）。
    pub fn fetch(&mut self) -> u64 {
        self.asked += 1;
        self.asked
    }

    /// 頼み `id` の答え。使ったら `true`（もっと新しい頼みの答えを使った後なら、捨てて `false`）。
    pub fn answered(&mut self, id: u64, answer: Result<Vec<u8>, Failure>) -> bool {
        if id <= self.used {
            return false;
        }
        self.used = id;
        match answer.and_then(|body| serde_json::from_slice(&body).map_err(|_| Failure::Unreadable))
        {
            Ok(sheet) => {
                // 中身が同じなら、星図は作り直さない（1 分ごとの読み直しで、同じ計算を繰り返さない）。
                if self.sheet.as_ref().map(shape) != Some(shape(&sheet)) {
                    self.chart = Some(Chart::of(&sheet));
                }
                self.sheet = Some(sheet);
                self.failure = None;
            }
            // 前に読めた物は残す。
            Err(failure) => self.failure = Some(failure),
        }
        true
    }

    /// いちばん新しく読めた答え。
    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref()
    }

    /// いちばん新しく読めた答えの星図。
    pub fn chart(&self) -> Option<&Chart> {
        self.chart.as_ref()
    }

    /// 用語を選ぶ（`fqn` は `<用語集の名>.<用語の名>`。頭の `#` は外す。空なら、選ぶのをやめる）。
    pub fn select(&mut self, fqn: &str) {
        let fqn = fqn.trim_start_matches('#');
        self.wanted = (!fqn.is_empty()).then(|| fqn.to_owned());
    }

    /// 選んだ用語の番号（答えの `terms` の中の番号）。選んでいない・答えに無い時は、無い。
    pub fn selected(&self) -> Option<usize> {
        let wanted = self.wanted.as_deref()?;
        self.sheet
            .as_ref()?
            .terms
            .iter()
            .position(|term| term.fqn == wanted)
    }

    /// 読み直せなかった訳の字（画面のサーバーとの間の訳が先。無ければ、server が書いた訳）。
    fn stale(&self) -> Option<String> {
        self.failure.map(|f| f.words(self.lang)).or_else(|| {
            let refusal = self.sheet.as_ref()?.stale.as_ref()?;
            Some(refusal_words(self.lang, refusal))
        })
    }

    /// 読みの字（読んでいる・読めない・読み直せない）。読めていれば無い。
    pub fn note(&self) -> Option<String> {
        let key = match (&self.sheet, self.failure) {
            (None, None) => return Some(t(self.lang, "sheet-loading").to_owned()),
            (None, Some(_)) => "sheet-failed",
            (Some(_), _) => "sheet-stale",
        };
        self.stale()
            .map(|why| t_with(self.lang, key, &[("why", &why)]))
    }

    pub fn status(&self) -> Status {
        let count = |n: Option<usize>| n.map(|n| n.to_string()).unwrap_or_default();
        let sheet = self.sheet.as_ref();
        Status {
            lang: self.lang.id(),
            view: self.view.id(),
            canvas: self.canvas.id(),
            sheet: match (sheet, self.stale()) {
                (None, None) => "loading",
                (None, Some(_)) => "failed",
                (Some(_), Some(_)) => "stale",
                (Some(_), None) => "ready",
            },
            glossaries: count(sheet.map(|s| s.glossaries.len())),
            terms: count(sheet.map(|s| s.terms.len())),
            links: count(sheet.map(|s| s.links.len())),
            selected: self
                .selected()
                .and_then(|n| sheet.map(|s| s.terms[n].fqn.clone()))
                .unwrap_or_default(),
        }
    }
}

/// 星図の形を決める物（用語の名と用語集・結び）。
fn shape(sheet: &Sheet) -> (Vec<(&str, u32)>, &[[u32; 2]]) {
    (
        sheet
            .terms
            .iter()
            .map(|term| (term.fqn.as_str(), term.glossary))
            .collect(),
        &sheet.links,
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use glossary_view_core::sheet::{SheetGlossary, SheetTerm};

    use super::*;

    /// 作り物の答え。用語集 2 つ（片方は用語が無い）・用語 3 つ・結び 2 本。
    pub(crate) fn sheet() -> Sheet {
        let term = |name: &str, display: &str| SheetTerm {
            fqn: format!("example.{name}"),
            glossary: 1,
            display_name: display.to_owned(),
            excerpt: format!("{display}の説明。"),
            length: 200,
            updated_at: 1_798_243_200_000,
        };
        Sheet {
            glossaries: vec![
                SheetGlossary {
                    name: "empty".to_owned(),
                    display_name: "空の見本".to_owned(),
                },
                SheetGlossary {
                    name: "example".to_owned(),
                    display_name: "見本".to_owned(),
                },
            ],
            terms: vec![
                term("alpha", "見本の甲"),
                term("beta", "見本の乙"),
                term("gamma", "見本の丙"),
            ],
            links: vec![[0, 1], [2, 0]],
            stale: None,
            ..Sheet::default()
        }
    }

    fn body() -> Vec<u8> {
        serde_json::to_vec(&sheet()).unwrap()
    }

    #[test]
    fn 見方は_path_で決まる() {
        assert_eq!(View::from_path("/stars"), View::Stars);
        assert_eq!(View::from_path("/stars/"), View::Stars);
        assert_eq!(View::from_path("/map"), View::Map);
        assert_eq!(View::from_path("/else"), View::Stars);
        for view in View::ALL {
            assert_eq!(View::from_path(view.path()), view);
        }
    }

    #[test]
    fn 読めるまでは_loading_読めたら_ready() {
        let mut screen = Screen::new(Lang::Ja, "/stars");
        assert_eq!(screen.status().sheet, "loading");
        assert_eq!(screen.note().as_deref(), Some("用語集を読んでいます…"));
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(body())));
        let status = screen.status();
        assert_eq!(
            (status.lang, status.view, status.canvas, status.sheet),
            ("ja", "stars", "on", "ready")
        );
        assert_eq!(
            [status.glossaries, status.terms, status.links],
            ["2", "3", "2"]
        );
        assert_eq!(screen.note(), None);
    }

    #[test]
    fn 読み直せなければ_前の物を残して訳を出す() {
        let mut screen = Screen::new(Lang::Ja, "/stars");
        let id = screen.fetch();
        assert!(screen.answered(id, Err(Failure::Answered(503))));
        assert_eq!(screen.status().sheet, "failed");
        assert_eq!(
            screen.note().as_deref(),
            Some("用語集を読めません（画面のサーバーが 503 を返した）")
        );
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(body())));
        let id = screen.fetch();
        assert!(screen.answered(id, Err(Failure::Unreachable)));
        assert_eq!(screen.status().sheet, "stale");
        assert!(screen.sheet().is_some());
        assert_eq!(
            screen.note().as_deref(),
            Some("読み直せません（画面のサーバーが答えない）。前に読めた物を出しています")
        );
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(b"{".to_vec())));
        assert_eq!(
            screen.note().as_deref(),
            Some("読み直せません（答えを読めない）。前に読めた物を出しています")
        );
    }

    #[test]
    fn server_が前の控えを返した時は_その訳を出す() {
        let mut screen = Screen::new(Lang::Ja, "/stars");
        let stale = Sheet {
            stale: Some(Refusal {
                trouble: "returned".to_owned(),
                status: Some(500),
            }),
            ..sheet()
        };
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(serde_json::to_vec(&stale).unwrap())));
        assert_eq!(screen.status().sheet, "stale");
        assert_eq!(
            screen.note().as_deref(),
            Some("読み直せません（用語集の正本が 500 を返した）。前に読めた物を出しています")
        );
        let later = Refusal {
            trouble: "later-added".to_owned(),
            status: None,
        };
        assert_eq!(refusal_words(Lang::En, &later), "later-added");
    }

    #[test]
    fn 遅れて届いた古い答えは捨てる() {
        let mut screen = Screen::new(Lang::En, "/stars");
        let (old, new) = (screen.fetch(), screen.fetch());
        assert!(screen.answered(new, Ok(body())));
        assert!(!screen.answered(old, Err(Failure::Unreachable)));
        assert_eq!(screen.status().sheet, "ready");
    }

    #[test]
    fn 用語を選ぶ() {
        let mut screen = Screen::new(Lang::Ja, "/stars");
        // 読める前に頼まれた名は、読めた時に選ばれる（URL の `#` で開いた時）。
        screen.select("#example.beta");
        assert_eq!(
            (screen.selected(), screen.status().selected.as_str()),
            (None, "")
        );
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(body())));
        assert_eq!(screen.selected(), Some(1));
        assert_eq!(screen.status().selected, "example.beta");
        // 答えに無い名は、選んでいないと見る。
        screen.select("example.none");
        assert_eq!(
            (screen.selected(), screen.status().selected.as_str()),
            (None, "")
        );
        screen.select("example.gamma");
        assert_eq!(screen.selected(), Some(2));
        // 空の名で、選ぶのをやめる。
        screen.select("#");
        assert_eq!(screen.selected(), None);
    }

    #[test]
    fn 星図は_答えの形が替わった時だけ作り直す() {
        let mut screen = Screen::new(Lang::Ja, "/stars");
        assert!(screen.chart().is_none());
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(body())));
        let first = screen.chart().unwrap().clone();
        assert_eq!((first.stars.len(), first.lines.len()), (3, 2));
        // 説明の字だけが替わった答え: 同じ星図。
        let mut reworded = sheet();
        reworded.terms[0].excerpt = "別の字。".to_owned();
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(serde_json::to_vec(&reworded).unwrap())));
        assert_eq!(screen.chart(), Some(&first));
        assert_eq!(screen.sheet().unwrap().terms[0].excerpt, "別の字。");
        // 結びが替わった答え: 作り直す。
        let mut relinked = sheet();
        relinked.links = vec![[0, 1]];
        let id = screen.fetch();
        assert!(screen.answered(id, Ok(serde_json::to_vec(&relinked).unwrap())));
        assert_eq!(screen.chart().unwrap().lines, [[0, 1]]);
        // 読み直せなくても、前の星図は残る。
        let id = screen.fetch();
        assert!(screen.answered(id, Err(Failure::Unreachable)));
        assert_eq!(screen.chart().unwrap().lines, [[0, 1]]);
    }

    #[test]
    fn 絵を描く所の様子を_data_の欄に書く() {
        let mut screen = Screen::new(Lang::Ja, "/stars");
        for (canvas, id) in [
            (Canvas::Off, "off"),
            (Canvas::Lost, "lost"),
            (Canvas::On, "on"),
        ] {
            screen.canvas = canvas;
            assert_eq!(screen.status().canvas, id);
        }
    }
}
