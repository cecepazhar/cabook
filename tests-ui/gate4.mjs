// Gate 4: the daily flows in the real app. Build first: tauri build --debug --no-bundle.
// Run: node tests-ui/gate4.mjs <output folder for screenshots and data>
import assert from 'node:assert/strict';
import { chmodSync, existsSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { launch } from './app.mjs';
import { sleep } from './cdp.mjs';

const out = path.resolve(process.argv[2] ?? 'gate4-out');
rmSync(out, { recursive: true, force: true });
mkdirSync(path.join(out, 'shots'), { recursive: true });
// The sample book starts in 2027; the debug build lets a test set the clock.
const env = { CABOOK_NOW: '2027-01-12T20:00:00' };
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

const cell = (item, person) => `[aria-label^="${item}, ${person}: "]`;
let book = '';
const daily = () => `/buku?book=${book}&page=hari&period=D%3A2027-01-12`;

app = await launch(out, env);
await app.run(`localStorage.setItem('cabook_locale', 'id'); location.reload()`);
await sleep(2500);

await step('welcome, then a new free book from the shelf', async () => {
  assert.match(await app.text(), /Selamat datang/);
  await app.go('/rak');
  await app.click('Buat buku');
  await app.click('Buat buku', 'form button');
  await app.waitFor(`new URL(location.href).searchParams.get('book')`);
  book = await app.run(`new URL(location.href).searchParams.get('book')`);
});

const addPerson = async (name, role) => {
  await app.fill('form input[aria-label="Nama"]', name);
  if (role) await app.choose('form select[aria-label="Peran"]', role);
  await app.click('Tambah anggota');
  await app.waitFor(
    `[...document.querySelectorAll('li input[aria-label="Nama"]')].some((e) => e.value === ${JSON.stringify(name)})`
  );
};

await step('a parent, three children, and a fourth child', async () => {
  await addPerson('Ayah');
  const child = await app.run(`document.querySelector('form select[aria-label="Peran"]').options[1].value`);
  for (const name of ['Aisyah', 'Umar', 'Zaid', 'Hasan']) await addPerson(name, child);
});

await step('a new daily item of the user, and two ticks', async () => {
  await app.go(daily());
  await app.click('+ Tambah item');
  await app.fill('input[aria-label="Tambah item"]', 'Tahajud');
  await app.enter();
  await app.waitFor(`document.querySelector('${cell('Tahajud', 'Hasan')}')`);
  await app.clickOn(cell('Olahraga', 'Ayah'));
  await app.clickOn(cell('Tahajud', 'Hasan'));
  assert.equal(await app.label(cell('Olahraga', 'Ayah')), 'Olahraga, Ayah: Selesai');
});

await step('a name still being typed survives a forced stop one second later', async () => {
  await app.go(`/buku?book=${book}`);
  await app.waitFor(`document.querySelector('li input[aria-label="Nama"]')`);
  // No change or blur: the field still has the focus when the app is stopped.
  await app.run(`(() => { const e = document.querySelector('li input[aria-label="Nama"]'); e.focus(); e.value = 'Ayah Ahmad'; e.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await sleep(1000);
  await app.stop();
  app = await launch(out, env);
  await app.go(`/buku?book=${book}`);
  await app.waitFor(`document.querySelector('li input[aria-label="Nama"]')`);
  assert.equal(await app.run(`document.querySelector('li input[aria-label="Nama"]').value`), 'Ayah Ahmad');
  // Later steps find the parent by the old name.
  await app.fill('li input[aria-label="Nama"]', 'Ayah');
  await sleep(1000);
});

await step('the ticks are still there after a restart', async () => {
  await app.stop();
  app = await launch(out, env);
  await app.go(daily());
  await app.waitFor(`document.querySelector('${cell('Olahraga', 'Ayah')}')`);
  assert.equal(await app.label(cell('Olahraga', 'Ayah')), 'Olahraga, Ayah: Selesai');
  assert.equal(await app.label(cell('Tahajud', 'Hasan')), 'Tahajud, Hasan: Selesai');
  assert.equal(await app.label(cell('Olahraga', 'Umar')), 'Olahraga, Umar: Kosong');
});

await step('the database file is encrypted', async () => {
  const head = readFileSync(path.join(app.data, 'cabook.db')).subarray(0, 16).toString('latin1');
  assert.notEqual(head, 'SQLite format 3\0');
});

await step('tomorrow cannot be ticked', async () => {
  await app.go(`/buku?book=${book}&page=hari&period=D%3A2027-01-13`);
  await app.waitFor(`document.querySelector('${cell('Olahraga', 'Ayah')}')`);
  assert.equal(await app.run(`document.querySelector('${cell('Olahraga', 'Ayah')}').disabled`), true);
});

await step('an expense changes what the month budget shows as spent', async () => {
  await app.go(daily());
  await app.fill('[aria-label="Baris baru: Uraian"]', 'Beras');
  await app.choose('[aria-label="Baris baru: Pos"]', 'dapur');
  await app.fill('[aria-label="Baris baru: Jumlah"]', '3');
  await app.fill('[aria-label="Baris baru: Harga"]', '33333');
  await app.click('Tambah', '[data-draft-row] button');
  await app.waitFor(`document.querySelector('[aria-label="Uraian 1"]')?.value === 'Beras'`);
  await app.go(`/buku?book=${book}&page=bulan&period=M%3A2027-01`);
  await app.waitFor(`document.querySelector('[aria-label="Dapur, Terpakai"]')`);
  const spent = await app.run(`document.querySelector('[aria-label="Dapur, Terpakai"]').innerText`);
  assert.match(spent.replace(/\s/g, ' '), /99\.999/);
});

await step('a hidden item keeps its data', async () => {
  await app.go(daily());
  await app.clickOn('[aria-label="Menu item: Tahajud"]');
  await app.click('Sembunyikan');
  await app.waitFor(`!document.querySelector('${cell('Tahajud', 'Hasan')}')`);
  await app.clickOn('label input[type="checkbox"]:not([disabled])');
  await app.run(`(() => { const l = [...document.querySelectorAll('label')].find((e) => e.innerText.includes('disembunyikan')); const box = l.querySelector('input'); if (!box.checked) box.click(); })()`);
  await app.waitFor(`document.querySelector('${cell('Tahajud', 'Hasan')}')`);
  assert.equal(await app.label(cell('Tahajud', 'Hasan')), 'Tahajud, Hasan: Selesai');
});

await step('a failed save is shown, keeps the input, and can be retried', async () => {
  await app.go(daily());
  const db = path.join(app.data, 'cabook.db');
  const files = [db, `${db}-wal`, `${db}-shm`].filter(existsSync);
  const note = '[aria-label="Hal yang disyukuri"]';
  await app.waitFor(`document.querySelector('${note}')`);
  for (const f of files) chmodSync(f, 0o444);
  try {
    await app.fill(note, 'Hujan turun');
    await app.waitFor(`document.querySelector('[role="alert"]')?.innerText.includes('Belum tersimpan')`, 15_000);
    assert.equal(await app.run(`document.querySelector('${note}').value`), 'Hujan turun');
    await app.screenshot(path.join(out, 'shots', 'save-failed.png'));
  } finally {
    for (const f of files) chmodSync(f, 0o666);
  }
  await app.click('Coba lagi');
  await app.waitFor(`!document.querySelector('[role="alert"]')`, 15_000);
  await app.go('/rak');
  await app.go(daily());
  await app.waitFor(`document.querySelector('${note}')?.value === 'Hujan turun'`);
});

await step('the keyboard alone reaches and ticks a daily cell', async () => {
  await app.go(daily());
  await app.waitFor(`document.querySelector('${cell('Membaca', 'Aisyah')}')`);
  await app.run('document.activeElement.blur(); document.body.focus()');
  let reached = false;
  for (let i = 0; i < 150 && !reached; i++) {
    await app.press('Tab', 'Tab', 9);
    reached = await app.run(`document.activeElement.getAttribute('aria-label') === 'Membaca, Aisyah: Kosong'`);
  }
  assert.ok(reached, 'Tab never reached the cell');
  await app.enter();
  // This item has its own states, so any state but empty is a tick.
  await app.waitFor(
    `document.querySelector('[aria-label^="Membaca, Aisyah: "][aria-pressed="true"]')`
  );
});

await step('axe finds no serious problem, dark theme', async () => {
  const axe = readFileSync(new URL('../frontend/node_modules/axe-core/axe.min.js', import.meta.url), 'utf8');
  const problems = [];
  for (const url of ['/hari-ini', '/rak', daily(), `/buku?book=${book}&page=bulan`, `/buku?book=${book}&page=mulai`]) {
    await app.go(url);
    await app.run(`${axe}; 0`);
    const found = await app.run(
      `axe.run(document, { resultTypes: ['violations'] }).then((r) => r.violations.filter((v) => ['serious', 'critical'].includes(v.impact)).map((v) => v.id + ' (' + v.nodes.length + '): ' + [...new Set(v.nodes.map((n) => n.html.slice(0, 160) + ' ' + (n.any[0]?.data?.contrastRatio ?? '')))].slice(0, 6).join(' | ')))`
    );
    problems.push(...found.map((f) => `${url.replace(book, '<book>')}: ${f}`));
  }
  assert.deepEqual(problems, []);
});

await step('axe finds no serious problem, light theme', async () => {
  const axe = readFileSync(new URL('../frontend/node_modules/axe-core/axe.min.js', import.meta.url), 'utf8');
  await app.go(daily());
  await app.run(`document.documentElement.classList.remove('dark'); ${axe}; 0`);
  await sleep(800); // colours fade over 150 ms
  const found = await app.run(
    `axe.run(document, { resultTypes: ['violations'] }).then((r) => r.violations.filter((v) => ['serious', 'critical'].includes(v.impact)).map((v) => v.id + ': ' + v.nodes[0].html.slice(0, 200)))`
  );
  await app.run(`document.documentElement.classList.add('dark')`);
  assert.deepEqual(found, []);
});

await step('screenshots at three widths, light and dark', async () => {
  const pages = {
    today: '/hari-ini',
    shelf: '/rak',
    start: `/buku?book=${book}&page=mulai`,
    day: daily(),
    month: `/buku?book=${book}&page=bulan&period=M%3A2027-01`
  };
  for (const theme of ['light', 'dark']) {
    for (const width of [900, 1200, 1920]) {
      for (const [name, url] of Object.entries(pages)) {
        await app.go(url);
        // The app chooses its theme with a class on the root element.
        await app.run(`document.documentElement.classList.toggle('dark', ${theme === 'dark'})`);
        await app.screenshot(path.join(out, 'shots', `${name}-${width}-${theme}.png`), width, 900);
      }
    }
  }
});

await app.stop();
console.log(failed.length ? `${failed.length} step(s) failed` : 'all steps passed');
process.exit(failed.length ? 1 : 0);
