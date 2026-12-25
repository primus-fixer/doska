// Привычки: что показать. Сколько раз привычка была нужна, считает ядро.
import type { Habit, Often } from './api';
import { SHORT, plural, weekday, type Day } from './dates';

export const EVERY: number[] = [1, 2, 3, 4, 5, 6, 7];

/** Идёт ли она в этот день: её уже завели и ещё не закончили. */
export const goes = (h: Habit, d: Day) => h.from <= d && (!h.until || d <= h.until);
/** Нужна ли она в этот день недели; «столько-то раз в неделю» — в любой. */
export const wanted = (h: Habit, d: Day) => 'times' in h.often || h.often.days.includes(weekday(d) + 1);
export const isDone = (h: Habit, d: Day) => h.done.includes(d);
/** Показывать ли её в этот день: идёт и нужна — или всё равно отмечена. */
export const due = (h: Habit, d: Day) => (goes(h, d) && wanted(h, d)) || isDone(h, d);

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
