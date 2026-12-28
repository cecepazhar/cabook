// Writes the small PDF files the reader is tested with: many pages, an outline, a script
// that must not run, a password, a page without text, and a damaged file.
import { createHash } from 'node:crypto';
import { writeFileSync } from 'node:fs';

const PAD = Buffer.from('28bf4e5e4e758a4164004e56fffa01082e2e00b6d0683e802f0ca9fe6453697a', 'hex');
const md5 = (...parts) => createHash('md5').update(Buffer.concat(parts)).digest();
const pad = (text) => Buffer.concat([Buffer.from(text, 'latin1'), PAD]).subarray(0, 32);

function rc4(key, data) {
  const s = Array.from({ length: 256 }, (_, i) => i);
  for (let i = 0, j = 0; i < 256; i += 1) {
    j = (j + s[i] + key[i % key.length]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
  }
  const out = Buffer.alloc(data.length);
  for (let n = 0, i = 0, j = 0; n < data.length; n += 1) {
    i = (i + 1) & 255;
    j = (j + s[i]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
    out[n] = data[n] ^ s[(s[i] + s[j]) & 255];
  }
  return out;
}

/** Standard security handler, revision 2: enough to make a reader ask for the password. */
function encryption(password) {
  const id = md5(Buffer.from('cabook test file'));
  const owner = rc4(md5(pad(password)).subarray(0, 5), pad(password));
  const permissions = Buffer.alloc(4);
  permissions.writeInt32LE(-4);
  const key = md5(pad(password), owner, permissions, id).subarray(0, 5);
  return {
    dictionary: `<< /Filter /Standard /V 1 /R 2 /P -4 /O <${owner.toString('hex')}> /U <${rc4(key, PAD).toString('hex')}> >>`,
    id: id.toString('hex'),
    encrypt(number, data) {
      const salt = Buffer.from([number & 255, (number >> 8) & 255, (number >> 16) & 255, 0, 0]);
      return rc4(md5(key, salt).subarray(0, 10), data);
    }
  };
}

export function makePdf(file, { pages = 1, outline = false, script = false, password = '', scanned = false } = {}) {
  const objects = []; // index 0 is object 1
  const reserve = () => objects.push(null);
  const set = (number, body) => (objects[number - 1] = body);
  const catalog = reserve();
  const tree = reserve();
  const font = reserve();
  set(font, '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>');
  const lock = password ? encryption(password) : null;
  const kids = [];
  for (let n = 1; n <= pages; n += 1) {
    const page = reserve();
    const content = reserve();
    kids.push(page);
    const drawing = scanned
      ? '0.6 g 60 400 480 300 re f'
      : `BT /F1 24 Tf 72 720 Td (Halaman ${n} dari buku uji) Tj 0 -40 Td (kalimat penting nomor kunci${n}x) Tj ET`;
    set(page, `<< /Type /Page /Parent ${tree} 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 ${font} 0 R >> >> /Contents ${content} 0 R >>`);
    let data = Buffer.from(drawing, 'latin1');
    if (lock) data = lock.encrypt(content, data);
    set(content, Buffer.concat([Buffer.from(`<< /Length ${data.length} >>\nstream\n`), data, Buffer.from('\nendstream')]));
  }
  set(tree, `<< /Type /Pages /Count ${pages} /Kids [${kids.map((k) => `${k} 0 R`).join(' ')}] >>`);
  let extra = '';
  if (outline) {
    const root = reserve();
    const targets = [1, Math.ceil(pages / 2), pages];
    const items = targets.map(() => reserve());
    targets.forEach((target, i) => {
      const links = `${i ? ` /Prev ${items[i - 1]} 0 R` : ''}${i + 1 < items.length ? ` /Next ${items[i + 1]} 0 R` : ''}`;
      set(items[i], `<< /Title (Bab ${i + 1}) /Parent ${root} 0 R /Dest [${kids[target - 1]} 0 R /Fit]${links} >>`);
    });
    set(root, `<< /Type /Outlines /First ${items[0]} 0 R /Last ${items.at(-1)} 0 R /Count ${items.length} >>`);
    extra += ` /Outlines ${root} 0 R`;
  }
  if (script) {
    const action = reserve();
    set(action, `<< /S /JavaScript /JS (app.alert\\("jalan"\\); this.submitForm\\("http://127.0.0.1:9/x"\\);) >>`);
    extra += ` /OpenAction ${action} 0 R /Names << /JavaScript << /Names [(a) ${action} 0 R] >> >>`;
  }
  set(catalog, `<< /Type /Catalog /Pages ${tree} 0 R${extra} >>`);
  let trailer = '';
  if (lock) {
    const dictionary = reserve();
    set(dictionary, lock.dictionary);
    trailer = ` /Encrypt ${dictionary} 0 R /ID [<${lock.id}> <${lock.id}>]`;
  }

  const parts = [Buffer.from('%PDF-1.6\n')];
  let at = parts[0].length;
  const offsets = objects.map((body, i) => {
    const bytes = Buffer.concat([Buffer.from(`${i + 1} 0 obj\n`), Buffer.from(body), Buffer.from('\nendobj\n')]);
    const offset = at;
    parts.push(bytes);
    at += bytes.length;
    return offset;
  });
  const table = offsets.map((o) => `${String(o).padStart(10, '0')} 00000 n \n`).join('');
  parts.push(Buffer.from(`xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${table}trailer\n<< /Size ${objects.length + 1} /Root ${catalog} 0 R${trailer} >>\nstartxref\n${at}\n%%EOF\n`));
  writeFileSync(file, Buffer.concat(parts));
}

export function makeBroken(file) {
  writeFileSync(file, '%PDF-1.6\nthis was cut off before any object\n');
}
