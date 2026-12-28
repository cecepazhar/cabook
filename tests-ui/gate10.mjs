// Gate 10, Hana, in the real app: a yes before any write, exact undo, memory, and an AI on
// this computer that receives no names.
// Run: node tests-ui/gate10.mjs <output folder outside the repository>
import assert from 'node:assert/strict';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import path from 'node:path';
import { launch } from './app.mjs';
import { sleep } from './cdp.mjs';

const out = path.resolve(process.argv[2] ?? 'gate10-out');
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const received = [];
let reply = '';
const server = createServer((request, response) => {
  let body = '';
  request.on('data', (chunk) => (body += chunk));
  request.on('end', () => {
    received.push(body);
    response.setHeader('Content-Type', 'application/json');
    response.end(JSON.stringify({ choices: [{ message: { content: reply } }] }));
  });
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));

const failed = [];
let app;
async function step(name, body) {
  try {
    await body();
    console.log(`PASS  ${name}`);
  } catch (error) {
    failed.push(name);
    const shown = await lastBubble().catch(() => '');
    console.log(`FAIL  ${name}\n      ${error.message}\n      last bubble: ${shown}`);
  }
}
const invoke = (command, request) =>
  app.run(`window.__TAURI_INTERNALS__.invoke('${command}', { request: ${JSON.stringify(request)} }).catch((e) => { throw new Error(JSON.stringify(e)) })`);

app = await launch(out, { CABOOK_NOW: '2027-01-12T10:00:00' });
await app.run(`localStorage.setItem('cabook_locale', 'id'); location.reload()`);
await sleep(2500);
const book = (await invoke('cabook_write', { op: 'create_book', edition: 'contoh', title: 'Uji Hana' })).id;
const person = (await invoke('cabook_write', { op: 'add_person', book, name: 'Zulaikha', role: 'dewasa' })).id;
const url = `/buku?book=${book}&page=hari`;
await app.go(url);

const lastBubble = () => app.run(`[...document.querySelectorAll('.panel .log .bubble')].at(-1)?.innerText ?? ''`);
const said = (part) => app.waitFor(`[...document.querySelectorAll('.panel .log .bubble')].at(-1)?.innerText.includes(${JSON.stringify(part)})`);
const send = async (text) => {
  await app.fill('.panel input[aria-label="Pesan untuk Hana"]', text);
  await app.run(`document.querySelector('.panel form').requestSubmit()`);
  await sleep(900);
};
/** Whether the box for the habit is ticked on the page behind the panel. */
const ticked = async () => {
  const view = await invoke('cabook_read', { op: 'page', book, query: { page: 'hari' } });
  return JSON.stringify(view.blocks.find((b) => b.id === 'ceklis')).includes('"done"');
};
const shoot = (name) => app.screenshot(path.join(out, `${name}.png`));

await step('the panel says who Hana is', async () => {
  await app.clickOn('button[aria-label="Buka Hana, asisten AI"]');
  await app.waitFor(`document.querySelector('.panel')?.innerText.includes('dibuat oleh Cecep')`);
});

await step('nothing is written before the yes', async () => {
  await send('ceklis olahraga hari ini');
  await said('Centang Olahraga');
  assert.equal(await ticked(), false);
  await shoot('01-usulan');
});

await step('yes writes, and the page shows it', async () => {
  await app.clickOn('.panel [data-yes]');
  await said('Tersimpan');
  assert.equal(await ticked(), true);
  await app.waitFor(`document.querySelector('main [aria-pressed="true"], main input:checked, main [data-state="done"]') || document.querySelector('main').innerText.includes('✓')`);
  await shoot('02-tersimpan');
});

await step('undo takes it back', async () => {
  await app.clickOn('.panel [data-undo]');
  await said('Dibatalkan');
  assert.equal(await ticked(), false);
});

await step('a ruling is refused', async () => {
  await send('apa hukum puasa sambil donor darah');
  await said('tidak memberi fatwa');
});

await step('an AI on this computer proposes, without seeing the name', async () => {
  await invoke('cabook_hana', { op: 'save_settings', provider: 'local', url: `http://127.0.0.1:${server.address().port}/v1`, model: 'uji', key: null });
  const today = (await invoke('cabook_read', { op: 'today' })).date;
  reply = JSON.stringify({ intent: 'set_check', block: 'hari.ceklis', item: 'olahraga', persons: ['ORANG_1'], periods: { from: `D:${today}`, to: `D:${today}` }, value: 'done' });
  await send('Zulaikha sudah gerak badan pagi ini');
  await said('Centang Olahraga');
  assert.ok((await lastBubble()).includes('Zulaikha'));
  assert.equal(received.length, 1);
  assert.ok(!received[0].toLowerCase().includes('zulaikha') && !received[0].includes(person), received[0]);
  assert.equal(await ticked(), false);
  writeFileSync(path.join(out, 'kiriman-ai.json'), received[0]);
});

await step('memory is kept only after a yes, then removed', async () => {
  await send('ingat ya, kami tidak suka santan');
  await said('Saya ingat');
  assert.deepEqual(await invoke('cabook_hana', { op: 'memories' }), []);
  // The offer of the step before still waits; answer this one.
  await app.run(`[...document.querySelectorAll('.panel [data-yes]')].at(-1).click()`);
  await said('Sudah saya ingat');
  await app.clickOn('.panel button[aria-label="Tutup Hana"]');
  await app.go('/hana');
  await app.waitFor(`document.querySelector('main input[aria-label="Ingatan"]')?.value === 'kami tidak suka santan'`);
  await shoot('03-ingatan');
  await app.click('Hapus', 'main button');
  await app.waitFor(`document.querySelector('main').innerText.includes('Belum ada.')`);
});

await app.stop();
server.close();
console.log(failed.length ? `\n${failed.length} failed` : '\nall passed');
process.exit(failed.length ? 1 : 0);
