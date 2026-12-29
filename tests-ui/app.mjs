// Starts the built app on a throwaway data folder and returns a driver for its window.
import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { connect, sleep } from './cdp.mjs';

const exe = process.env.CABOOK_EXE ?? 'C:/cargo-shared/target/debug/caf-app.exe';

export async function launch(dir, env = {}, port = 9333) {
  const data = path.join(dir, 'data');
  const webview = path.join(dir, 'webview');
  mkdirSync(data, { recursive: true });
  mkdirSync(webview, { recursive: true });
  const child = spawn(exe, [], {
    env: {
      ...process.env,
      CABOOK_DATA_DIR: data,
      WEBVIEW2_USER_DATA_FOLDER: webview,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
      ...env
    },
    stdio: ['ignore', 'ignore', 'pipe']
  });
  // An app that ends by itself must say so: its exit code and last messages.
  let messages = '';
  let stopping = false;
  child.stderr.on('data', (chunk) => (messages = (messages + chunk).slice(-4000)));
  const exited = new Promise((resolve) => child.once('exit', resolve));
  child.once('exit', (code, signal) => {
    if (!stopping) console.log(`app ended on its own: code ${code}, signal ${signal}\n${messages}`);
  });
  const app = await connect(port);
  // A locked app shows the password field instead of the pages.
  await app.waitFor('document.querySelector("main, #master-password")');

  const q = JSON.stringify;
  const found = (selector) => `document.querySelector(${q(selector)})`;
  const byText = (selector, text) =>
    `[...document.querySelectorAll(${q(selector)})].find((e) => e.innerText.trim() === ${q(text)})`;

  return {
    ...app,
    data,
    pid: child.pid,
    async go(url) {
      // Leaving a page flushes pending saves, so navigate inside the app.
      await app.run(`(() => { const a = document.createElement('a'); a.href = ${q(url)}; document.body.append(a); a.click(); a.remove(); })()`);
      await app.waitFor(`location.pathname + location.search === ${q(url)}`);
      await sleep(900);
    },
    /** Clicks the element with exactly this text, waiting for it to be enabled. */
    async click(text, selector = 'button, a') {
      await app.waitFor(`(() => { const e = ${byText(selector, text)}; return e && !e.disabled })()`);
      await app.run(`${byText(selector, text)}.click()`);
      await sleep(600);
    },
    async clickOn(selector) {
      await app.waitFor(`(() => { const e = ${found(selector)}; return e && !e.disabled })()`);
      await app.run(`${found(selector)}.click()`);
      await sleep(600);
    },
    /** Replaces the text of a field by typing into it. */
    async fill(selector, text) {
      await app.waitFor(found(selector));
      await app.run(`(() => { const e = ${found(selector)}; e.focus(); e.select?.(); })()`);
      await app.type(text);
      await sleep(100);
    },
    async choose(selector, value) {
      await app.waitFor(found(selector));
      await app.run(`(() => { const e = ${found(selector)}; e.value = ${q(value)}; e.dispatchEvent(new Event('change', { bubbles: true })); })()`);
      await sleep(400);
    },
    label: (selector) => app.run(`${found(selector)}?.getAttribute('aria-label') ?? null`),
    text: () => app.run('document.querySelector("main").innerText'),
    async stop() {
      stopping = true;
      app.close();
      child.kill();
      await exited;
      // WebView2 child processes need a moment to release the port and the folder.
      await sleep(1500);
    }
  };
}
