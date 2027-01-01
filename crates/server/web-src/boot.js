// 絵の画面（WebAssembly）を起こす。screen.js と screen_bg.wasm は、crates/screen を build した物（ci/build-web.sh）。
// 起こせなかった時（まだ build されていない・ブラウザが WebAssembly を使えない など）は、訳を出して一覧の頁へ導き、
// body の data-state を error にする。
import init, { start } from './screen.js';

try {
  await init();
  start();
} catch (error) {
  console.error(error);
  document.getElementById('main').hidden = true;
  const message = document.getElementById('message');
  message.textContent = `絵の画面を起こせません / Cannot start the screen: ${error?.message ?? error} `;
  const link = document.createElement('a');
  link.href = '/';
  link.textContent = '一覧 / List';
  message.append(link);
  message.hidden = false;
  document.body.dataset.state = 'error';
}
