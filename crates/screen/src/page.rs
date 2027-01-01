//! canvas の横に置く HTML（wasm の時だけ）: 上の帯（名とバージョン・一覧への link・見方の tab）・読みの字・絵を描けない時の訳・
//! 横の一覧（頭に、選んだ用語の説明と結び）・絵の上の名（星・区画・島の名）。
//! 字は全て HTML の字（`textContent`。HTML として読ませない）なので、選べて、ブラウザの検索で引ける。
//! 見た目は `app.css` に書き、ここは要素と class と `data-` の欄だけを置く（style の属性は書かない。星の名の場所だけは、
//! CSSOM で置く。CSP が断るのは HTML の `style` 属性で、CSSOM は通る）。
//! 用語を選ぶ物は、全て `#<用語集の名>.<用語の名>` への link（選んだ用語は URL が持つ。`web.rs` が `hashchange` で受ける）。
use glossary_view_core::{NAME, VERSION};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement};

use crate::flow;
use crate::list::{Detail, Group, Label, Tie, Wait, detail, groups, waits};
use crate::state::{Canvas, Screen, View};
use crate::words::{t, t_with};

/// 一覧の頁（server が組む頁）の path。
const LIST: &str = "/";

/// 字を置く要素（入口の HTML に在る物）。
pub struct Page {
    doc: Document,
    band: Element,
    note: Element,
    no_canvas: Element,
    list: Element,
    labels: Element,
    canvas: Element,
    licenses: Element,
}

impl Page {
    /// 入口の HTML の要素を引く。
    pub fn find(doc: Document) -> Result<Self, JsValue> {
        let get = |id: &str| {
            doc.get_element_by_id(id)
                .ok_or_else(|| JsValue::from_str(&format!("#{id} が無い")))
        };
        Ok(Self {
            band: get("band")?,
            note: get("note")?,
            no_canvas: get("no-canvas")?,
            list: get("list")?,
            labels: get("labels")?,
            canvas: get("screen")?,
            licenses: get("licenses")?,
            doc,
        })
    }

    /// `parent` の下に足す（`words` が空なら、字は置かない）。
    fn add(
        &self,
        parent: &Element,
        tag: &str,
        class: &str,
        words: &str,
    ) -> Result<Element, JsValue> {
        let element = self.doc.create_element(tag)?;
        if !class.is_empty() {
            element.set_class_name(class);
        }
        if !words.is_empty() {
            element.set_text_content(Some(words));
        }
        parent.append_child(&element)?;
        Ok(element)
    }

    /// 全て描き直す（上の帯・読みの字・絵を描けない時の訳・一覧）。
    pub fn render(&self, screen: &Screen) -> Result<(), JsValue> {
        let lang = screen.lang;
        if let Some(root) = self.doc.document_element() {
            root.set_attribute("lang", lang.id())?;
        }
        self.canvas
            .set_attribute("aria-label", t(lang, screen.view.label()))?;
        self.licenses.set_text_content(Some(t(lang, "licenses")));
        self.band(screen)?;
        match screen.note() {
            Some(note) => {
                self.note.set_text_content(Some(&note));
                self.note.remove_attribute("hidden")?;
            }
            None => self.note.set_attribute("hidden", "")?,
        }
        self.no_canvas(screen)?;
        self.list.set_text_content(None);
        if let Some(sheet) = screen.sheet() {
            let picked = screen.selected();
            match picked.and_then(|n| detail(sheet, screen.chart()?, n, lang)) {
                Some(detail) => self.detail(&detail, screen)?,
                None if !sheet.terms.is_empty() => {
                    self.add(&self.list, "p", "hint", t(lang, screen.view.hint()))?;
                }
                None => {}
            }
            if screen.view == View::Map && !sheet.terms.is_empty() {
                self.legend(screen)?;
            }
            if screen.view == View::Flow {
                let (_, steps, pending) = flow::counts(sheet);
                if steps + pending > 0 {
                    self.flow_legend(screen, steps, pending)?;
                }
                self.waits(&waits(sheet, lang), screen)?;
            }
            let groups = groups(sheet, picked, lang);
            if groups.is_empty() {
                self.add(&self.list, "p", "empty", t(lang, "no-glossaries"))?;
            }
            for group in &groups {
                self.group(group)?;
            }
        }
        Ok(())
    }

    fn band(&self, screen: &Screen) -> Result<(), JsValue> {
        let lang = screen.lang;
        self.band.set_text_content(None);
        let name = self.add(&self.band, "a", "brand", NAME)?;
        name.set_attribute("href", LIST)?;
        self.add(
            &self.band,
            "span",
            "version",
            &t_with(lang, "version", &[("version", VERSION)]),
        )?;
        let nav = self.add(&self.band, "nav", "views", "")?;
        nav.set_attribute("aria-label", t(lang, "views"))?;
        let list = self.add(&nav, "a", "view", t(lang, "view-list"))?;
        list.set_attribute("href", LIST)?;
        let hash = match screen.status().selected.as_str() {
            "" => String::new(),
            fqn => format!("#{fqn}"),
        };
        for view in View::ALL {
            let tab = self.add(&nav, "a", "view", t(lang, view.word()))?;
            // 選んだ用語は、見方を替えても持って行く。
            tab.set_attribute("href", &format!("{}{hash}", view.path()))?;
            tab.set_attribute("data-view", view.id())?;
            if view == screen.view {
                tab.set_attribute("aria-current", "page")?;
            }
        }
        Ok(())
    }

    /// 絵を描けない時の訳（一覧は、そのまま出す）。描ける時は隠す。
    fn no_canvas(&self, screen: &Screen) -> Result<(), JsValue> {
        let lang = screen.lang;
        self.no_canvas.set_text_content(None);
        match screen.canvas {
            Canvas::On => return self.no_canvas.set_attribute("hidden", ""),
            Canvas::Lost => self
                .no_canvas
                .set_text_content(Some(t(lang, "canvas-lost"))),
            // WebGL2 を使えない時は、一覧の頁へ導く。
            Canvas::Off => {
                self.add(&self.no_canvas, "span", "", t(lang, "canvas-off"))?;
                let link = self.add(&self.no_canvas, "a", "", t(lang, "canvas-off-link"))?;
                link.set_attribute("href", LIST)?;
                self.add(&self.no_canvas, "span", "", t(lang, "canvas-off-tail"))?;
            }
        }
        self.no_canvas.remove_attribute("hidden")
    }

    /// 絵の上の名（星・区画・島の名）を置き直す（`labels` が空なら、消すだけ）。
    pub fn labels(&self, labels: &[Label]) -> Result<(), JsValue> {
        self.labels.set_text_content(None);
        for label in labels {
            let on = if label.picked { " on" } else { "" };
            let class = format!("{}{on}", label.kind.class());
            let element: HtmlElement = self
                .add(&self.labels, "span", &class, &label.name)?
                .dyn_into()?;
            let style = element.style();
            if let Some(width) = label.width {
                style.set_property("max-width", &format!("{width:.1}px"))?;
            }
            style.set_property("left", &format!("{:.1}px", label.x))?;
            style.set_property("top", &format!("{:.1}px", label.y + label.gap))?;
        }
        Ok(())
    }

    /// 地図の色の見方（古い → 新しい）。
    fn legend(&self, screen: &Screen) -> Result<(), JsValue> {
        let lang = screen.lang;
        let legend = self.add(&self.list, "p", "legend", "")?;
        self.add(&legend, "span", "", t(lang, "legend-old"))?;
        let ramp = self.add(&legend, "span", "ramp", "")?;
        ramp.set_attribute("role", "img")?;
        ramp.set_attribute("aria-label", t(lang, "legend"))?;
        self.add(&legend, "span", "", t(lang, "legend-new"))?;
        Ok(())
    }

    /// 流れの点の見方と、数（バージョン・承認待ちの提案）。
    fn flow_legend(&self, screen: &Screen, steps: usize, pending: usize) -> Result<(), JsValue> {
        let lang = screen.lang;
        let legend = self.add(&self.list, "p", "legend", "")?;
        legend.set_attribute("aria-label", t(lang, "legend-flow"))?;
        for (class, key, count) in [
            ("step", "legend-step", steps),
            ("wait", "legend-wait", pending),
        ] {
            let item = self.add(&legend, "span", class, "")?;
            self.add(&item, "span", "dot", "")?;
            self.add(
                &item,
                "span",
                "",
                &t_with(lang, key, &[("count", &count.to_string())]),
            )?;
        }
        Ok(())
    }

    /// 承認待ちの提案の並び（無ければ、何も置かない）。
    fn waits(&self, waits: &[Wait], screen: &Screen) -> Result<(), JsValue> {
        if waits.is_empty() {
            return Ok(());
        }
        let lang = screen.lang;
        let section = self.add(&self.list, "section", "waits", "")?;
        self.add(&section, "h2", "", t(lang, "waits"))?;
        let list = self.add(&section, "ul", "", "")?;
        for wait in waits {
            let item = self.add(&list, "li", "", "")?;
            match (&wait.term, &wait.pick) {
                (Some(term), Some(pick)) => {
                    let link = self.add(&item, "a", "name", term)?;
                    link.set_attribute("href", pick)?;
                }
                _ => {
                    self.add(&item, "span", "name", t(lang, "wait-new"))?;
                }
            }
            self.add(
                &item,
                "span",
                "sub",
                &format!("{} · {} · {}", wait.glossary, wait.kind, wait.at),
            )?;
        }
        Ok(())
    }

    /// 選んだ用語の説明と結び（一覧の頭）。
    fn detail(&self, detail: &Detail, screen: &Screen) -> Result<(), JsValue> {
        let lang = screen.lang;
        let section = self.add(&self.list, "section", "detail", "")?;
        section.set_attribute("data-detail", &detail.fqn)?;
        section.set_attribute("aria-live", "polite")?;
        let title = self.add(&section, "h2", "", &detail.name)?;
        title.set_attribute("data-hue", &detail.hue.to_string())?;
        let from = self.add(&section, "p", "from", "")?;
        self.add(&from, "span", "", &detail.glossary)?;
        self.add(&from, "code", "", &detail.fqn)?;
        if !detail.excerpt.is_empty() {
            self.add(&section, "p", "excerpt", &detail.excerpt)?;
        }
        let acts = self.add(&section, "p", "acts", "")?;
        let open = self.add(&acts, "a", "open", t(lang, "detail-open"))?;
        open.set_attribute("href", &detail.href)?;
        let clear = self.add(&acts, "a", "clear", t(lang, "detail-clear"))?;
        clear.set_attribute("href", "#")?;
        if detail.points_to.is_empty() && detail.pointed_by.is_empty() {
            self.add(&section, "p", "empty", t(lang, "detail-none"))?;
        }
        self.ties(
            &section,
            "points-to",
            t(lang, "detail-points-to"),
            &detail.points_to,
        )?;
        self.ties(
            &section,
            "pointed-by",
            t(lang, "detail-pointed-by"),
            &detail.pointed_by,
        )?;
        // 流れ: この用語への承認待ちの提案と、バージョンの履歴（新しい順）。
        if !detail.waiting.is_empty() {
            self.add(&section, "h3", "", t(lang, "detail-waiting"))?;
            let list = self.add(&section, "ul", "waiting", "")?;
            for line in &detail.waiting {
                self.add(&list, "li", "", line)?;
            }
        }
        if !detail.versions.is_empty() {
            self.add(&section, "h3", "", t(lang, "detail-versions"))?;
            let list = self.add(&section, "ul", "versions", "")?;
            for version in &detail.versions {
                let item = self.add(&list, "li", "", "")?;
                self.add(&item, "code", "", &version.version)?;
                self.add(&item, "span", "", &version.note)?;
            }
        }
        Ok(())
    }

    /// 結ばれた用語の並び（無ければ、何も置かない）。
    fn ties(
        &self,
        parent: &Element,
        class: &str,
        title: &str,
        ties: &[Tie],
    ) -> Result<(), JsValue> {
        if ties.is_empty() {
            return Ok(());
        }
        self.add(parent, "h3", "", title)?;
        let list = self.add(parent, "ul", &format!("ties {class}"), "")?;
        for tie in ties {
            let item = self.add(&list, "li", "", "")?;
            let link = self.add(&item, "a", "", &tie.name)?;
            link.set_attribute("href", &tie.pick)?;
        }
        Ok(())
    }

    fn group(&self, group: &Group) -> Result<(), JsValue> {
        let section = self.add(&self.list, "section", "group", "")?;
        section.set_attribute("data-group", &group.id)?;
        let title = self.add(&section, "h2", "", &group.title)?;
        title.set_attribute("data-hue", &group.hue.to_string())?;
        self.add(&title, "span", "count", &group.count.to_string())?;
        if let Some(note) = &group.note {
            self.add(&section, "p", "empty", note)?;
        }
        if group.rows.is_empty() {
            return Ok(());
        }
        let rows = self.add(&section, "ul", "rows", "")?;
        for row in &group.rows {
            let item = self.add(&rows, "li", "row", "")?;
            // 星図で選ぶ link（字は印だけなので、読み上げの字を付ける）。
            let pick = self.add(&item, "a", "pick", "◎")?;
            pick.set_attribute("href", &row.pick)?;
            pick.set_attribute("aria-label", &row.pick_label)?;
            if row.picked {
                item.set_attribute("aria-current", "true")?;
            }
            let name = self.add(&item, "a", "name", &row.name)?;
            name.set_attribute("href", &row.href)?;
            if !row.sub.is_empty() {
                self.add(&item, "span", "sub", &row.sub)?;
            }
        }
        Ok(())
    }
}
