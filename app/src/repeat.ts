// Правило повтора — как его хранит ядро (`doska_core::repeat`). Дни считает ядро; здесь — что показать при выборе.
import { MONTHS, SHORT, parts, plural, weekday, type Day } from './dates';

/** `days` недели: 1 — понедельник, 7 — воскресенье. */
export type Rule = { every: 'day' | 'workday' | 'last' } | { every: 'week' | 'month'; days: number[] } | { every: 'year'; month: number; day: number } | { every: 'days' | 'after'; n: number };

/** Виды повтора на выбор; `last` и `after` — внутри «По числам» и «Через несколько дней». */
export type Kind = 'day' | 'workday' | 'week' | 'month' | 'year' | 'days';
export const KINDS: [Kind, string][] = [
  ['day', 'Каждый день'],
  ['workday', 'По будням'],
  ['week', 'По дням недели'],
  ['month', 'По числам'],
  ['year', 'Раз в год'],
  ['days', 'Через несколько дней'],
];
export const kindOf = (r: Rule): Kind => (r.every === 'last' ? 'month' : r.every === 'after' ? 'days' : r.every);

/** С чего начинается выбор: дни — по дню самого дела. */
export function ruleOf(kind: Kind, day: Day): Rule {
  const { m, d } = parts(day);
  if (kind === 'week') return { every: 'week', days: [weekday(day) + 1] };
  if (kind === 'month') return { every: 'month', days: [d] };
  if (kind === 'year') return { every: 'year', month: m, day: d };
  if (kind === 'days') return { every: 'days', n: 3 };
  return { every: kind };
}

const EVERY = ['каждый понедельник', 'каждый вторник', 'каждую среду', 'каждый четверг', 'каждую пятницу', 'каждую субботу', 'каждое воскресенье'];
const list = (words: string[]) => (words.length > 1 ? `${words.slice(0, -1).join(', ')} и ${words[words.length - 1]}` : words[0]);

/** Правило словами — для дела, которого ещё нет в базе: у записанного слова приходят от ядра. */
export function ruleText(r: Rule): string {
  const period = (n: number) => (n % 7 ? `${n} ${plural(n, 'день', 'дня', 'дней')}` : `${n / 7} ${plural(n / 7, 'неделю', 'недели', 'недель')}`);
  switch (r.every) {
    case 'day':
      return 'каждый день';
    case 'workday':
      return 'по будням';
    case 'last':
      return 'в последний день месяца';
    case 'week':
      if (r.days.length === 7) return 'каждый день';
      if (r.days.length === 6) return `каждый день, кроме ${SHORT.find((_, i) => !r.days.includes(i + 1))}`;
      return r.days.length === 1 ? EVERY[r.days[0] - 1] : `по ${list(r.days.map((d) => SHORT[d - 1]))}`;
    case 'month':
      return `каждое ${list(r.days.map((d) => `${d}-е`))}`;
    case 'year':
      return `каждый год ${r.day}\u00a0${MONTHS[r.month - 1]}`;
    case 'days': {
      const k = r.n % 7 ? r.n : r.n / 7;
      if (r.n < 3) return r.n === 1 ? 'каждый день' : 'через день';
      return r.n === 7 ? 'раз в неделю' : `${k % 10 === 1 && k % 100 !== 11 ? 'раз в' : 'каждые'} ${period(r.n)}`;
    }
    case 'after':
      return `через ${period(r.n)} после выполнения`;
  }
}
