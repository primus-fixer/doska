// Напоминания словами: за сколько напомнить о деле.
import type { Line } from './api';
import { span } from './dates';

/** Что предлагаем о деле со временем: минуты и слова. */
export const LEADS: [number, string][] = [
  [0, 'В срок'],
  [10, 'За 10 минут'],
  [30, 'За полчаса'],
  [60, 'За час'],
  [1440, 'За день'],
  [10080, 'За неделю'],
];
/** О деле без времени «в срок» напоминают в девять утра. */
export const DAY_LEADS: [number, string][] = [
  [0, 'Утром, в 9:00'],
  [1440, 'Накануне, в 9:00'],
  [10080, 'За неделю'],
];

const word = (m: number, timed: boolean): string => {
  const known = (timed ? LEADS : DAY_LEADS).find(([n]) => n === m)?.[1];
  if (known) return known[0].toLowerCase() + known.slice(1);
  return `за ${m % 1440 ? span(m) : `${m / 1440}\u00a0дн.`}`;
};

/** «за час и в срок»; пусто — «не напоминать». */
export const remindText = (before: number[], timed: boolean): string => {
  const list = [...before].sort((a, b) => b - a).map((m) => word(m, timed));
  return list.length ? list.join(' и ') : 'не напоминать';
};

/** За сколько напомнят об этой строке: своё или общая настройка. */
export const leadsOf = (l: Line, common: number[]): number[] => l.remind ?? (l.time ? common : []);

/** Нажали на вариант: добавился или убрался. */
export const flip = (list: number[], m: number): number[] => (list.includes(m) ? list.filter((x) => x !== m) : [...list, m].slice(-5));
