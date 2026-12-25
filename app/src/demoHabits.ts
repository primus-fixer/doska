// Привычки и фото для демо в браузере — проще, чем в ядре (`doska_core::habits` и `photos`).
import type { Done, Habit, NewHabit, NewPhoto } from './api';
import { act, state, today } from './demoBook';
import { samplePhoto, type HabitRow } from './demoSamples';
import { add, diff, weekday, type Day } from './dates';

const inRange = (d: Day, from: Day, to: Day) => from <= d && d <= to;
const wanted = (h: HabitRow, d: Day) => 'times' in h.often || h.often.days.includes(weekday(d) + 1);
/** Начало — день, когда завели, или первая отметка, если её поставили раньше. */
const startOf = (h: HabitRow) => h.marks.reduce((a, d) => (d < a ? d : a), h.from);

/** Сколько раз привычка была нужна с `from` по `to`, но не позже сегодняшнего дня. */
function planOf(h: HabitRow, from: Day, to: Day): number {
  const a = [from, startOf(h)].sort()[1];
  const b = [to, today(), h.until ?? to].sort()[0];
  if (a > b) return 0;
  const days = diff(a, b) + 1;
  if ('times' in h.often) return Math.max(1, Math.round((h.often.times * days) / 7));
  return Array.from({ length: days }, (_, i) => add(a, i)).filter((d) => wanted(h, d)).length;
}

const edit = (f: (list: HabitRow[]) => HabitRow[], session: string | null = null): Promise<Done> =>
  act(session, () => {
    const s = state();
    s.habits = f(s.habits);
  });
const change = (id: string, f: (h: HabitRow) => HabitRow) => edit((list) => list.map((h) => (h.id === id ? f(h) : h)));

export const demoHabits = {
  habits: async (from: Day, to: Day): Promise<Habit[]> =>
    state()
      .habits.filter((h) => (startOf(h) <= to && (!h.until || h.until >= from)) || h.marks.some((d) => inRange(d, from, to)))
      .map(({ marks, ...h }) => ({ ...h, done: marks.filter((d) => inRange(d, from, to)).sort(), plan: planOf({ ...h, marks }, from, to) })),
  habitSave: (id: string, h: NewHabit, session: string | null) => {
    const text = h.text.trim();
    if (!text) return Promise.reject('Назовите привычку');
    return edit((list) => (list.some((x) => x.id === id) ? list.map((x) => (x.id === id ? { ...x, ...h, text } : x)) : [...list, { ...h, id, text, from: today(), until: null, marks: [] }]), session);
  },
  habitMark: (id: string, day: Day, on: boolean) => change(id, (h) => ({ ...h, marks: on ? [...new Set([...h.marks, day])] : h.marks.filter((d) => d !== day) })),
  habitMove: (id: string, by: -1 | 1) =>
    edit((list) => {
      const at = list.findIndex((h) => h.id === id);
      const next = [...list];
      const [h] = next.splice(at, 1);
      next.splice(Math.max(0, at + by), 0, h);
      return next;
    }),
  habitEnd: (id: string, until: Day | null) => change(id, (h) => ({ ...h, until })),
  habitRemove: (id: string) => edit((list) => list.filter((h) => h.id !== id)),
};

/* ---------- Фото ---------- */

const blobs = new Map<string, string>();
const jpeg = (base64: string) => `data:image/jpeg;base64,${base64}`;
let n = 0;
const keep = (base64: string) => {
  const id = `blob-${++n}`;
  blobs.set(id, jpeg(base64));
  return id;
};
const lineOf = (id: string) => {
  const it = state().items.find((i) => i.id === id);
  if (!it) throw 'Этой строки уже нет';
  return it;
};

/** Больше фото у одной строки не нужно, а базе тяжело. */
const MAX = 10;

export const demoPhotos = {
  photoAdd: (line: string, p: NewPhoto, session: string | null) =>
    act(session, () => {
      const it = lineOf(line);
      if (it.photos.length >= MAX) throw `У одной строки — не больше ${MAX} фото`;
      it.photos = [...it.photos, { id: p.id, photo: keep(p.data), small: keep(p.small), w: p.w, h: p.h, size: Math.round((p.data.length * 3) / 4) }];
    }),
  photoRemove: (line: string, id: string) =>
    act(null, () => {
      const it = lineOf(line);
      it.photos = it.photos.filter((p) => p.id !== id);
    }),
  blobUrl: async (id: string) => blobs.get(id) ?? samplePhoto(id),
  photoShare: async (): Promise<string> => {
    throw 'В версии для браузера снимок не сохранить: это умеет сама «Доска»';
  },
};
