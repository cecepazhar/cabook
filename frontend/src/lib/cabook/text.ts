import { getLocale } from '$lib/i18n/index.svelte';
import type { Period, Text, Value } from './types';

/** Edition text in the current language. Indonesian is always present. */
export function tx(text: Text | null | undefined): string {
  if (!text) return '';
  return (getLocale() === 'en' && text.en) || text.id;
}

const intlLocale = () => (getLocale() === 'en' ? 'en-GB' : 'id-ID');

export function formatDate(date: string, options: Intl.DateTimeFormatOptions): string {
  return new Intl.DateTimeFormat(intlLocale(), { ...options, timeZone: 'UTC' }).format(new Date(`${date}T00:00:00Z`));
}

const HIJRI = ['Muharam', 'Safar', 'Rabiulawal', 'Rabiulakhir', 'Jumadilawal', 'Jumadilakhir', 'Rajab', 'Syakban', 'Ramadan', 'Syawal', 'Zulkaidah', 'Zulhijah'];

export const hijriMonth = (month: number): string => HIJRI[month - 1] ?? String(month);

export function periodLabel(p: Period): string {
  const day = { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' } as const;
  if (p.kind === 'book') return '';
  if (p.hijri?.month && p.kind === 'season') return `${hijriMonth(p.hijri.month)} ${p.hijri.year} H`;
  if (p.kind === 'day' && p.from) {
    const gregorian = formatDate(p.from, day);
    return p.key.startsWith('H:') && p.hijri?.day
      ? `${p.hijri.day} ${hijriMonth(p.hijri.month ?? 9)} ${p.hijri.year} H · ${gregorian}`
      : gregorian;
  }
  if (p.kind === 'week' && p.from && p.to) {
    const short = { day: 'numeric', month: 'short' } as const;
    return `${p.key.slice(2).replace('-', ' · ')}: ${formatDate(p.from, short)} – ${formatDate(p.to, { ...short, year: 'numeric' })}`;
  }
  if (p.kind === 'month' && p.from) return formatDate(p.from, { month: 'long', year: 'numeric' });
  if (p.kind === 'quarter') return `Q${p.key.slice(-1)} ${p.key.slice(2, 6)}`;
  return p.key.slice(2);
}

/** Short label for a chart axis. `dated` charts have gaps between days, so they name the month too. */
export function bucketLabel(p: Period, dated = false): string {
  if (p.kind === 'day' && p.key.startsWith('H:') && p.hijri?.day) return String(p.hijri.day);
  if (p.kind === 'day' && p.from) return formatDate(p.from, dated ? { day: 'numeric', month: 'short', year: '2-digit' } : { day: 'numeric' });
  if (p.kind === 'month' && p.from) return formatDate(p.from, { month: 'short' });
  if (p.kind === 'season' && p.hijri) return String(p.hijri.year);
  return p.key.slice(2);
}

export function formatValue(value: Value | undefined, format: string | undefined): string {
  if (value === null || value === undefined) return '–';
  if (Array.isArray(value)) return value.join(', ');
  const n = Number(value);
  if (!Number.isFinite(n)) return value;
  if (format === 'money') {
    return new Intl.NumberFormat(intlLocale(), { style: 'currency', currency: 'IDR', maximumFractionDigits: 0 }).format(n);
  }
  if (format === 'percent') {
    return new Intl.NumberFormat(intlLocale(), { style: 'percent', maximumFractionDigits: 0 }).format(n);
  }
  return new Intl.NumberFormat(intlLocale(), { maximumFractionDigits: 2 }).format(n);
}
