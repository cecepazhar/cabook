// Gate 7 in the real app: back up, wipe, restore into a new data folder, then the app lock and
// the recovery code. Build first: tauri build --debug --no-bundle.
// Run: node tests-ui/gate7.mjs <output folder>
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { launch } from './app.mjs';
import { sleep } from './cdp.mjs';

const out = path.resolve(process.argv[2] ?? 'gate7-out');
rmSync(out, { recursive: true, force: true });
const folders = ['lama', 'baru', 'cadangan', 'shots'].map((n) => path.join(out, n));
folders.forEach((f) => mkdirSync(f, { recursive: true }));
const [oldDir, newDir, backups, shots] = folders;
const file = path.join(backups, 'uji.cabook');
const password = 'kata sandi cadangan';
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

const invoke = (command, args) =>
  app.run(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)}).catch((e) => { throw new Error(JSON.stringify(e)) })`);
const start = async (dir) => {
  app = await launch(dir, env);
  await app.run(`localStorage.setItem('cabook_locale', 'id'); location.reload()`);
  await sleep(2500);
};
const shelf = () => invoke('cabook_read', { request: { op: 'shelf' } });
const books = async () => (await shelf()).editions.flatMap((e) => e.books.map((b) => b.title));

await start(oldDir);

await step('a book to lose', async () => {
  await invoke('cabook_write', { request: { op: 'create_book', edition: 'contoh', title: 'Buku keluarga' } });
  assert.deepEqual(await books(), ['Buku keluarga']);
});

await step('the settings section backs up and schedules', async () => {
  await app.go('/settings');
  await app.click('Cadangkan & Pulihkan', '[role="tab"]');
  await app.waitFor(`document.querySelector('input[aria-label="Kata sandi cadangan"]')`);
  await app.screenshot(path.join(shots, 'pengaturan.png'));
  // The file dialog cannot be driven, so the same command the button calls is used.
  await invoke('cabook_backup', { request: { op: 'create', path: file, password, include_library: false } });
  assert.ok(existsSync(file));
  const status = await invoke('cabook_backup', { request: { op: 'schedule', folder: backups, password } });
  assert.ok(status.last);
  assert.equal(readdirSync(backups).filter((n) => n.startsWith('cabook-auto-')).length, 1);
});
await app.stop();

await step('a new computer restores the file', async () => {
  await start(newDir);
  assert.deepEqual(await books(), []);
  await assert.rejects(invoke('cabook_backup', { request: { op: 'restore', path: file, password: 'salah salah salah' } }));
  assert.deepEqual(await books(), []);
  await invoke('cabook_backup', { request: { op: 'restore', path: file, password } });
  assert.deepEqual(await books(), ['Buku keluarga']);
});

let words;
const secret = 'kata sandi aplikasi';
await step('the lock needs its recovery code typed back', async () => {
  words = (await invoke('cabook_lock', { request: { op: 'prepare', password: secret } })).words;
  assert.equal(words.split(' ').length, 24);
  await assert.rejects(invoke('cabook_lock', { request: { op: 'confirm', words: 'salah' } }));
  assert.equal((await invoke('cabook_lock', { request: { op: 'confirm', words } })).enabled, true);
  assert.ok(!existsSync(path.join(newDir, 'data', 'device_unlock.key')));
});
await app.stop();

await step('the app now asks for the password and takes it', async () => {
  app = await launch(newDir, env);
  await app.waitFor(`document.querySelector('#master-password')`);
  await app.screenshot(path.join(shots, 'terkunci.png'));
  await app.fill('#master-password', secret);
  await app.enter();
  await app.waitFor(`!document.querySelector('#master-password')`);
  assert.deepEqual(await books(), ['Buku keluarga']);
});
await app.stop();

await step('a forgotten password is replaced with the recovery code', async () => {
  app = await launch(newDir, env);
  await app.waitFor(`document.querySelector('#master-password')`);
  await app.click('Lupa kata sandi? Pakai kode pemulihan', 'button');
  await app.fill('textarea[aria-label="Ketik 24 kata pemulihan"]', words);
  await app.fill('input[aria-label="Kata sandi baru (minimal 12 karakter)"]', 'kata sandi pengganti');
  await app.screenshot(path.join(shots, 'pemulihan.png'));
  await app.click('Pulihkan akses', 'button');
  await app.waitFor(`!document.querySelector('#master-password')`);
  assert.deepEqual(await books(), ['Buku keluarga']);
  assert.equal((await invoke('cabook_lock', { request: { op: 'disable', password: 'kata sandi pengganti' } })).enabled, false);
});
await app.stop();

await step('with the lock off the app opens by itself again', async () => {
  await start(newDir);
  assert.deepEqual(await books(), ['Buku keluarga']);
});
await app.stop();

if (failed.length) {
  console.log(`${failed.length} failed`);
  process.exit(1);
}
console.log('gate 7 UI passed');
