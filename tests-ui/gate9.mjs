// Gate 9, the PDF reader, in the real app.
// Run: node tests-ui/gate9.mjs <output folder outside the repository>
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { launch } from './app.mjs';
import { sleep } from './cdp.mjs';
import { makeBroken, makePdf } from './make-pdf.mjs';

const out = path.resolve(process.argv[2] ?? 'gate9-out');
rmSync(out, { recursive: true, force: true });
const files = path.join(out, 'files');
mkdirSync(files, { recursive: true });
const file = (name) => path.join(files, `${name}.pdf`);
makePdf(file('besar'), { pages: 500, outline: true });
makePdf(file('seribu'), { pages: 1000 });
makePdf(file('skrip'), { pages: 2, script: true });
makePdf(file('sandi'), { pages: 2, password: 'rahasia' });
makePdf(file('pindai'), { pages: 3, scanned: true });
makeBroken(file('rusak'));

const failed = [];
let app;
async function step(name, body) {
  try {
    await body();
    console.log(`PASS  ${name}`);
  } catch (error) {
    failed.push(name);
    console.log(`FAIL  ${name}\n      ${error.message}`);
  }
}
const library = (request) =>
  app.run(`window.__TAURI_INTERNALS__.invoke('cabook_library', { request: ${JSON.stringify(request)} }).catch((e) => { throw new Error(JSON.stringify(e)) })`);
const ids = {};
const boot = async () => {
  app = await launch(out);
  await app.run(`localStorage.setItem('cabook_locale', 'id'); location.reload()`);
  await sleep(2500);
};
const shown = (page) => app.waitFor(`document.querySelector('.reader')?.dataset.shown?.split(',')[0] === '${page}'`);
const open = async (name, page = 1) => {
  await app.go('/pembaca');
  await app.go(`/pembaca?doc=${ids[name]}`);
  if (page) await shown(page);
};
const jump = async (page) => {
  await app.run(`(() => { const i = document.querySelector('.reader .number'); i.value = ${page}; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await shown(page);
};
/** Where the first highlight sits relative to the words it was made on. */
const placement = () =>
  app.run(`(() => {
    const span = [...document.querySelectorAll('.textLayer span')].find((s) => s.textContent.includes('kalimat penting'));
    const mark = document.querySelector('.pdf-mark');
    if (!span || !mark) return null;
    const s = span.getBoundingClientRect(), m = mark.getBoundingClientRect();
    const overlap = Math.max(0, Math.min(s.right, m.right) - Math.max(s.left, m.left)) * Math.max(0, Math.min(s.bottom, m.bottom) - Math.max(s.top, m.top));
    return { ofWords: overlap / (s.width * s.height), ofMark: overlap / (m.width * m.height) };
  })()`);
const onTheWords = async (when) => {
  const p = await placement();
  assert.ok(p, `${when}: no highlight or no words`);
  assert.ok(p.ofWords > 0.7 && p.ofMark > 0.7, `${when}: ${JSON.stringify(p)}`);
};
const button = (label) => app.clickOn(`.reader button[aria-label="${label}"]`);
const toggle = (text) => app.click(text, '.reader button');

await boot();
await step('import copies each file once', async () => {
  for (const name of ['besar', 'seribu', 'skrip', 'sandi', 'pindai', 'rusak']) ids[name] = (await library({ op: 'import', path: file(name) })).id;
  assert.equal((await library({ op: 'import', path: file('besar') })).id, ids.besar);
  assert.equal((await library({ op: 'list' })).length, 6);
});

await step('a highlight stays on its words through zoom and rotation', async () => {
  await open('besar');
  await app.run(`(() => {
    const span = [...document.querySelectorAll('.textLayer span')].find((s) => s.textContent.includes('kalimat penting'));
    const range = document.createRange(); range.selectNodeContents(span);
    getSelection().removeAllRanges(); getSelection().addRange(range);
  })()`);
  await button('Sorotan: Kuning');
  await app.waitFor('document.querySelector(".pdf-mark")');
  await onTheWords('after making it');
  await button('Perbesar');
  await button('Perbesar');
  await sleep(800);
  await onTheWords('zoomed');
  await toggle('Putar halaman');
  await sleep(800);
  await onTheWords('rotated');
  await toggle('Pas lebar');
  await sleep(800);
});

await step('bookmark, note, outline, search, and export', async () => {
  await toggle('Penanda');
  await toggle('Daftar isi');
  await app.click('Bab 2 · 250', '.reader aside button');
  await shown(250);
  await toggle('Cari');
  await app.fill('.reader aside input', 'kunci321x');
  await app.press('Enter', 'Enter', 13);
  await app.run(`document.querySelector('.reader aside form').requestSubmit()`);
  await app.waitFor('[...document.querySelectorAll(".reader aside .row")].some((b) => b.innerText.includes("Halaman 321"))', 60_000);
  await app.run(`[...document.querySelectorAll('.reader aside .row')].find((b) => b.innerText.includes('Halaman 321')).click()`);
  await shown(321);
  await toggle('Catatan');
  await app.fill('.reader aside textarea', 'catatan uji halaman ini');
  await app.click('Tambah catatan halaman ini', '.reader aside button');
  const target = path.join(files, 'catatan.md');
  await library({ op: 'export_notes', id: ids.besar, path: target });
  const text = readFileSync(target, 'utf8');
  for (const part of ['## Halaman 1', 'kalimat penting', 'Penanda', '## Halaman 321', 'catatan uji halaman ini']) assert.ok(text.includes(part), `export misses ${part}`);
});

await app.stop();
await boot();
await step('after a restart the page, the turn, and the highlight are as left', async () => {
  await open('besar', 321);
  assert.equal(await app.run('document.querySelector(".pdf-page").offsetWidth > document.querySelector(".pdf-page").offsetHeight'), true, 'still rotated');
  await jump(1);
  await onTheWords('after restart, rotated');
  for (let i = 0; i < 3; i += 1) await toggle('Putar halaman');
  await sleep(800);
  await onTheWords('upright again');
});

await step('500 pages: page change p95 at most 300 ms, memory steady over 200 turns', async () => {
  const memory = () =>
    Number(execFileSync('powershell.exe', ['-NoProfile', '-Command', `
      $all = Get-CimInstance Win32_Process; $ids = @(${app.pid})
      do { $new = @($all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object ProcessId); $ids += $new } while ($new.Count)
      ($all | Where-Object { $ids -contains $_.ProcessId } | Measure-Object PrivatePageCount -Sum).Sum`]).toString().trim());
  const turns = (count) =>
    app.run(`(async () => {
      const reader = document.querySelector('.reader');
      const times = [];
      for (let i = 0; i < ${count}; i += 1) {
        const next = String(Number(reader.dataset.shown) + 1);
        const start = performance.now();
        reader.querySelector('button[aria-label="Berikutnya"]').click();
        while (reader.dataset.shown !== next) await new Promise((r) => setTimeout(r, 4));
        times.push(performance.now() - start);
      }
      return times;
    })()`);
  await jump(2);
  await turns(20);
  await sleep(3000);
  const before = memory();
  const times = (await turns(200)).sort((a, b) => a - b);
  await sleep(3000);
  const after = memory();
  const p95 = times[Math.ceil(times.length * 0.95) - 1];
  console.log(`      p50 ${times[99].toFixed(0)} ms, p95 ${p95.toFixed(0)} ms, memory ${(before / 1e6).toFixed(0)} MB -> ${(after / 1e6).toFixed(0)} MB`);
  assert.ok(p95 <= 300);
  assert.ok(after <= before * 1.2);
});

await step('1000 pages open and jump to the end', async () => {
  await open('seribu');
  assert.equal(await app.run('document.querySelector(".reader").dataset.pages'), '1000');
  await jump(1000);
});

await step('two pages side by side', async () => {
  await open('skrip');
  await toggle('Dua halaman');
  await app.waitFor('document.querySelector(".reader").dataset.shown === "1,2"');
  await toggle('Dua halaman');
});

await step('a PDF with scripts runs nothing', async () => {
  await app.run('window.__asked = 0; window.alert = window.confirm = window.prompt = () => { window.__asked += 1 }');
  await open('skrip');
  await sleep(1500);
  assert.equal(await app.run('window.__asked'), 0);
  assert.equal(await app.run('performance.getEntriesByType("resource").filter((e) => e.name.includes(":9/")).length'), 0);
});

await step('a password is asked for, and a wrong one is said to be wrong', async () => {
  await open('sandi', 0);
  await app.fill('.reader input[type=password]', 'salah');
  await toggle('Buka');
  await app.waitFor('document.querySelector(".reader").innerText.includes("Kata sandi salah")');
  await app.fill('.reader input[type=password]', 'rahasia');
  await toggle('Buka');
  await shown(1);
  assert.ok(await app.run('document.querySelector(".textLayer").innerText.includes("kalimat penting")'));
});

await step('a scanned PDF says why search finds nothing', async () => {
  await open('pindai');
  await toggle('Cari');
  await app.fill('.reader aside input', 'apa saja');
  await app.run(`document.querySelector('.reader aside form').requestSubmit()`);
  await app.waitFor('document.querySelector(".reader aside").innerText.includes("hasil pindai")');
});

await step('a damaged PDF says so', async () => {
  await open('rusak', 0);
  await app.waitFor('document.querySelector(".reader [role=alert]")?.innerText.includes("rusak")');
});

await step('CACalm buttons reflect whether its address is known', async () => {
  await app.go('/pembaca');
  const calm = await app.waitFor('document.querySelector("[data-calm]:not([data-calm=\'\'])")?.dataset.calm');
  console.log(`      cacalm installed: ${calm}`);
  await app.screenshot(path.join(out, 'pustaka.png'));
});

await open('besar', 0);
await app.waitFor('document.querySelector(".reader")?.dataset.shown');
await app.screenshot(path.join(out, 'pembaca.png'));
await app.stop();
if (failed.length) {
  console.log(`${failed.length} failed`);
  process.exit(1);
}
console.log('gate 9 passed');
