//! 絵の画面が読む答え（`GET /api/catalog`）の型。server が作り、画面（wasm）が読む。
//!
//! 用語集・用語・結びを、絵に要る欄だけにした物（説明は、初めの段落の字だけ。全文は用語の頁で読む）。
use serde::{Deserialize, Serialize};

/// 答えを返す道。
pub const API: &str = "/api/catalog";

/// 読んだ控えの写し。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    /// 用語集（名の順）。
    pub glossaries: Vec<SheetGlossary>,
    /// 用語（`fqn` の順）。
    pub terms: Vec<SheetTerm>,
    /// 結び（指す用語・指される用語の、`terms` の中の番号）。
    pub links: Vec<[u32; 2]>,
    /// 今は読み直せず、前の控えを返した時の、読めなかった訳（[`Refusal`] と同じ形）。
    pub stale: Option<Refusal>,
}

/// 用語集 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetGlossary {
    pub name: String,
    pub display_name: String,
}

/// 用語 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetTerm {
    /// `<用語集の名>.<用語の名>`。
    pub fqn: String,
    /// 用語集の、`glossaries` の中の番号。
    pub glossary: u32,
    pub display_name: String,
    /// 説明の初めの段落の字（飾りと link を外した字）。
    pub excerpt: String,
    /// 説明の長さ（説明の全文の字の数。地図の区画の広さ）。
    #[serde(default)]
    pub length: u32,
    /// 今の版になった時刻（UNIX のミリ秒。地図の区画の色）。
    #[serde(default)]
    pub updated_at: i64,
}

/// 読めなかった訳（控えも無い時は、これだけを 503 で返す）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    /// 訳の種類: `unreachable`（つながらない）・`slow`（時間の内に答えない）・`returned`（誤りを返した）・`unreadable`（答えを読めない）。
    pub trouble: String,
    /// `returned` の時の、HTTP の状態。
    pub status: Option<u16>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_の欄の名は_camel_case() {
        let sheet = Sheet {
            glossaries: vec![SheetGlossary {
                name: "example".to_owned(),
                display_name: "見本".to_owned(),
            }],
            terms: vec![SheetTerm {
                fqn: "example.sample-term".to_owned(),
                glossary: 0,
                display_name: "見本の用語".to_owned(),
                excerpt: "作り物。".to_owned(),
                length: 12,
                updated_at: 1_798_761_600_000,
            }],
            links: vec![[0, 0]],
            stale: Some(Refusal {
                trouble: "returned".to_owned(),
                status: Some(500),
            }),
        };
        let json = serde_json::to_value(&sheet).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "glossaries": [{"name": "example", "displayName": "見本"}],
                "terms": [{"fqn": "example.sample-term", "glossary": 0, "displayName": "見本の用語", "excerpt": "作り物。", "length": 12, "updatedAt": 1_798_761_600_000_i64}],
                "links": [[0, 0]],
                "stale": {"trouble": "returned", "status": 500},
            })
        );
        assert_eq!(serde_json::from_value::<Sheet>(json).unwrap(), sheet);
        // 長さと時刻の無い答え（前の版の server）も読める。
        let old = serde_json::json!({
            "glossaries": [], "links": [], "stale": null,
            "terms": [{"fqn": "example.sample-term", "glossary": 0, "displayName": "見本の用語", "excerpt": ""}],
        });
        let old: Sheet = serde_json::from_value(old).unwrap();
        assert_eq!((old.terms[0].length, old.terms[0].updated_at), (0, 0));
    }
}
