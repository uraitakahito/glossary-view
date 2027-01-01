//! glossary-view の絵の画面。WebAssembly にして、server が配る。
//!
//! 見方は path で決まる（[`state::View`]。星図 `/stars`・地図 `/map`・流れ `/flow`）。どの見方にも、上の帯（名とバージョン・一覧への link・見方の tab）と、
//! 横の字の一覧（用語集ごとの用語。用語の頁への link）を出す。一覧は HTML の字なので、絵（canvas）が無くても
//! 全ての用語を読めて、選べて、ブラウザの検索で引ける。
//!
//! - [`list`]: 一覧の中身（`/api/catalog` の答えから、節と行と、選んだ用語の字を組む）。[`stars`]: 星図の配置（星の場所と線）。[`map`]: 地図の割り付け（島と区画）。[`flow`]: 流れの割り付け（帯と点と目盛り）。
//!   [`paint`]: GPU で描く物の一覧と色。
//! - [`state`]: 画面の状態（見方・読みの頼みと答え・`data-` の欄）。[`words`]: 字（日本語と英語の小さな表）。
//! - wasm の時だけ: `web`（ブラウザの入口 `start`・fetch・出来事）・`page`（HTML の字）・`gl`（WebGL2）。
//!
//! 星図は、用語を星、説明の中の用語への link を線に描く。星（か、一覧の ◎）を選ぶと、結ばれた星が光り、横に説明と結びが出る。
//! 地図は、用語集を島、用語を区画に描く（広さは説明の長さ、色は新しさ）。
//! 流れは、横を時間にして、バージョンの上がりを点、承認待ちの提案を大きな光に描く（`/api/flow` を読む）。
//! 選んだ用語は URL の `#<用語集の名>.<用語の名>` に持つ（その URL を開けば、同じ用語が選ばれる。見方を替えても持って行く）。
pub mod flow;
#[cfg(target_arch = "wasm32")]
mod gl;
pub mod list;
pub mod map;
#[cfg(target_arch = "wasm32")]
mod page;
pub mod paint;
pub mod stars;
pub mod state;
#[cfg(target_arch = "wasm32")]
mod web;
pub mod words;
