// glossary-server の代わり（手元で画面を試す時・ブラウザの試験・公開する写しを撮る時だけが使う。作り物の用語）。答えは、定義
// （model/glossary-server/）の restJson1 の形で、glossary-view が読む操作だけに答える（ほかのパスは 404、GET でなければ 405）:
//   GET /healthz                       ok
//   GET /api/glossaries                用語集 3 つ（1 つは用語が無い）
//   GET /api/glossaries/<名>/terms     その用語集の用語（合わせて 8 つ。説明の中の link で、7 本の結び。今の版になった時刻は、
//                                      「なべ」がいちばん古く、「垣根」がいちばん新しい）
// 一覧は、引数 maxResults と nextToken（次の物の番号の字）で 1 ページずつ返す。
// 本物と同じく、Host が 127.0.0.1・localhost（port は問わない）でない要求は 403 で断る。
//   STUB_LISTEN  待ち受ける所（既定は 127.0.0.1:0。取れた port を、起きた行 `listen=127.0.0.1:<port>` に出す）
// 使い方: node e2e/stub.mjs
import { createServer } from 'node:http';

const UPDATED = '2026-12-26T00:00:00Z';

const glossary = (name, displayName, description) => ({ name, displayName, description, revision: 1, updatedAt: UPDATED });
const GLOSSARIES = [
  glossary('example-kitchen', '見本の台所', '作り物の用語集。台所の言葉。'),
  glossary('example-garden', '見本の庭', '作り物の用語集。庭の言葉。'),
  glossary('example-empty', '見本の空', '作り物の用語集。用語はまだ無い。'),
];

const term = (fqn, displayName, description, synonyms = [], updatedAt = UPDATED) => {
  const [glossaryName, name] = fqn.split('.');
  return {
    fullyQualifiedName: fqn, glossary: glossaryName, name, displayName, description, synonyms,
    status: 'Approved', version: '0.1', updatedAt,
  };
};
const TERMS = [
  term('example-kitchen.kettle', 'やかん', '湯を沸かす道具。[こんろ](/glossary/example-kitchen.stove) に載せる。', ['湯沸かし']),
  term('example-kitchen.stove', 'こんろ', '火を使う台。[なべ](/glossary/example-kitchen.pot) と [やかん](/glossary/example-kitchen.kettle) を載せる。'),
  term('example-kitchen.pot', 'なべ', '煮る道具。\n\n- 深い物\n- 浅い物', [], '2026-12-20T00:00:00Z'),
  term('example-kitchen.ladle', 'おたま', '[なべ](/glossary/example-kitchen.pot) から汁をすくう道具。'),
  term('example-kitchen.herb', '香草', '料理に足す草。[庭の畝](/glossary/example-garden.bed) で育てる。'),
  term('example-garden.bed', '畝', '土を盛った列。[じょうろ](/glossary/example-garden.watering-can) で水をやる。'),
  term('example-garden.watering-can', 'じょうろ', '水をやる道具。[やかん](/glossary/example-kitchen.kettle) に形が似ている。'),
  term('example-garden.fence', '垣根', '庭を囲う物。ほかの用語への link は無い。', [], '2026-12-30T00:00:00Z'),
];

function send(response, status, body, kind) {
  const headers = { 'content-type': 'application/json' };
  if (kind) headers['x-amzn-errortype'] = kind;
  response.writeHead(status, headers);
  response.end(JSON.stringify(body));
}

const error = (response, status, kind, message) => send(response, status, { message }, kind);

/** 一覧の 1 ページ。 */
function page(response, url, key, all) {
  const asked = Number(url.searchParams.get('maxResults') ?? all.length);
  const from = Number(url.searchParams.get('nextToken') ?? 0);
  if (!Number.isInteger(asked) || asked < 1 || !Number.isInteger(from) || from < 0) {
    return error(response, 400, 'ValidationException', '読めない引数');
  }
  const until = Math.min(all.length, from + asked);
  const body = { [key]: all.slice(from, until) };
  if (until < all.length) body.nextToken = String(until);
  return send(response, 200, body);
}

const [host, port] = (process.env.STUB_LISTEN ?? '127.0.0.1:0').split(':');

const server = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  const asking = (request.headers.host ?? '').replace(/:\d+$/, '');
  if (asking !== '127.0.0.1' && asking !== 'localhost') {
    return error(response, 403, 'Forbidden', 'Host は 127.0.0.1 か localhost だけを受ける');
  }
  if (request.method !== 'GET') return error(response, 405, 'MethodNotAllowed', 'GET だけ');
  if (url.pathname === '/healthz') {
    return send(response, 200, { status: 'ok', version: '0.0.0', now: new Date().toISOString() });
  }
  if (url.pathname === '/api/glossaries') return page(response, url, 'glossaries', GLOSSARIES);
  const terms = /^\/api\/glossaries\/([a-z0-9-]+)\/terms$/.exec(url.pathname);
  if (terms) {
    if (!GLOSSARIES.some((g) => g.name === terms[1])) return error(response, 404, 'NotFound', '無い用語集');
    return page(response, url, 'terms', TERMS.filter((t) => t.glossary === terms[1]));
  }
  return error(response, 404, 'NotFound', '無いパス');
});

server.listen(Number(port), host, () => {
  const address = server.address();
  // 起きた行。port の後に空白を置く。
  console.log(`stub listen=${address.address}:${address.port} ready`);
});
