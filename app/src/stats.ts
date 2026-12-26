// Итоги: какой период открыт и что о нём сказать словами. Числа по дням считает ядро.
import type { Both, Filter, Ink, StatLine, Stats, Tally, Term } from './api';
import { MONTHS, MONTHS_IN, MONTH_NAMES, WEEKDAYS, add, dayMonth, daysIn, diff, make, monday, parts, plural, range, span, stepMonth, weekday, type Day } from './dates';
import { filterText } from './filter';

const INKS: Ink[] = ['own', 'work'];

/** Первый и последний день. */
export type Range = [Day, Day];
type Whole = Exclude<Term, 'days'>;

/** Неделя, месяц или год, в которых стоит этот день. */
export function termOf(t: Whole, d: Day): Range {
  const { y, m } = parts(d);
  if (t === 'week') return [monday(d), add(monday(d), 6)];
  if (t === 'month') return [make(y, m, 1), make(y, m, daysIn(y, m))];
  return [make(y, 1, 1), make(y, 12, 31)];
}

/** Тот же день недели, то же число или тот же день года в соседнем периоде. */
export function stepTerm(t: Whole, d: Day, n: 1 | -1): Day {
  if (t === 'week') return add(d, 7 * n);
  const { y, m, d: num } = parts(d);
  const to = t === 'month' ? stepMonth({ y, m }, n) : { y: y + n, m };
  return make(to.y, to.m, Math.min(num, daysIn(to.y, to.m)));
}

export const longOf = ([a, b]: Range) => diff(a, b) + 1;
/** Свои дни листаются на столько же дней. */
export const stepRange = ([a, b]: Range, n: 1 | -1): Range => [add(a, n * longOf([a, b])), add(b, n * longOf([a, b]))];

/** Те же дни раньше — для сравнения. Период ещё идёт — по тот же день недели, месяца или года; у своих дней — столько же
 * дней перед ними. */
export function beforeOf(t: Term, [a, b]: Range, today: Day): Range {
  if (t !== 'days') return [termOf(t, stepTerm(t, a, -1))[0], b >= today && a <= today ? stepTerm(t, today, -1) : termOf(t, stepTerm(t, a, -1))[1]];
  const n = longOf([a, b < today ? b : today < a ? a : today]);
  return [add(a, -n), add(a, -1)];
}

/** «21–27 декабря», «Декабрь 2026», «2026 год». */
export function termTitle(t: Term, [a, b]: Range, short = false): string {
  const { y, m } = parts(a);
  if (t === 'month') return `${MONTH_NAMES[m - 1]} ${y}`;
  if (t === 'year') return `${y} год`;
  return a === b ? dayMonth(a) : range(a, b, short);
}

/** После «за»: «21–27 декабря», «декабрь 2026 года», «2026 год». */
export const termFor = (t: Term, r: Range) => (t === 'month' ? `${termTitle(t, r).toLowerCase()} года` : termTitle(t, r));

/** Считать всё или только личное, только рабочее. */
export type Only = Ink | null;
export const sumOf = (x: Both<number>, only: Only) => (only ? x[only] : x.own + x.work);
export const pairOf = (x: Both<[number, number]>, only: Only): [number, number] => (only ? x[only] : [x.own[0] + x.work[0], x.own[1] + x.work[1]]);
export const mine = <T extends { ink: Ink }>(list: T[], only: Only) => (only ? list.filter((l) => l.ink === only) : list);

/** Дела за несколько дней вместе. */
export function tally(days: Both<Tally>[], only: Only): Tally {
  const out: Tally = { done: 0, left: 0, ahead: 0, dropped: 0 };
  for (const d of days)
    for (const ink of INKS) {
      if (only && ink !== only) continue;
      for (const k of Object.keys(out) as (keyof Tally)[]) out[k] += d[ink][k];
    }
  return out;
}
export const total = (t: Tally) => t.done + t.left + t.ahead + t.dropped;

/** «Неделей раньше — 27 из 35»; этот период ещё идёт — за столько же дней прошлого. Записи начались посреди прошлого
 * периода — сравнивать не с чем. */
export function beforeText(t: Term, s: Stats, today: Day, only: Only): string {
  const [done, all] = pairOf(s.before, only);
  const [a, b] = beforeOf(t, [s.from, s.to], today);
  if (!all || !s.first || s.first > a) return '';
  if (t === 'days') return `За ${daysText(longOf([a, b]))} до этого — ${done} из ${all}`;
  const was = parts(a);
  if (s.to >= today) return `За те же дни ${{ week: 'прошлой недели', month: MONTHS[was.m - 1], year: `${was.y} года` }[t]} — ${done}`;
  return `${{ week: 'Неделей раньше', month: `В ${MONTHS_IN[was.m - 1]}`, year: `В ${was.y} году` }[t]} — ${done} из ${all}`;
}

const middle = (list: number[]) => [...list].sort((a, b) => a - b)[Math.floor(list.length / 2)];
/** Сколько дел обычно делается за день — по дням, когда они были: в будни и, если набралось, отдельно в выходные. Дней
 * мало — `null`: об «обычно» говорить рано. */
export function usual(s: Stats, today: Day, only: Only): string | null {
  const lived = s.days.filter((d) => d.day < today && total(tally([d], only)) > 0);
  const count = (off: boolean) => lived.filter((d) => d.off === off).map((d) => tally([d], only).done);
  const [work, off] = [count(false), count(true)];
  if (work.length < 5) return null;
  return off.length < 3 || middle(off) === middle(work) ? String(middle(work)) : `${middle(work)}, в выходные ${middle(off)}`;
}

/** В среднем сделано по дням недели: понедельники, вторники… Сегодня ещё идёт и не считается. */
export function byWeekday(s: Stats, today: Day, only: Only): (number | null)[] {
  return Array.from({ length: 7 }, (_, w) => {
    const list = s.days.filter((d) => weekday(d.day) === w && d.day < today && (!s.first || d.day >= s.first));
    return list.length ? tally(list, only).done / list.length : null;
  });
}

/** День, когда сделано больше всего; несколько таких — последний. */
export function best(s: Stats, only: Only): { day: Day; n: number } | null {
  let out: { day: Day; n: number } | null = null;
  for (const d of s.days) {
    const n = tally([d], only).done;
    if (n && n >= (out?.n ?? 0)) out = { day: d.day, n };
  }
  return out;
}

/** «26 ч 30 мин», а больше десяти часов — «112 ч». */
export const hoursText = (min: number) => (min < 600 ? span(min) : `${Math.round(min / 60)}\u00a0ч`);
export const tasks = (n: number) => `${n}\u00a0${plural(n, 'дело', 'дела', 'дел')}`;
export const daysText = (n: number) => `${n}\u00a0${plural(n, 'день', 'дня', 'дней')}`;

/** Одно число с десятыми: «4,3», а «4,0» — просто «4». */
export const tenth = (x: number) => String(Math.round(x * 10) / 10).replace('.', ',');

/** Не сделанное: повтор — одной строкой, сколько бы дней он ни пропустил. */
export function together(list: StatLine[]): (StatLine & { days: Day[] })[] {
  const out = new Map<string, StatLine & { days: Day[] }>();
  for (const l of list) {
    const key = l.repeat ? l.id.split('@')[0] : l.id;
    const was = out.get(key);
    if (was) was.days.push(l.day);
    else out.set(key, { ...l, days: [l.day] });
  }
  return [...out.values()];
}

/** Строки по дням, в том же порядке. */
export function daily<T extends { day: Day }>(list: T[]): [Day, T[]][] {
  const out = new Map<Day, T[]>();
  for (const l of list) out.set(l.day, [...(out.get(l.day) ?? []), l]);
  return [...out];
}

/** Сделанное — текстом, чтобы вставить в отчёт или письмо. */
export function reportText(s: Stats, only: Only, filter: Filter): string {
  const ink = filter.ink ?? only;
  const what = ink ? { own: 'Сделано личного', work: 'Сделано по работе' }[ink] : 'Сделано';
  const rest = filterText({ ...filter, ink: null }).toLowerCase();
  const head = `${what} за ${termFor(s.term, [s.from, s.to])}${rest && ` (${rest})`}`;
  const body = daily(mine(s.done, only)).map(([d, list]) => `${dayMonth(d)}, ${WEEKDAYS[weekday(d)]}\n${list.map((l) => `— ${l.text}`).join('\n')}`);
  return [head, ...body].join('\n\n');
}
