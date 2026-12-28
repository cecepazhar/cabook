import { describe, expect, it } from 'vitest';
import { fromDecimal, shift, toDecimal } from './parse';

describe('number input', () => {
  it('reads Indonesian separators', () => {
    expect(toDecimal('1.500.000')).toBe('1500000');
    expect(toDecimal('Rp 25.000')).toBe('25000');
    expect(toDecimal('2,5')).toBe('2.5');
    expect(toDecimal('1.234,75')).toBe('1234.75');
    expect(toDecimal('2.5')).toBe('2.5');
    expect(toDecimal('')).toBe('');
    expect(toDecimal('abc')).toBeNull();
    expect(toDecimal('1,2,3')).toBeNull();
  });

  it('shows stored values the way they were typed', () => {
    expect(fromDecimal('1500000', true)).toBe('1.500.000');
    expect(fromDecimal('-1234.5', true)).toBe('-1.234,5');
    expect(fromDecimal('604', false)).toBe('604');
  });

  it('converts percentages without rounding errors', () => {
    expect(shift('25', -2)).toBe('0.25');
    expect(shift('7', -2)).toBe('0.07');
    expect(shift('0.07', 2)).toBe('7');
    expect(shift('2.5', -2)).toBe('0.025');
    expect(shift('1', 2)).toBe('100');
  });
});
