// Gate 5: PDF and table export from the real app. Writes files to inspect by eye.
// Build first: tauri build --debug --no-bundle. Run: node tests-ui/gate5.mjs <output folder>
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { launch } from './app.mjs';
import { sleep } from './cdp.mjs';

const out = path.resolve(process.argv[2] ?? 'gate5-out');
rmSync(out, { recursive: true, force: true });
mkdirSync(path.join(out, 'files'), { recursive: true });
const app = await launch(out, { CABOOK_NOW: '2027-01-12T20:00:00' });
const failed = [];

async function step(name, body) {
  try {
    await body();
    console.log(`PASS  ${name}`);
  } catch (error) {
    failed.push(name);
    console.log(`FAIL  ${name}\n      ${error.message}`);
  }
}

const invoke = (command, args) =>
  app.run(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`);
const write = (request) => invoke('cabook_write', { request });
const file = (name) => path.join(out, 'files', name);

await app.run(`localStorage.setItem('cabook_locale', 'id'); location.reload()`);
await sleep(2500);

let book;
await step('a book with a 300 row table', async () => {
  const made = await write({ op: 'create_book', edition: 'contoh', title: 'Uji cetak' });
  book = typeof made === 'string' ? made : (made.id ?? made.book);
  assert.ok(book, JSON.stringify(made));
  await write({ op: 'add_person', book, name: 'Ayah', role: 'dewasa' });
  for (let i = 1; i <= 300; i += 1) {
    await write({
      op: 'save_record',
      book,
      block: 'bulan.agenda',
      period: 'M:2027-01',
      values: { tanggal: `2027-01-${String((i % 28) + 1).padStart(2, '0')}`, judul: `Baris ${String(i).padStart(3, '0')}` }
    });
  }
});

async function pdf(name, url, paper, landscape) {
  await app.go(url);
  await app.waitFor('document.querySelector(".sheet[data-ready=true]")');
  await invoke('cabook_print_pdf', { path: file(name), paper, landscape });
  assert.ok(statSync(file(name)).size > 2000, `${name} is nearly empty`);
  assert.equal(readFileSync(file(name)).subarray(0, 5).toString(), '%PDF-');
}

const month = () => `/cetak?book=${book}&page=bulan&period=M%3A2027-01`;
const day = () => `/cetak?book=${book}&page=hari&period=D%3A2027-01-12`;
await step('month page with 300 rows, A4', () => pdf('bulan-a4.pdf', month(), 'A4', false));
await step('daily page, A5', () => pdf('hari-a5.pdf', day(), 'A5', false));
await step('daily page, B5 landscape', () => pdf('hari-b5.pdf', day(), 'B5', true));
await step('blank daily form, A4', async () => {
  await app.go(day());
  await app.waitFor('document.querySelector(".sheet[data-ready=true]")');
  await app.clickOn('.toolbar input[type="checkbox"]');
  await invoke('cabook_print_pdf', { path: file('hari-kosong.pdf'), paper: 'A4', landscape: false });
  assert.ok(statSync(file('hari-kosong.pdf')).size > 2000);
});
await step('thirty blank days in one file, one day after another', async () => {
  await app.go('/rak');
  await app.go(day());
  await app.waitFor('document.querySelector(".sheet[data-ready=true]")');
  await app.choose('.toolbar select:has(option[value="periods"])', 'periods');
  await app.waitFor('document.querySelectorAll(".sheet[data-ready=true] .sheet-page").length === 30');
  await app.clickOn('.toolbar input[type="checkbox"]');
  await invoke('cabook_print_pdf', { path: file('30-hari.pdf'), paper: 'A4', landscape: false });
  const pages = readFileSync(file('30-hari.pdf'), 'latin1').match(/\/Type\s*\/Page\b/g)?.length ?? 0;
  assert.ok(pages >= 30, `pages: ${pages}`);
});
await step('preview prints with the watermark', () =>
  pdf('contoh.pdf', '/cetak?demo=contoh&page=hari', 'A4', false)
);

await step('CSV and XLSX of the 300 rows', async () => {
  const query = { page: 'bulan', period: 'M:2027-01', person: null };
  for (const format of ['csv', 'xlsx']) {
    await invoke('cabook_export', {
      request: { book, query, block: 'bulan.agenda', path: file(`agenda.${format}`), format, lang: 'id' }
    });
  }
  const csv = readFileSync(file('agenda.csv'), 'utf8').trim().split(/\r?\n/);
  assert.equal(csv.length, 301, `csv lines: ${csv.length}`);
  assert.equal(readFileSync(file('agenda.xlsx')).subarray(0, 2).toString(), 'PK');
});

await app.stop();
if (failed.length) {
  console.log(`${failed.length} failed`);
  process.exit(1);
}
console.log('gate 5 passed');
