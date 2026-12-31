import { describe, expect, it } from 'vitest';
import { valueMatches, visibleField } from './visibility';
import type { Field, Value } from './types';

const field = (show_if?: Field['show_if']): Field => ({
  key: 'pos-keluar',
  label: { id: 'Pos pengeluaran' },
  type: 'choice',
  computed: false,
  custom: false,
  show_if
});

describe('show_if visibility', () => {
  it('shows a field without a condition', () => {
    expect(visibleField(field(), () => null)).toBe(true);
  });

  it('shows only when the named field has the listed value', () => {
    const f = field({ field: 'jenis', eq: 'keluar' });
    expect(visibleField(f, (key) => (key === 'jenis' ? 'keluar' : null))).toBe(true);
    expect(visibleField(f, (key) => (key === 'jenis' ? 'masuk' : null))).toBe(false);
  });

  it('hides when the named field is empty or missing', () => {
    const f = field({ field: 'jenis', eq: 'keluar' });
    expect(visibleField(f, () => null)).toBe(false);
    expect(visibleField(f, () => '')).toBe(false);
  });

  it('matches list values and numeric text', () => {
    expect(valueMatches(['a', 'b'], 'b')).toBe(true);
    expect(valueMatches(['a'], 'b')).toBe(false);
    expect(valueMatches('1.0', '1')).toBe(true);
    expect(valueMatches('2', '1')).toBe(false);
  });

  it('keeps a hidden value readable through the lookup', () => {
    const values: Record<string, Value> = { jenis: 'masuk', 'pos-masuk': 'gaji', 'pos-keluar': 'belanja' };
    const f = field({ field: 'jenis', eq: 'keluar' });
    expect(visibleField(f, (key) => values[key] ?? null)).toBe(false);
    expect(values['pos-keluar']).toBe('belanja');
  });
});
