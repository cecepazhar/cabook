// Character maps and standard fonts PDF.js loads at run time, copied out of the package.
import { cpSync, rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const from = (name) => fileURLToPath(new URL(`../node_modules/pdfjs-dist/${name}`, import.meta.url));
const to = fileURLToPath(new URL('../static/pdfjs', import.meta.url));

rmSync(to, { recursive: true, force: true });
for (const name of ['cmaps', 'standard_fonts', 'wasm']) cpSync(from(name), `${to}/${name}`, { recursive: true });
