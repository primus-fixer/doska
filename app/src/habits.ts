// Привычки: что показать. Сколько раз привычка была нужна и какая у неё серия, считает ядро.
import type { Amount, Habit, Often } from './api';
import { SHORT, plural, weekday, type Day } from './dates';

export const EVERY: number[] = [1, 2, 3, 4, 5, 6, 7];

/** Идёт ли она в этот день: её уже завели и ещё не закончили. */
export const goes = (h: Habit, d: Day) => h.from <= d && (!h.until || d <= h.until);
/** Нужна ли она в этот день недели; «столько-то раз в неделю» — в любой. */
export const wanted = (h: Habit, d: Day) => 'times' in h.often || h.often.days.includes(weekday(d) + 1);
export const isDone = (h: Habit, d: Day) => h.done.includes(d);
/** Сколько сделано за день и сколько нужно. */
export function amountOf(h: Habit, d: Day): [number, number] {
  const c = h.counts.find((x) => x.day === d);
  return c ? [c.n, c.of] : [isDone(h, d) ? (h.goal?.n ?? 1) : 0, h.goal?.n ?? 1];
}
/** Какая часть клетки заполнена, 0–1. */
export const partOf = (h: Habit, d: Day) => {
  const [n, of] = amountOf(h, d);
  return isDone(h, d) ? 1 : Math.min(1, n / of);
};
/** Показывать ли её в этот день: идёт и нужна — или всё равно что-то отмечено. */
export const due = (h: Habit, d: Day) => (goes(h, d) && wanted(h, d)) || partOf(h, d) > 0;

/** Привычка после отметки: видно сразу, не дожидаясь ядра. */
export function marked(h: Habit, day: Day, amount: Amount): Habit {
  const [was, of] = amountOf(h, day);
  const n = Math.max(0, 'by' in amount ? was + amount.by : amount.n);
  return {
    ...h,
    done: [...h.done.filter((d) => d !== day), ...(n >= of ? [day] : [])],
    counts: of > 1 ? [...h.counts.filter((c) => c.day !== day), ...(n ? [{ day, n, of }] : [])] : h.counts,
  };
}

const WHEN = ['по понедельникам', 'по вторникам', 'по средам', 'по четвергам', 'по пятницам', 'по субботам', 'по воскресеньям'];

/** «каждый день», «пн, ср, пт», «4 раза в неделю». */
export function oftenText(o: Often): string {
  if ('times' in o) return `${o.times} ${plural(o.times, 'раз', 'раза', 'раз')} в неделю`;
  const { days } = o;
  if (days.length === 7) return 'каждый день';
  if (days.length === 1) return WHEN[days[0] - 1];
  // Подряд — от и до: «пн–пт».
  if (days.length > 2 && days[days.length - 1] - days[0] === days.length - 1) return `${SHORT[days[0] - 1]}–${SHORT[days[days.length - 1] - 1]}`;
  return days.map((d) => SHORT[d - 1]).join(', ');
}

/** «18 из 25»; пока ни разу не была нужна — просто сколько отмечено. */
export const sumText = (h: Habit) => (h.plan ? `${h.done.length} из ${h.plan}` : String(h.done.length));

/** «3 из 8 стаканов». */
export const amountText = (n: number, of: number, unit = '') => `${n} из ${of}${unit && ` ${unit}`}`;

/** «7 дней», «5 раз», «3 недели» — чем меряют серию. */
export function runLength(o: Often, n: number): string {
  const [one, few, many] = 'times' in o ? ['неделя', 'недели', 'недель'] : o.days.length === 7 ? ['день', 'дня', 'дней'] : ['раз', 'раза', 'раз'];
  return `${n} ${plural(n, one, few, many)}`;
}
/** Серию видно со второго раза: один — ещё не подряд. */
export const hasRun = (h: Habit) => h.run.now > 1;
/** «7 дней подряд, лучшая серия — 21»; серии не было — пусто. */
export function runText(h: Habit): string {
  const { now, best } = h.run;
  if (now < 2) return best > 1 ? `Лучшая серия — ${runLength(h.often, best)}` : '';
  return `${runLength(h.often, now)} подряд${best > now ? `, лучшая серия — ${best}` : ' — лучшая серия'}`;
}

/** Сколько прибавляет одно нажатие: до цели — не больше десятка нажатий. */
export const STEPS = [1, 5, 10, 50, 100, 500, 1000, 5000];
export const stepFor = (n: number) => STEPS.filter((s) => s <= n / 3).pop() ?? 1;
