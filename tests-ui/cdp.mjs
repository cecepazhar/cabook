// Minimal Chrome DevTools Protocol client for the running app (WebView2 remote debugging).
// Used by the UI tests; needs only Node 22 or newer.

export async function connect(port = 9333, timeoutMs = 60_000) {
  const until = Date.now() + timeoutMs;
  let target;
  for (;;) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      target = list.find((t) => t.type === 'page' && t.url.includes('tauri.localhost') && !t.url.includes('splash'));
    } catch {
      // The app is still starting.
    }
    if (target) break;
    if (Date.now() > until) throw new Error('the app did not open a debuggable window');
    await sleep(500);
  }

  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = () => reject(new Error('cannot reach the window'));
  });
  let next = 0;
  const waiting = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    const done = waiting.get(message.id);
    if (!done) return;
    waiting.delete(message.id);
    if (message.error) done.reject(new Error(message.error.message));
    else done.resolve(message.result);
  };
  socket.onclose = () => {
    for (const { reject } of waiting.values()) reject(new Error('the window closed'));
    waiting.clear();
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      if (socket.readyState !== WebSocket.OPEN) return reject(new Error('the window closed'));
      const id = ++next;
      waiting.set(id, { resolve, reject });
      socket.send(JSON.stringify({ id, method, params }));
    });

  /** Runs an expression in the page and returns its value. */
  async function run(expression) {
    const result = await send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true
    });
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    }
    return result.result.value;
  }

  /** Waits until the expression is truthy. */
  async function waitFor(expression, ms = 30_000) {
    const end = Date.now() + ms;
    for (;;) {
      const value = await run(expression).catch(() => undefined);
      if (value) return value;
      if (Date.now() > end) throw new Error(`timed out waiting for: ${expression}`);
      await sleep(200);
    }
  }

  /** Real key presses and typing, as a person would do them. */
  async function type(text) {
    await send('Input.insertText', { text });
  }
  async function press(key, code = key, keyCode = 0, modifiers = 0) {
    for (const kind of ['rawKeyDown', 'keyUp']) {
      await send('Input.dispatchKeyEvent', {
        type: kind,
        key,
        code,
        windowsVirtualKeyCode: keyCode,
        modifiers
      });
    }
  }
  async function enter() {
    await send('Input.dispatchKeyEvent', {
      type: 'keyDown',
      key: 'Enter',
      code: 'Enter',
      windowsVirtualKeyCode: 13,
      text: '\r'
    });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter' });
  }

  async function screenshot(path, width, height) {
    if (width) {
      await send('Emulation.setDeviceMetricsOverride', {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: false
      });
      await sleep(400);
    }
    const { data } = await send('Page.captureScreenshot', { format: 'png' });
    const { writeFile } = await import('node:fs/promises');
    await writeFile(path, Buffer.from(data, 'base64'));
  }

  return { run, waitFor, type, press, enter, screenshot, send, close: () => socket.close() };
}

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
