// 画面を、本物の glossary-view-server を相手に、作り物の上流（stub.mjs。用語集 3 つ・用語 8 つ・結び 7 本）を読ませて、
// 本物のブラウザで開く。
// - 一覧と用語の頁は、server が組んだ HTML。script は持たない。
// - 絵の画面（/stars・/map・/flow）の字は HTML なので、一覧の行は DOM の要素として引ける。絵は canvas（WebGL2）なので、画面が
//   `document.body` に書く `data-` の欄（crates/screen/src/web.rs の write）を見る。
import { expect, test } from '@playwright/test';
import { body, collectProblems, openReady } from './helpers';

const group = (id: string) => `#list section[data-group="${id}"]`;

test('一覧の頁は script 無しで出て、用語の頁と、説明の中の link でほかの用語へ移れる（console の誤りと CSP の違反は 0）', async ({ page }) => {
  const problems = collectProblems(page);
  await page.goto('/');
  await expect(page).toHaveTitle('用語集 - glossary-view');
  await expect(page.locator('script')).toHaveCount(0);
  await expect(page.locator('main section')).toHaveCount(3);
  await expect(page.locator('main a[href^="/glossary/"]')).toHaveCount(8);
  await page.locator('main a[href="/glossary/example-kitchen.kettle"]').click();
  await expect(page).toHaveURL(/\/glossary\/example-kitchen\.kettle$/);
  await expect(page.locator('h1')).toHaveText('やかん');
  // 用語の頁から、星図でその用語を選んで開ける。
  await expect(page.locator('a.on-stars')).toHaveAttribute('href', '/stars#example-kitchen.kettle');
  await expect(page.locator('a.on-map')).toHaveAttribute('href', '/map#example-kitchen.kettle');
  await expect(page.locator('a.on-flow')).toHaveAttribute('href', '/flow#example-kitchen.kettle');
  // 説明の中の link は、同じ画面の用語の頁へ移る。
  await page.locator('main a[href="/glossary/example-kitchen.stove"]').first().click();
  await expect(page.locator('h1')).toHaveText('こんろ');
  // 探す欄。
  await page.locator('input[name="q"]').fill('じょうろ');
  await page.locator('button[type="submit"]').click();
  await expect(page).toHaveURL(/\/\?q=/);
  await expect(page.locator('main a[href="/glossary/example-garden.watering-can"]')).toHaveCount(1);
  // 上の帯から、星図へ。
  await page.locator('header nav.views a[href="/stars"]').click();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  expect(problems).toEqual([]);
});

test('星図は /api/catalog を読み、WebGL2 で星と線を描き、横の一覧に全ての用語を出す（console の誤りと CSP の違反は 0）', async ({ page, request }) => {
  const problems = collectProblems(page);
  const sheet = await (await request.get('/api/catalog')).json();
  expect([sheet.glossaries.length, sheet.terms.length, sheet.links.length]).toEqual([3, 8, 7]);
  await openReady(page, '/stars');
  await expect(page).toHaveTitle('glossary-view');
  await expect(body(page)).toHaveAttribute('data-view', 'stars');
  await expect(body(page)).toHaveAttribute('data-lang', 'ja');
  await expect(body(page)).toHaveAttribute('data-canvas', 'on');
  await expect(body(page)).toHaveAttribute('data-sheet', 'ready');
  await expect(body(page)).toHaveAttribute('data-glossaries', '3');
  await expect(body(page)).toHaveAttribute('data-terms', '8');
  await expect(body(page)).toHaveAttribute('data-links', '7');
  // 絵: 用語 1 つが星 1 つ、結ばれた組が線 1 本（互いに指し合う「やかん」と「こんろ」は 1 本）。選んでいない。
  await expect(body(page)).toHaveAttribute('data-stars', '8');
  await expect(body(page)).toHaveAttribute('data-lines', '6');
  await expect(body(page)).toHaveAttribute('data-quads', '14');
  await expect(body(page)).toHaveAttribute('data-selected', '');
  // 星の名: 選んでいない時は、指される星（名の順）。
  await expect(page.locator('#labels .label')).toHaveText(['畝', 'じょうろ', 'やかん', 'なべ', 'こんろ']);
  await expect(page.locator('#list .hint')).toContainText('星か、一覧の ◎ を押すと');
  await expect(page.locator('#list .detail')).toHaveCount(0);
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
  await expect(page.locator('#no-canvas')).toBeHidden();
  await expect(page.locator('#note')).toBeHidden();
  // 上の帯: 一覧への link と、見方の tab。
  await expect(page.locator('#band nav.views a')).toHaveText(['一覧', '星図', '地図', '流れ']);
  await expect(page.locator('#band a[data-view="stars"]')).toHaveAttribute('aria-current', 'page');
  // 一覧の節（用語集の名の順）と、数。
  expect(await page.locator('#list section').evaluateAll((all) => all.map((s) => (s as HTMLElement).dataset.group))).toEqual([
    'example-empty', 'example-garden', 'example-kitchen',
  ]);
  await expect(page.locator(`${group('example-kitchen')} h2`)).toHaveText('見本の台所5');
  await expect(page.locator(`${group('example-garden')} .row .name`)).toHaveText(['畝', '垣根', 'じょうろ']);
  await expect(page.locator(`${group('example-empty')} .empty`)).toHaveText('この用語集に、用語はまだありません。');
  await expect(page.locator(`${group('example-kitchen')} .row .sub`).first()).toHaveText('料理に足す草。庭の畝 で育てる。');
  const contexts = await page.locator('canvas#screen').evaluate((canvas: HTMLCanvasElement) => ({
    webgl2: canvas.getContext('webgl2') !== null,
    width: canvas.width > 0 && canvas.height > 0,
    label: canvas.getAttribute('aria-label'),
  }));
  expect(contexts).toEqual({ webgl2: true, width: true, label: expect.stringContaining('星図') });
  // 一覧の行から、用語の頁へ。
  await page.locator(`${group('example-garden')} .row .name`).first().click();
  await expect(page).toHaveURL(/\/glossary\/example-garden\.bed$/);
  await expect(page.locator('h1')).toHaveText('畝');
  expect(problems).toEqual([]);
});

test('用語を選ぶと、結ばれた星と線が光り、横に説明と結びが出る（選んだ用語は URL の # が持つ）', async ({ page }) => {
  const problems = collectProblems(page);
  // 用語を選んだ URL で開く。
  await openReady(page, '/stars#example-kitchen.kettle');
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.kettle');
  // 選んだ星に光を 1 つ重ねる。
  await expect(body(page)).toHaveAttribute('data-quads', '15');
  const detail = page.locator('#list .detail');
  await expect(detail).toHaveAttribute('data-detail', 'example-kitchen.kettle');
  await expect(detail.locator('h2')).toHaveText('やかん');
  await expect(detail.locator('.from')).toHaveText('見本の台所example-kitchen.kettle');
  await expect(detail.locator('.excerpt')).toHaveText('湯を沸かす道具。こんろ に載せる。');
  await expect(detail.locator('a.open')).toHaveAttribute('href', '/glossary/example-kitchen.kettle');
  await expect(detail.locator('.points-to a')).toHaveText(['こんろ']);
  await expect(detail.locator('.pointed-by a')).toHaveText(['じょうろ', 'こんろ']);
  await expect(page.locator('#list .hint')).toHaveCount(0);
  await expect(page.locator('#list .row[aria-current="true"] .name')).toHaveText(['やかん']);
  // 星の名: 選んだ星と、結ばれた星。
  await expect(page.locator('#labels .label')).toHaveText(['じょうろ', 'やかん', 'こんろ']);
  await expect(page.locator('#labels .label.on')).toHaveText(['やかん']);
  // 結ばれた用語の名を押すと、その用語を選ぶ。
  await detail.locator('.points-to a').click();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.stove');
  await expect(page).toHaveURL(/\/stars#example-kitchen\.stove$/);
  await expect(detail.locator('.points-to a')).toHaveText(['やかん', 'なべ']);
  // 一覧の ◎ で選ぶ（結びの無い用語）。
  await page.locator(`${group('example-garden')} .row`).nth(1).locator('a.pick').click();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-garden.fence');
  await expect(detail.locator('h2')).toHaveText('垣根');
  await expect(detail.locator('.empty')).toHaveText('結ばれた用語はありません。');
  await expect(page.locator('#labels .label')).toHaveText(['垣根']);
  // 星を押して選ぶ: 星は、名のすぐ上（名の真ん中の上）に在る。
  const star = async (name: string) => {
    const box = (await page.locator('#labels .label', { hasText: name }).boundingBox())!;
    return { x: box.x + box.width / 2, y: box.y - 8 };
  };
  const fence = await star('垣根');
  await page.goBack();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.stove');
  const kettle = await star('やかん');
  await page.mouse.click(kettle.x, kettle.y);
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.kettle');
  await expect(detail.locator('h2')).toHaveText('やかん');
  // 星の無い所を押すと、選ぶのをやめる。
  await page.locator('canvas#screen').click({ position: { x: 3, y: 3 } });
  await expect(body(page)).toHaveAttribute('data-selected', '');
  await expect(body(page)).toHaveAttribute('data-quads', '14');
  await expect(page.locator('#list .detail')).toHaveCount(0);
  // pointer を星に載せると、名が出て、押せる印になる。
  await expect(page.locator('#labels .label')).toHaveCount(5);
  await page.mouse.move(fence.x, fence.y);
  await expect(page.locator('#labels .label')).toHaveCount(6);
  await expect(page.locator('#labels .label', { hasText: '垣根' })).toHaveCount(1);
  await expect(page.locator('canvas#screen')).toHaveClass('point');
  await page.mouse.move(fence.x, 2);
  await expect(page.locator('#labels .label')).toHaveCount(5);
  // 「選ぶのをやめる」でも、やめられる。
  await page.mouse.click(kettle.x, kettle.y);
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.kettle');
  await detail.locator('a.clear').click();
  await expect(body(page)).toHaveAttribute('data-selected', '');
  // 答えに無い名の URL は、選んでいないと見る。
  await openReady(page, '/stars#example-kitchen.none');
  await expect(body(page)).toHaveAttribute('data-sheet', 'ready');
  await expect(body(page)).toHaveAttribute('data-selected', '');
  expect(problems).toEqual([]);
});

test('地図は、用語集を島、用語を区画に描き、選んだ用語を星図へ持って行ける', async ({ page }) => {
  const problems = collectProblems(page);
  // 一覧の頁の上の帯から、地図へ。
  await page.goto('/');
  await page.locator('header nav.views a[href="/map"]').click();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-view', 'map');
  await expect(body(page)).toHaveAttribute('data-canvas', 'on');
  await expect(body(page)).toHaveAttribute('data-sheet', 'ready');
  // 絵: 用語の在る用語集 1 つが島 1 つ、用語 1 つが区画 1 つ。
  await expect(body(page)).toHaveAttribute('data-islands', '2');
  await expect(body(page)).toHaveAttribute('data-plots', '8');
  await expect(body(page)).toHaveAttribute('data-quads', '10');
  await expect(page.locator('#band a[data-view="map"]')).toHaveAttribute('aria-current', 'page');
  await expect(page.locator('canvas#screen')).toHaveAttribute('aria-label', /^地図。/);
  // 名: 島の名（用語集の名の順）と、区画の名（用語の名の順）。
  await expect(page.locator('#labels .label.isle')).toHaveText(['見本の庭', '見本の台所']);
  await expect(page.locator('#labels .label.plot')).toHaveText(['畝', '垣根', 'じょうろ', '香草', 'やかん', 'おたま', 'なべ', 'こんろ']);
  await expect(page.locator('#list .hint')).toContainText('区画か、一覧の ◎ を押すと');
  await expect(page.locator('#list .legend')).toHaveText('古い新しい');
  await expect(page.locator('#list .row')).toHaveCount(8);
  // 区画は、自分の島の内に在る（名の真ん中で見る）。
  const middle = async (selector: string, name: string) => {
    const box = (await page.locator(selector, { hasText: name }).boundingBox())!;
    return { x: box.x + box.width / 2, y: box.y + box.height / 2, box };
  };
  const [garden, kitchen, kettle, fence] = [
    await middle('#labels .label.isle', '見本の庭'), await middle('#labels .label.isle', '見本の台所'),
    await middle('#labels .label.plot', 'やかん'), await middle('#labels .label.plot', '垣根'),
  ];
  // 島は、名の順に左上から並ぶ（庭が先）。
  expect(garden.box.x < kitchen.box.x || garden.box.y < kitchen.box.y).toBe(true);
  // 区画を押して選ぶ。
  await page.mouse.click(kettle.x, kettle.y);
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.kettle');
  await expect(page).toHaveURL(/\/map#example-kitchen\.kettle$/);
  await expect(body(page)).toHaveAttribute('data-quads', '11');
  await expect(page.locator('#list .detail h2')).toHaveText('やかん');
  await expect(page.locator('#list .detail .pointed-by a')).toHaveText(['じょうろ', 'こんろ']);
  await expect(page.locator('#labels .label.plot.on')).toHaveText(['やかん']);
  // pointer を区画に載せると、押せる印になる。
  await page.mouse.move(fence.x, fence.y);
  await expect(page.locator('canvas#screen')).toHaveClass('point');
  // 島の名の帯と、海を押すと、選ぶのをやめる。
  await page.mouse.click(kitchen.x, kitchen.y);
  await expect(body(page)).toHaveAttribute('data-selected', '');
  await expect(body(page)).toHaveAttribute('data-quads', '10');
  // 一覧の ◎ で選び、tab で星図へ移ると、選んだ用語を持って行く。
  await page.locator(`${group('example-garden')} .row`).nth(1).locator('a.pick').click();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-garden.fence');
  await expect(page.locator('#band a[data-view="stars"]')).toHaveAttribute('href', '/stars#example-garden.fence');
  await page.locator('#band a[data-view="stars"]').click();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-view', 'stars');
  await expect(body(page)).toHaveAttribute('data-selected', 'example-garden.fence');
  await expect(page.locator('#list .legend')).toHaveCount(0);
  // 選んだ URL で地図を開く。
  await openReady(page, '/map#example-kitchen.stove');
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.stove');
  await expect(page.locator('#labels .label.plot.on')).toHaveText(['こんろ']);
  expect(problems).toEqual([]);
});

test('流れは /api/flow を読み、バージョンの上がりを点、承認待ちの提案を光に描く（横は時間）', async ({ page, request }) => {
  const problems = collectProblems(page);
  const flow = await (await request.get('/api/flow')).json();
  expect([flow.terms.length, flow.steps.length, flow.pending.length]).toEqual([8, 9, 2]);
  // 一覧の頁の上の帯から、流れへ。
  await page.goto('/');
  await page.locator('header nav.views a[href="/flow"]').click();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-view', 'flow');
  await expect(body(page)).toHaveAttribute('data-canvas', 'on');
  await expect(body(page)).toHaveAttribute('data-sheet', 'ready');
  // 絵: 用語の在る用語集 1 つが帯 1 本、バージョン 1 つが点 1 つ、承認待ちの提案 1 つが光 1 つ（四角は 2 つずつ）。
  // 四角: 帯 2・用語の行の線 2（点が 2 つ在る「垣根」と「やかん」）・バージョン 9・提案 2 × 2・同じ時刻の線 1（同じ時刻のバージョンが 7 つ）。
  await expect(body(page)).toHaveAttribute('data-lanes', '2');
  await expect(body(page)).toHaveAttribute('data-steps', '9');
  await expect(body(page)).toHaveAttribute('data-pending', '2');
  await expect(body(page)).toHaveAttribute('data-quads', '18');
  await expect(page.locator('#band a[data-view="flow"]')).toHaveAttribute('aria-current', 'page');
  await expect(page.locator('canvas#screen')).toHaveAttribute('aria-label', /^流れ。/);
  // 字: 帯の名（用語集の名の順）と、時刻の目盛り（時刻ごとに 1 つ。右の端に近い 2027-01-02 は、字が重なるので間引く）。
  await expect(page.locator('#labels .label.isle')).toHaveText(['見本の庭', '見本の台所']);
  const ticks = page.locator('#labels .label.tick');
  await expect(ticks).toHaveText(['2026-12-20', '2026-12-26', '2026-12-30', '2027-01-03']);
  // 横の一覧の頭: 案内・点の見方と数・承認待ちの提案（出した順。今の用語に無い用語への提案は、選ぶ link を持たない）。
  await expect(page.locator('#list .hint')).toContainText('点か、一覧の ◎ を押すと');
  await expect(page.locator('#list .legend .step')).toHaveText('バージョン 9');
  await expect(page.locator('#list .legend .wait')).toHaveText('承認待ちの提案 2');
  await expect(page.locator('#list .waits li')).toHaveCount(2);
  await expect(page.locator('#list .waits li').nth(0)).toContainText('やかん');
  await expect(page.locator('#list .waits li').nth(0)).toContainText('見本の台所 · 直し · 2027-01-02 00:00 UTC');
  await expect(page.locator('#list .waits li').nth(1)).toContainText('見本の庭 · 新しい用語 · 2027-01-03 00:00 UTC');
  await expect(page.locator('#list .waits li a')).toHaveCount(1);
  await expect(page.locator('#list .row')).toHaveCount(8);
  // 承認待ちの提案の用語を選ぶ: 点の下にバージョンと「承認待ち」、横にバージョンの履歴と提案。
  await page.locator('#list .waits li a').click();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.kettle');
  await expect(page).toHaveURL(/\/flow#example-kitchen\.kettle$/);
  await expect(page.locator('#labels .label.on')).toHaveText(['0.1', '承認待ち']);
  await expect(page.locator('#list .detail h2')).toHaveText('やかん');
  await expect(page.locator('#list .detail .waiting li')).toHaveText(['直し · 2027-01-02 00:00 UTC']);
  await expect(page.locator('#list .detail .versions li')).toHaveText(['0.12026-12-26 00:00 UTC · 取り込み']);
  // 絵の点を押して選ぶ: 「垣根」のいちばん新しいバージョン（バージョンの字の上が、その点）。
  await page.locator(`${group('example-garden')} .row`).nth(1).locator('a.pick').click();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-garden.fence');
  await expect(page.locator('#labels .label.on')).toHaveText(['0.1', '0.2']);
  await expect(page.locator('#list .detail .versions li')).toHaveText([
    '0.22026-12-30 00:00 UTC · 提案', '0.12026-12-26 00:00 UTC · 取り込み',
  ]);
  const newest = (await page.locator('#labels .label.on', { hasText: '0.2' }).boundingBox())!;
  const dot = { x: newest.x + newest.width / 2, y: newest.y - 8 };
  await page.locator('#list .detail a.clear').click();
  await expect(body(page)).toHaveAttribute('data-selected', '');
  await page.mouse.move(dot.x, dot.y);
  await expect(page.locator('canvas#screen')).toHaveClass('point');
  await expect(page.locator('#labels .label', { hasText: '垣根' })).toHaveCount(1);
  await page.mouse.click(dot.x, dot.y);
  await expect(body(page)).toHaveAttribute('data-selected', 'example-garden.fence');
  // tab で地図へ移ると、選んだ用語を持って行く（地図は /api/catalog を読むので、流れの数は出ない）。
  await page.locator('#band a[data-view="map"]').click();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-view', 'map');
  await expect(body(page)).toHaveAttribute('data-selected', 'example-garden.fence');
  await expect(body(page)).toHaveAttribute('data-steps', '');
  await expect(page.locator('#list .waits')).toHaveCount(0);
  await expect(page.locator('#list .detail .versions')).toHaveCount(0);
  expect(problems).toEqual([]);
});

test('流れは、帯が枠に入りきらなければ、行の高さを保って縦に送れる（選んだ用語の行は、見える所へ送る）', async ({ page }) => {
  const problems = collectProblems(page);
  // 低い窓: 行 9 本（用語 8 つと、用語の無い提案の行）が、絵の枠に入りきらない。
  await page.setViewportSize({ width: 1200, height: 260 });
  await openReady(page, '/flow');
  await expect(body(page)).toHaveAttribute('data-sheet', 'ready');
  const reel = page.locator('#reel');
  const sizes = async () => {
    const frame = await reel.evaluate((e) => [e.clientHeight, e.scrollHeight, e.scrollTop]);
    const data = await page.locator('body').evaluate((e) => [Number(e.dataset.tall), Number(e.dataset.reel)]);
    return { frame: frame[0], long: frame[1], at: frame[2], tall: data[0], reel: data[1] };
  };
  const first = await sizes();
  // 割り付けは枠より縦に長く、その長さだけ送れる。まだ送っていない。
  expect(first.tall).toBeGreaterThan(first.frame);
  expect(first.long).toBe(first.tall);
  expect([first.at, first.reel]).toEqual([0, 0]);
  // 上の帯（見本の庭）の名が、頭に出ている。目盛りは、下の端に在る。
  await expect(page.locator('#labels .label.isle').first()).toHaveText('見本の庭');
  const tick = (await page.locator('#labels .label.tick').first().boundingBox())!;
  // wheel で下へ送る: 送った分だけ絵がずれ、下の帯の名が出る。目盛りは動かない。
  const stage = (await page.locator('canvas#screen').boundingBox())!;
  await page.mouse.move(stage.x + stage.width / 2, stage.y + stage.height / 2);
  await page.mouse.wheel(0, 1000);
  await expect(body(page)).toHaveAttribute('data-reel', String(first.tall - first.frame));
  await expect(page.locator('#labels .label.isle').last()).toHaveText('見本の台所');
  expect((await page.locator('#labels .label.tick').first().boundingBox())!.y).toBe(tick.y);
  // 上の帯の用語（畝）を横の一覧で選ぶ: その行が見える所へ戻り、バージョンの字が出る。
  await page.locator(`${group('example-garden')} .row`).first().locator('a.pick').click();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-garden.bed');
  await expect(body(page)).toHaveAttribute('data-reel', '0');
  await expect(page.locator('#labels .label.on')).toHaveText(['0.1']);
  // 下の帯の終わりの用語（こんろ）を選ぶ: 下へ送る。
  await page.locator(`${group('example-kitchen')} .row`).last().locator('a.pick').click();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.stove');
  expect((await sizes()).reel).toBeGreaterThan(0);
  await expect(page.locator('#labels .label.on')).toHaveText(['0.1']);
  expect(problems).toEqual([]);
});

test('英語のブラウザでは、字が英語になる', async ({ browser }) => {
  const context = await browser.newContext({ locale: 'en-US' });
  const page = await context.newPage();
  const problems = collectProblems(page);
  await openReady(page, '/stars');
  await expect(body(page)).toHaveAttribute('data-lang', 'en');
  await expect(page.locator('#band nav.views a')).toHaveText(['List', 'Star map', 'Map', 'Timeline']);
  await expect(page.locator('#licenses')).toHaveText('Third-party licenses');
  await expect(page.locator('#list .hint')).toContainText('Click a star');
  expect(problems).toEqual([]);
  await context.close();
});

test('WebGL2 を使えないブラウザでは、訳を出して一覧の頁へ導き、横の一覧は出す', async ({ page }) => {
  const problems = collectProblems(page);
  // WebGL2 を使えないブラウザの代わり: canvas が webgl2 の context を渡さない。
  await page.addInitScript(() => {
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, kind: string, ...rest: unknown[]) {
      if (kind === 'webgl2') return null;
      return (original as (...args: unknown[]) => unknown).call(this, kind, ...rest);
    } as typeof original;
  });
  await openReady(page, '/stars');
  await expect(body(page)).toHaveAttribute('data-canvas', 'off');
  await expect(body(page)).toHaveAttribute('data-sheet', 'ready');
  await expect(body(page)).toHaveAttribute('data-quads', '0');
  await expect(page.locator('#labels')).toBeHidden();
  await expect(page.locator('#no-canvas')).toBeVisible();
  await expect(page.locator('#no-canvas')).toContainText('WebGL2 を使えない');
  await expect(page.locator('canvas#screen')).toBeHidden();
  // 横の一覧は、そのまま読める。一覧の ◎ で選べば、説明と結びも出る。
  await expect(page.locator('#list .row')).toHaveCount(8);
  await page.locator(`${group('example-kitchen')} .row`).nth(1).locator('a.pick').click();
  await expect(body(page)).toHaveAttribute('data-selected', 'example-kitchen.kettle');
  await expect(page.locator('#list .detail h2')).toHaveText('やかん');
  await page.locator('#no-canvas a').click();
  await expect(page).toHaveURL(/\/$/);
  await expect(page.locator('main a[href^="/glossary/"]')).toHaveCount(8);
  expect(problems).toEqual([]);
});

test('絵を描く所（GPU の context）を失ったら訳を出し、戻ったら描き直す', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/stars');
  await expect(body(page)).toHaveAttribute('data-quads', '14');
  // ブラウザが context を取り上げる代わり（WEBGL_lose_context）。
  await page.locator('canvas#screen').evaluate((canvas: HTMLCanvasElement) => {
    const lose = canvas.getContext('webgl2')!.getExtension('WEBGL_lose_context')!;
    (window as unknown as { lose: WEBGL_lose_context }).lose = lose;
    lose.loseContext();
  });
  await expect(body(page)).toHaveAttribute('data-canvas', 'lost');
  await expect(body(page)).toHaveAttribute('data-quads', '0');
  await expect(page.locator('#no-canvas')).toContainText('戻ったら描き直します');
  await expect(page.locator('#list .row')).toHaveCount(8);
  await page.evaluate(() => (window as unknown as { lose: WEBGL_lose_context }).lose.restoreContext());
  await expect(body(page)).toHaveAttribute('data-canvas', 'on');
  await expect(body(page)).toHaveAttribute('data-quads', '14');
  await expect(page.locator('#no-canvas')).toBeHidden();
  expect(problems).toEqual([]);
});
