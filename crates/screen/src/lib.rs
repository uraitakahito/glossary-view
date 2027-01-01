//! glossary-view の絵の画面。WebAssembly にして、server が配る。
//!
//! 見方は path で決まる（[`state::View`]。今は星図 `/stars` だけ）。どの見方にも、上の帯（名と版・一覧への link・見方の tab）と、
//! 横の字の一覧（用語集ごとの用語。用語の頁への link）を出す。一覧は HTML の字なので、絵（canvas）が無くても
//! 全ての用語を読めて、選べて、ブラウザの検索で引ける。
//!
//! - [`list`]: 一覧の中身（`/api/catalog` の答えから、節と行の字を組む）。[`paint`]: GPU で描く物の一覧と色。
//! - [`state`]: 画面の状態（見方・読みの頼みと答え・`data-` の欄）。[`words`]: 字（日本語と英語の小さな表）。
//! - wasm の時だけ: `web`（ブラウザの入口 `start`・fetch・出来事）・`page`（HTML の字）・`gl`（WebGL2）。
//!
//! 見方ごとの絵は、まだ無い。今の絵は下地（用語 1 つを光 1 つにして、用語集の色で並べた物）。
#[cfg(target_arch = "wasm32")]
mod gl;
pub mod list;
#[cfg(target_arch = "wasm32")]
mod page;
pub mod paint;
pub mod state;
#[cfg(target_arch = "wasm32")]
mod web;
pub mod words;
