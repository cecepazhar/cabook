import type { Field, Value } from './types';
import { toDecimal } from './parse';

/** Reads the value of a sibling field, including a value not yet saved. */
export type ValueLookup = (key: string) => Value;

/** Same rule as planner-engine's `Value::equals` for a `show_if` condition. */
export function valueMatches(value: Value, eq: string): boolean {
  if (value === null || value === undefined) return false;
  if (Array.isArray(value)) return value.includes(eq);
  if (value === eq) return true;
  const left = toDecimal(value);
  const right = toDecimal(eq);
  if (left === null || right === null || left === '' || right === '') return false;
  return Number(left) === Number(right);
}

/** A field with `show_if` is shown only while the field it names has the given value. */
export function visibleField(field: Field, valueOf: ValueLookup): boolean {
  const rule = field.show_if;
  return !rule || valueMatches(valueOf(rule.field), rule.eq);
}
