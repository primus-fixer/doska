// Время на шкале дня: что на ней стоит и сколько его занято.
import type { Line } from './api';
import { span, toMin } from './dates';

/** Без длительности дело занимает полчаса. */
export const HALF = 30;
/** На шкале — всё со временем, кроме следов и событий на несколько дней. */
export const timed = (list: Line[]) => list.filter((l) => l.time && !l.moved && !l.until);
/** Место времени на шкале, минут: ночные часы до начала дня (`start`) — после полуночи, в самом низу. */
export const at = (time: string, start: number) => toMin(time) + (toMin(time) < start * 60 ? 1440 : 0);

/** Занятое время, минут: пересечения считаются один раз, заметки — нет. */
export function busy(list: Line[], start: number): number {
  const spans = timed(list)
    .filter((l) => l.kind !== 'note')
    .map((l) => [at(l.time!, start), at(l.time!, start) + (l.dur ?? HALF)])
    .sort((a, b) => a[0] - b[0]);
  let sum = 0;
  let end = 0;
  for (const [a, b] of spans) {
    sum += Math.max(0, b - Math.max(a, end));
    end = Math.max(end, b);
  }
  return sum;
}
export const busyText = (list: Line[], start: number) => (busy(list, start) ? `Занято ${span(busy(list, start))}` : 'Время свободно');
