//! 用語集と用語の控え（呼ぶ先から読んだ全ての用語集と用語）と、用語どうしの結び。
//!
//! 結びは、用語の説明の中の link（[`crate::links`]）から拾う。向きが在る（説明に link を書いた用語 → 指された用語）。
//! 自分を指す link と、控えに無い用語を指す link は結ばない。同じ 2 つの用語の間の結びは、向きごとに 1 本。
use std::collections::BTreeMap;

use crate::links;

/// 用語集。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glossary {
    pub name: String,
    pub display_name: String,
    /// 説明（Markdown）。
    pub description: String,
    /// 今のバージョンの番号。
    pub revision: u32,
    /// 今のバージョンになった時刻（UNIX のミリ秒）。
    pub updated_at: i64,
}

/// 用語（今の承認されたバージョン）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    /// `<用語集の名>.<用語の名>`。
    pub fqn: String,
    pub glossary: String,
    pub name: String,
    pub display_name: String,
    /// 説明（Markdown）。
    pub description: String,
    pub synonyms: Vec<String>,
    pub status: String,
    /// バージョンの字（`0.3` など）。
    pub version: String,
    /// 今のバージョンになった時刻（UNIX のミリ秒）。
    pub updated_at: i64,
}

/// 結び 1 本（`terms` の中の番号）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Link {
    pub from: usize,
    pub to: usize,
}

/// 控え。用語集は名の順、用語は `fqn` の順、結びは（from・to）の順に並ぶ。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    glossaries: Vec<Glossary>,
    terms: Vec<Term>,
    links: Vec<Link>,
}

impl Catalog {
    /// 読んだ用語集と用語から作る（並べ直し、結びを拾う）。同じ名の物が 2 つ在れば、後の物を捨てる。
    pub fn new(mut glossaries: Vec<Glossary>, mut terms: Vec<Term>) -> Self {
        glossaries.sort_by(|a, b| a.name.cmp(&b.name));
        glossaries.dedup_by(|b, a| a.name == b.name);
        terms.sort_by(|a, b| a.fqn.cmp(&b.fqn));
        terms.dedup_by(|b, a| a.fqn == b.fqn);
        let index: BTreeMap<&str, usize> = terms
            .iter()
            .enumerate()
            .map(|(n, term)| (term.fqn.as_str(), n))
            .collect();
        let mut found: Vec<Link> = Vec::new();
        for (from, term) in terms.iter().enumerate() {
            for target in links::targets(&term.description) {
                if let Some(&to) = index.get(target.as_str())
                    && to != from
                {
                    found.push(Link { from, to });
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        Self {
            glossaries,
            terms,
            links: found,
        }
    }

    pub fn glossaries(&self) -> &[Glossary] {
        &self.glossaries
    }

    pub fn terms(&self) -> &[Term] {
        &self.terms
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    pub fn glossary(&self, name: &str) -> Option<&Glossary> {
        self.glossaries
            .binary_search_by(|g| g.name.as_str().cmp(name))
            .ok()
            .map(|n| &self.glossaries[n])
    }

    /// 用語の番号（`terms` の中）。
    pub fn position(&self, fqn: &str) -> Option<usize> {
        self.terms
            .binary_search_by(|t| t.fqn.as_str().cmp(fqn))
            .ok()
    }

    pub fn term(&self, fqn: &str) -> Option<&Term> {
        self.position(fqn).map(|n| &self.terms[n])
    }

    /// 用語集の用語（名の順）。
    pub fn terms_of<'a>(&'a self, glossary: &'a str) -> impl Iterator<Item = &'a Term> {
        self.terms.iter().filter(move |t| t.glossary == glossary)
    }

    /// 用語を探す。`query` を空白で分けた語の全てを、名（`fqn`）・表示名・同義語・説明のどれかに含む用語（`fqn` の順。
    /// 英字は大文字・小文字を問わない）。語が 1 つも無ければ、何も返さない。
    pub fn search(&self, query: &str) -> Vec<&Term> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Vec::new();
        }
        self.terms
            .iter()
            .filter(|term| {
                let mut text = format!("{}\n{}\n{}", term.fqn, term.display_name, term.description);
                for synonym in &term.synonyms {
                    text.push('\n');
                    text.push_str(synonym);
                }
                let text = text.to_lowercase();
                words.iter().all(|word| text.contains(word.as_str()))
            })
            .collect()
    }

    /// この用語の説明が指す用語（`fqn` の順）。
    pub fn linked_from(&self, fqn: &str) -> Vec<&Term> {
        let Some(from) = self.position(fqn) else {
            return Vec::new();
        };
        self.links
            .iter()
            .filter(|l| l.from == from)
            .map(|l| &self.terms[l.to])
            .collect()
    }

    /// この用語を指す用語（`fqn` の順）。
    pub fn linking_to(&self, fqn: &str) -> Vec<&Term> {
        let Some(to) = self.position(fqn) else {
            return Vec::new();
        };
        self.links
            .iter()
            .filter(|l| l.to == to)
            .map(|l| &self.terms[l.from])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glossary(name: &str) -> Glossary {
        Glossary {
            name: name.to_owned(),
            display_name: format!("用語集 {name}"),
            description: String::new(),
            revision: 1,
            updated_at: 1,
        }
    }

    fn term(fqn: &str, description: &str) -> Term {
        let (glossary, name) = fqn.split_once('.').unwrap();
        Term {
            fqn: fqn.to_owned(),
            glossary: glossary.to_owned(),
            name: name.to_owned(),
            display_name: name.to_owned(),
            description: description.to_owned(),
            synonyms: Vec::new(),
            status: "Approved".to_owned(),
            version: "0.1".to_owned(),
            updated_at: 1,
        }
    }

    fn sample() -> Catalog {
        Catalog::new(
            vec![glossary("second"), glossary("first")],
            vec![
                term(
                    "second.beta",
                    "[甲](/glossary/first.alpha) と [甲](/glossary/first.alpha)",
                ),
                term("first.gamma", "結びの無い用語。"),
                term(
                    "first.alpha",
                    "[自分](/glossary/first.alpha)・[乙](https://docs.example/second/glossary.html#beta)・[無い](/glossary/first.missing)",
                ),
            ],
        )
    }

    fn names(terms: &[&Term]) -> Vec<String> {
        terms.iter().map(|t| t.fqn.clone()).collect()
    }

    #[test]
    fn 名の順に並べ_名で引ける() {
        let catalog = sample();
        let glossaries: Vec<_> = catalog.glossaries().iter().map(|g| &g.name).collect();
        assert_eq!(glossaries, ["first", "second"]);
        let terms: Vec<_> = catalog.terms().iter().map(|t| &t.fqn).collect();
        assert_eq!(terms, ["first.alpha", "first.gamma", "second.beta"]);
        assert_eq!(
            catalog.glossary("second").unwrap().display_name,
            "用語集 second"
        );
        assert!(catalog.glossary("third").is_none());
        assert_eq!(catalog.term("first.gamma").unwrap().name, "gamma");
        assert!(catalog.term("first.missing").is_none());
        let of_first: Vec<_> = catalog.terms_of("first").map(|t| &t.name).collect();
        assert_eq!(of_first, ["alpha", "gamma"]);
    }

    #[test]
    fn 結びは向きごとに_1_本で_自分と無い用語は結ばない() {
        let catalog = sample();
        assert_eq!(
            catalog.links(),
            [Link { from: 0, to: 2 }, Link { from: 2, to: 0 }]
        );
        assert_eq!(names(&catalog.linked_from("first.alpha")), ["second.beta"]);
        assert_eq!(names(&catalog.linking_to("first.alpha")), ["second.beta"]);
        assert!(catalog.linked_from("first.gamma").is_empty());
        assert!(catalog.linking_to("first.gamma").is_empty());
        assert!(catalog.linking_to("first.missing").is_empty());
    }

    #[test]
    fn 探すのは_全ての語を含む用語で_大文字と小文字を問わない() {
        let mut catalog = sample();
        catalog.terms[1].synonyms = vec!["Third Letter".to_owned()];
        assert_eq!(
            names(&catalog.search("ALPHA")),
            ["first.alpha", "second.beta"]
        );
        assert_eq!(
            names(&catalog.search("first alpha")),
            ["first.alpha", "second.beta"]
        );
        assert_eq!(names(&catalog.search("  third   letter ")), ["first.gamma"]);
        assert_eq!(names(&catalog.search("結びの無い")), ["first.gamma"]);
        assert!(catalog.search("alpha missing-word").is_empty());
        assert!(catalog.search("   ").is_empty());
    }

    #[test]
    fn 同じ名が_2_つ在れば_後の物を捨てる() {
        let catalog = Catalog::new(
            vec![glossary("first"), glossary("first")],
            vec![term("first.alpha", "先"), term("first.alpha", "後")],
        );
        assert_eq!(catalog.glossaries().len(), 1);
        assert_eq!(catalog.terms().len(), 1);
        assert_eq!(catalog.terms()[0].description, "先");
    }
}
