//! ブラウザの入口（wasm の時だけ）。JavaScript（`boot.js`）が [`start`] を呼ぶ。
//!
//! ここは薄い層:
//! - ブラウザの言葉（`navigator.language`）と path（`location.pathname`）を、状態（[`Screen`]）に渡す。
//! - `/api/catalog`（流れは `/api/flow`）を、開いた時と 1 分ごとに、同じ源の fetch で読む（CSP の `connect-src 'self'`。待つのは 8 秒まで）。
//! - WebGL2 を使えないブラウザでも起きる（絵の代わりに訳を出して一覧の頁へ導き、横の字の一覧は出す）。
//! - 絵を描く所（GPU の context）を失ったら訳を出し、戻ったら描き手を作り直して描き直す。
//! - 選んだ用語は、URL の `#<用語集の名>.<用語の名>` が持つ。開いた時と `hashchange` で読み、星を押した時は URL を替える
//!   （一覧の ◎ と、結ばれた用語の名は、同じ `#…` への link）。pointer の下の星は、名を出して少し大きく描く。
//! - 見方（星図・地図・流れ）は path で決まる。見方を替えるのは、上の帯の tab（ふつうの link。頁を開き直す）。
//! - 描き直す: HTML の字（`page.rs`）と、canvas の絵（`gl.rs`。窓の大きさが替わった時も）。絵は、変わった時だけ描く（動かし続けない）。
//! - 今の状態を、`document.body` の `data-` の欄に書く（`data-state`・`data-lang`・`data-view`・`data-canvas`・`data-sheet`・
//!   `data-glossaries`・`data-terms`・`data-links`・`data-selected`・`data-stars`・`data-lines`・`data-islands`・`data-plots`・`data-lanes`・`data-steps`・`data-pending`・`data-tall`・`data-reel`・`data-quads`。ブラウザの試験が読む）。
//!
//! 聞き手（Closure）は、page の続く間ずっと要るので、`forget` で持ち続ける。
use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Event, HtmlCanvasElement, HtmlElement, MouseEvent};

use crate::flow::{self, Plan};
use crate::gl::Painter;
use crate::list::{flow_labels, labels, map_labels};
use crate::map::{self, Layout};
use crate::page::Page;
use crate::paint::{self, floats, stars};
use crate::state::{Canvas, FETCH_TIMEOUT_MS, Failure, REFRESH_MS, Screen, View};
use crate::words::Lang;

/// 画面とブラウザのつなぎ。
struct Shell {
    screen: Screen,
    page: Page,
    canvas: HtmlCanvasElement,
    /// 絵の描き手。WebGL2 を使えない時と、描く所を失っている間は無い（字の一覧だけを出す）。
    painter: Option<Painter>,
    /// pointer の下の星。
    hover: Option<usize>,
    /// 描いた四角の数。
    quads: usize,
    /// 絵の枠を入れる、縦に送れる入れ物（`#reel`）と、その中で送れる長さを決める物（`#more`。高さを CSSOM で置く）。
    reel: HtmlElement,
    more: HtmlElement,
    /// 流れで、行が見える所へ送り終えた用語（選んだ用語が替わった時に 1 度だけ送る。その後は、使う人が送った所のまま）。
    shown: Option<usize>,
    /// 流れの割り付けの縦の長さと、今の縦の送り（px。流れを描いた時だけ）。
    reeled: Option<(f32, f32)>,
}

type Shared = Rc<RefCell<Shell>>;

/// 画面を起こす。
#[wasm_bindgen]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let doc = window.document().ok_or("no document")?;
    let lang = Lang::from_browser(&window.navigator().language().unwrap_or_default());
    let canvas: HtmlCanvasElement = doc
        .get_element_by_id("screen")
        .ok_or("#screen が無い")?
        .dyn_into()?;
    // WebGL2 を使えなくても、画面は起こす（絵の代わりに訳を出し、字の一覧は出す）。
    let painter = new_painter(&canvas);
    let mut screen = Screen::new(lang, &path());
    screen.select(&hash());
    if painter.is_none() {
        screen.canvas = Canvas::Off;
    }
    let shell = Rc::new(RefCell::new(Shell {
        screen,
        page: Page::find(doc.clone())?,
        canvas: canvas.clone(),
        painter,
        hover: None,
        quads: 0,
        reel: part(&doc, "reel")?,
        more: part(&doc, "more")?,
        shown: None,
        reeled: None,
    }));
    render(&shell);
    reload(&shell);

    // 1 分ごとに読み直す。
    let tick = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || reload(&shell)
    });
    window.set_interval_with_callback_and_timeout_and_arguments_0(
        tick.as_ref().unchecked_ref(),
        REFRESH_MS,
    )?;
    tick.forget();

    // 窓の大きさが替わったら、絵を描き直す。
    let resize = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || paint(&mut shell.borrow_mut())
    });
    window.add_event_listener_with_callback("resize", resize.as_ref().unchecked_ref())?;
    resize.forget();

    // 縦に送った: 送った分だけずらして、絵を描き直す。pointer の下の点は替わるので、指すのをやめる（次に pointer が動いた時に引き直す）。
    let reeled = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || {
            let mut shell = shell.borrow_mut();
            shell.hover = None;
            paint(&mut shell);
        }
    });
    shell
        .borrow()
        .reel
        .add_event_listener_with_callback("scroll", reeled.as_ref().unchecked_ref())?;
    reeled.forget();

    // URL の `#` の後ろが替わった: その用語を選ぶ（空なら、選ぶのをやめる）。
    let picked = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || {
            shell.borrow_mut().screen.select(&hash());
            render(&shell);
        }
    });
    window.add_event_listener_with_callback("hashchange", picked.as_ref().unchecked_ref())?;
    picked.forget();

    // 星を押した: URL の `#` の後ろを、その用語の名に替える（星の無い所なら、空に）。選ぶのは、上の `hashchange`。
    let click = Closure::<dyn FnMut(MouseEvent)>::new({
        let shell = shell.clone();
        move |event: MouseEvent| {
            let fqn = {
                let shell = shell.borrow();
                star_at(&shell, &event)
                    .and_then(|n| Some(shell.screen.sheet()?.terms.get(n)?.fqn.clone()))
                    .unwrap_or_default()
            };
            if let Some(window) = web_sys::window()
                && let Err(error) = window.location().set_hash(&fqn)
            {
                web_sys::console::warn_2(&JsValue::from_str("URL を替えられない"), &error);
            }
        }
    });
    canvas.add_event_listener_with_callback("click", click.as_ref().unchecked_ref())?;
    click.forget();

    // pointer が動いた・出た: 下の星が替わった時だけ、描き直す。
    for (name, inside) in [("mousemove", true), ("mouseleave", false)] {
        let moved = Closure::<dyn FnMut(MouseEvent)>::new({
            let shell = shell.clone();
            move |event: MouseEvent| {
                let mut shell = shell.borrow_mut();
                let hover = inside.then(|| star_at(&shell, &event)).flatten();
                if hover != shell.hover {
                    shell.hover = hover;
                    paint(&mut shell);
                }
            }
        });
        canvas.add_event_listener_with_callback(name, moved.as_ref().unchecked_ref())?;
        moved.forget();
    }

    // 絵を描く所（GPU の context）を失った: 既定の動き（失ったまま）を止めて、戻るのを待つ。
    let lost = Closure::<dyn FnMut(Event)>::new({
        let shell = shell.clone();
        move |event: Event| {
            event.prevent_default();
            {
                let mut shell = shell.borrow_mut();
                shell.painter = None;
                shell.quads = 0;
                shell.screen.canvas = Canvas::Lost;
            }
            render(&shell);
        }
    });
    canvas.add_event_listener_with_callback("webglcontextlost", lost.as_ref().unchecked_ref())?;
    lost.forget();

    // 戻った: 前の shader と buffer は使えないので、描き手を作り直す。
    let restored = Closure::<dyn FnMut()>::new({
        let shell = shell.clone();
        move || {
            {
                let mut shell = shell.borrow_mut();
                shell.painter = new_painter(&shell.canvas);
                shell.screen.canvas = if shell.painter.is_some() {
                    Canvas::On
                } else {
                    Canvas::Off
                };
            }
            render(&shell);
        }
    });
    canvas.add_event_listener_with_callback(
        "webglcontextrestored",
        restored.as_ref().unchecked_ref(),
    )?;
    restored.forget();

    if let Some(body) = doc.body() {
        body.dataset().set("state", "ready")?;
    }
    Ok(())
}

/// 入口の HTML の要素（`#<id>`）。
fn part(doc: &web_sys::Document, id: &str) -> Result<HtmlElement, JsValue> {
    Ok(doc
        .get_element_by_id(id)
        .ok_or_else(|| JsValue::from_str(&format!("#{id} が無い")))?
        .dyn_into()?)
}

/// `canvas` の描き手を作る。作れなければ、訳を console に出して `None`。
fn new_painter(canvas: &HtmlCanvasElement) -> Option<Painter> {
    Painter::new(canvas.clone())
        .inspect_err(|error| {
            web_sys::console::warn_2(&JsValue::from_str("絵を描けない"), error);
        })
        .ok()
}

/// 読む（読み直す）。前の頼みの答えがまだ無くても頼み直し、遅れて届いた古い答えは捨てる。
fn reload(shell: &Shared) {
    let (id, api) = {
        let mut shell = shell.borrow_mut();
        (shell.screen.fetch(), shell.screen.view.api())
    };
    let shell = shell.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let answer = fetch(api).await;
        let used = shell.borrow_mut().screen.answered(id, answer);
        if used {
            render(&shell);
        }
    });
}

/// 同じ源の `url` を、ブラウザの fetch で読む。
async fn fetch(url: &str) -> Result<Vec<u8>, Failure> {
    let unreachable = |error: JsValue| {
        web_sys::console::warn_2(&JsValue::from_str(&format!("{url} が答えない")), &error);
        Failure::Unreachable
    };
    let window = web_sys::window().ok_or(Failure::Unreachable)?;
    // 待つ上限。過ぎたら fetch が断られ、答えが無いと見る。
    let init = web_sys::RequestInit::new();
    init.set_signal(Some(&web_sys::AbortSignal::timeout_with_u32(
        FETCH_TIMEOUT_MS,
    )));
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str_and_init(url, &init))
        .await
        .map_err(unreachable)?
        .dyn_into()
        .map_err(unreachable)?;
    if !response.ok() {
        return Err(Failure::Answered(response.status()));
    }
    let body = JsFuture::from(response.array_buffer().map_err(unreachable)?)
        .await
        .map_err(unreachable)?;
    Ok(js_sys::Uint8Array::new(&body).to_vec())
}

/// 全て描き直す（HTML の字・canvas・`data-` の欄）。
fn render(shared: &Shared) {
    let mut shell = shared.borrow_mut();
    if let Err(error) = shell.page.render(&shell.screen) {
        web_sys::console::error_2(&JsValue::from_str("字を置けない"), &error);
    }
    paint(&mut shell);
}

/// pointer の下の用語（星図なら星、地図なら区画、流れなら点。出来事の場所は、canvas の中の CSS の px）。
fn star_at(shell: &Shell, event: &MouseEvent) -> Option<usize> {
    let (width, height) = shell.painter.as_ref()?.css_size();
    let (x, y) = (event.offset_x() as f32, event.offset_y() as f32);
    match shell.screen.view {
        View::Stars => shell.screen.chart()?.hit(x, y, width, height),
        View::Map => Layout::of(shell.screen.sheet()?, width, height).hit(x, y),
        View::Flow => Plan::of(shell.screen.sheet()?, width, height)
            .scrolled(shell.reel.scroll_top() as f32)
            .hit(x, y),
    }
}

/// canvas と星の名を描き直し、`data-` の欄を書く。
fn paint(shell: &mut Shell) {
    let picked = shell.screen.selected();
    // 答えが替わって、無くなった星は指さない。
    let stars_now = shell.screen.chart().map_or(0, |chart| chart.stars.len());
    shell.hover = shell.hover.filter(|n| *n < stars_now);
    let mut names = Vec::new();
    shell.reeled = None;
    if let Some(painter) = &mut shell.painter {
        let (width, height) = painter.css_size();
        let quads = match (shell.screen.sheet(), shell.screen.chart()) {
            (Some(sheet), Some(chart)) => match shell.screen.view {
                View::Stars => {
                    names = labels(sheet, chart, picked, shell.hover, width, height);
                    stars(chart, picked, shell.hover, width, height)
                }
                View::Map => {
                    let layout = Layout::of(sheet, width, height);
                    names = map_labels(sheet, &layout, picked, shell.hover);
                    paint::map(&layout, picked, shell.hover, |a, b| chart.tied(a, b))
                }
                View::Flow => {
                    let plan = Plan::of(sheet, width, height);
                    // 帯が枠に入りきらない分だけ、縦に送れるようにする。選んだ用語が替わったら、その行が見える所へ送る。
                    let reach = plan.reach(height);
                    if let Err(error) = shell
                        .more
                        .style()
                        .set_property("height", &format!("{reach:.0}px"))
                    {
                        web_sys::console::warn_2(&JsValue::from_str("縦に送れない"), &error);
                    }
                    if picked != shell.shown {
                        shell.shown = picked;
                        if let Some(term) = picked {
                            let to = plan.reveal(term, shell.reel.scroll_top() as f32, reach);
                            shell.reel.set_scroll_top(to.round() as i32);
                        }
                    }
                    let scroll = (shell.reel.scroll_top() as f32).clamp(0.0, reach);
                    shell.reeled = Some((plan.tall, scroll));
                    let plan = plan.scrolled(scroll);
                    names = flow_labels(sheet, &plan, picked, shell.hover, shell.screen.lang);
                    paint::flow(&plan, picked, shell.hover, |n| {
                        sheet.steps.get(n).is_some_and(|step| step.deleted)
                    })
                }
            },
            _ => Vec::new(),
        };
        let ratio = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
        painter.load(&floats(&quads), ratio);
        painter.draw(js_sys::Date::now() / 1000.0);
        shell.quads = quads.len();
    }
    if let Err(error) = shell.page.labels(&names) {
        web_sys::console::error_2(&JsValue::from_str("星の名を置けない"), &error);
    }
    // 星の上では、押せる印の pointer にする（見た目は style の file）。
    let point = if shell.hover.is_some() { "point" } else { "" };
    shell.canvas.set_class_name(point);
    write(shell);
}

/// 今の path（`location.pathname`）。
fn path() -> String {
    web_sys::window()
        .and_then(|window| window.location().pathname().ok())
        .unwrap_or_default()
}

/// URL の `#` の後ろ（`location.hash`。頭の `#` は、受ける側が外す）。
fn hash() -> String {
    web_sys::window()
        .and_then(|window| window.location().hash().ok())
        .unwrap_or_default()
}

/// 今の状態を、`document.body` の `data-` の欄に書く。
fn write(shell: &Shell) {
    let Some(body) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.body())
    else {
        return;
    };
    let status = shell.screen.status();
    let quads = shell.quads.to_string();
    let chart = shell.screen.chart();
    let count = |n: Option<usize>| n.map(|n| n.to_string()).unwrap_or_default();
    let (stars, lines) = (
        count(chart.map(|c| c.stars.len())),
        count(chart.map(|c| c.lines.len())),
    );
    let lands = shell.screen.sheet().map(map::counts);
    let (islands, plots) = (count(lands.map(|l| l.0)), count(lands.map(|l| l.1)));
    // 流れの数は、流れの答え（`/api/flow`）を読む見方でだけ書く。
    let flows = shell
        .screen
        .sheet()
        .filter(|_| shell.screen.view == View::Flow)
        .map(flow::counts);
    let (lanes, steps, pending) = (
        count(flows.map(|f| f.0)),
        count(flows.map(|f| f.1)),
        count(flows.map(|f| f.2)),
    );
    // 流れの縦の長さと、今の縦の送り（CSS の px）。
    let (tall, reel) = (
        shell
            .reeled
            .map(|r| format!("{:.0}", r.0))
            .unwrap_or_default(),
        shell
            .reeled
            .map(|r| format!("{:.0}", r.1))
            .unwrap_or_default(),
    );
    let data = body.dataset();
    for (name, value) in [
        ("lang", status.lang),
        ("view", status.view),
        ("canvas", status.canvas),
        ("sheet", status.sheet),
        ("glossaries", status.glossaries.as_str()),
        ("terms", status.terms.as_str()),
        ("links", status.links.as_str()),
        ("selected", status.selected.as_str()),
        ("stars", stars.as_str()),
        ("lines", lines.as_str()),
        ("islands", islands.as_str()),
        ("plots", plots.as_str()),
        ("lanes", lanes.as_str()),
        ("steps", steps.as_str()),
        ("pending", pending.as_str()),
        ("tall", tall.as_str()),
        ("reel", reel.as_str()),
        ("quads", quads.as_str()),
    ] {
        if let Err(error) = data.set(name, value) {
            web_sys::console::warn_2(
                &JsValue::from_str(&format!("data-{name} を書けない")),
                &error,
            );
        }
    }
}
