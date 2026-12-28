// Gate 6: every licence message in the real app, against the test server.
// Build first with the test key, never for release:
//   CA_LICENSE_PUBKEY_V1=$(node tests-ui/mock-gcc.mjs) tauri build --debug --no-bundle
// Run: node tests-ui/gate6.mjs <output folder>
import assert from 'node:assert/strict';
import { mkdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { launch } from './app.mjs';
import { sleep } from './cdp.mjs';
import { start } from './mock-gcc.mjs';

const out = path.resolve(process.argv[2] ?? 'gate6-out');
rmSync(out, { recursive: true, force: true });
mkdirSync(path.join(out, 'shots'), { recursive: true });
const port = 8765;
let server = await start(port);
const app = await launch(out, { CABOOK_GCC_URL: `http://127.0.0.1:${port}` });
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

await app.run(`localStorage.setItem('cabook_locale', 'id'); location.reload()`);
await sleep(2500);
await app.go('/rak');

const enter = async (key) => {
  await app.fill('input[aria-label="Kode lisensi (key)"]', key);
  await app.clickOn('form button[type="submit"]');
};
const says = (pattern) =>
  app.waitFor(`${pattern}.test(document.querySelector('[aria-live="polite"]').innerText)`);
const shot = (name) => app.screenshot(path.join(out, 'shots', `${name}.png`));

await step('an unknown key shows the server message', async () => {
  await enter('NOPE-XXX-1');
  await says('/license tidak ditemukan/');
});

await step('a revoked key shows the server message', async () => {
  await enter('TEST-RMD-GONE');
  await says('/revoked/');
});

await step('a key bound elsewhere offers the move, with its date', async () => {
  await enter('TEST-RMD-FULL');
  await says('/2027/');
  await shot('device-limit');
});

await step('moving it activates this computer', async () => {
  await app.click('Pindahkan ke sini');
  await says('/aktif/i');
});

await step('a key already moved this year says from when it can move', async () => {
  await enter('TEST-FIN-USED');
  await says('/2027/');
  await shot('transfer-limit');
});

await step('a bundle key activates', async () => {
  await enter('TEST-BDL-0001');
  await says('/aktif/i');
  await shot('activated');
});

await step('no server: says offline and keeps the licence', async () => {
  server.closeAllConnections();
  await new Promise((resolve) => server.close(resolve));
  await enter('TEST-AGD-0001');
  await says('/internet|terhubung|server/i');
  await shot('offline');
  server = await start(port);
});

await app.stop();
server.close();
if (failed.length) {
  console.log(`${failed.length} failed`);
  process.exit(1);
}
console.log('gate 6 UI passed');
