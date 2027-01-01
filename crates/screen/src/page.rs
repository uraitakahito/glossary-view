//! canvas の横に置く HTML（wasm の時だけ）: 上の帯（名と版・一覧への link・見方の tab）・読みの字・絵を描けない時の訳・横の一覧。
//! 字は全て HTML の字（`textContent`。HTML として読ませない）なので、選べて、ブラウザの検索で引ける。
//! 見た目は `app.css` に書き、ここは要素と class と `data-` の欄だけを置く（style の属性は書かない）。
use glossary_view_core::{NAME, VERSION};
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element};

use crate::list::{Group, groups};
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
            .set_attribute("aria-label", t(lang, "canvas-label"))?;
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
            let groups = groups(sheet, lang);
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
        for view in View::ALL {
            let tab = self.add(&nav, "a", "view", t(lang, view.word()))?;
            tab.set_attribute("href", view.path())?;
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

    fn group(&self, group: &Group) -> Result<(), JsValue> {
        let section = self.add(&self.list, "section", "group", "")?;
        section.set_attribute("data-group", &group.id)?;
        let title = self.add(&section, "h2", "", &group.title)?;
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
            let name = self.add(&item, "a", "name", &row.name)?;
            name.set_attribute("href", &row.href)?;
            if !row.sub.is_empty() {
                self.add(&item, "span", "sub", &row.sub)?;
            }
        }
        Ok(())
    }
}
