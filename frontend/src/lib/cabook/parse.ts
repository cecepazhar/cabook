/**
 * What the user types, turned into the decimal text the core accepts, and back.
 * Numbers stay text the whole way: no floating point touches money or quantities.
 */

/** Moves the decimal point `places` to the right (negative: left). */
export function shift(decimal: string, places: number): string {
  const negative = decimal.startsWith('-');
  const [whole, fraction = ''] = decimal.replace('-', '').split('.');
  const digits = whole + fraction;
  let point = whole.length + places;
  const padded = point < 0 ? '0'.repeat(-point) + digits : digits.padEnd(point, '0');
  point = Math.max(point, 0);
  const left = padded.slice(0, point).replace(/^0+(?=\d)/, '') || '0';
  const right = padded.slice(point).replace(/0+$/, '');
  const out = right ? `${left}.${right}` : left;
  return negative && out !== '0' ? `-${out}` : out;
}

/**
 * Indonesian input: "1.500.000" is one and a half million and "2,5" is two and a half.
 * `null` when the text is not a number; `''` when it is empty.
 */
export function toDecimal(text: string): string | null {
  let t = text.replace(/\s|Rp|%/gi, '');
  if (t === '') return '';
  if (t.includes(',')) t = t.replace(/\./g, '').replace(',', '.');
  else if (/^-?\d{1,3}(\.\d{3})+$/.test(t)) t = t.replace(/\./g, '');
  return /^-?\d+(\.\d+)?$/.test(t) ? t : null;
}

/** Stored decimal text as the user reads it. */
export function fromDecimal(value: string, group: boolean): string {
  const negative = value.startsWith('-');
  const [whole, fraction] = value.replace('-', '').split('.');
  const left = group ? whole.replace(/\B(?=(\d{3})+(?!\d))/g, '.') : whole;
  const out = fraction ? `${left},${fraction}` : left;
  return negative ? `-${out}` : out;
}
