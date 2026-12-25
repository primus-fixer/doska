// Привычки и фото для демо в браузере — проще, чем в ядре (`doska_core::habits` и `photos`).
import type { Amount, Done, Habit, NewHabit, NewPhoto } from './api';
import { act, state, today } from './demoBook';
import { samplePhoto, type HabitRow } from './demoSamples';
import { add, diff, monday, weekday, type Day } from './dates';

const inRange = (d: Day, from: Day, to: Day) => from <= d && d <= to;
const wanted = (h: HabitRow, d: Day) => 'times' in h.often || h.often.days.includes(weekday(d) + 1);
/** Начало — день, когда завели, или первая отметка, если её поставили раньше. */
const startOf = (h: HabitRow) => h.marks.reduce((a, { day }) => (day < a ? day : a), h.from);
const doneOf = (h: HabitRow) => h.marks.filter((m) => m.n >= m.of).map((m) => m.day);

/** Сколько раз привычка была нужна с `from` по `to`, но не позже сегодняшнего дня. */
function planOf(h: HabitRow, from: Day, to: Day): number {
  const a = [from, startOf(h)].sort()[1];
  const b = [to, today(), h.until ?? to].sort()[0];
  if (a > b) return 0;
  const days = diff(a, b) + 1;
  if ('times' in h.often) return Math.max(1, Math.round((h.often.times * days) / 7));
  return Array.from({ length: days }, (_, i) => add(a, i)).filter((d) => wanted(h, d)).length;
}

/** Серия. Сегодня ещё не кончилось и её не прерывает; пропущенный день покрывает лишняя отметка той же недели: тренировку
 * перенесли. У «4 раз в неделю» считаются недели. */
function runOf(h: HabitRow): Habit['run'] {
  const done = new Set(doneOf(h));
  const end = [today(), h.until ?? today()].sort()[0];
  let [now, best] = [0, 0];
  const hit = (ok: boolean, over: boolean) => {
    if (ok) best = Math.max(best, ++now);
    else if (over) now = 0;
  };
  for (let w = monday(startOf(h)); w <= end; w = add(w, 7)) {
    const days = Array.from({ length: 7 }, (_, i) => add(w, i)).filter((d) => d >= startOf(h) && d <= end);
    if ('times' in h.often) hit(days.filter((d) => done.has(d)).length >= h.often.times, add(w, 6) < today());
    else {
      let extra = days.filter((d) => done.has(d) && !wanted(h, d)).length;
      for (const d of days.filter((x) => wanted(h, x))) hit(done.has(d) || (d < today() && extra-- > 0), d < today());
    }
  }
  return { now: h.until && h.until < today() ? 0 : now, best };
}

const edit = (f: (list: HabitRow[]) => HabitRow[], session: string | null = null): Promise<Done> =>
  act(session, () => {
    const s = state();
    s.habits = f(s.habits);
  });
const change = (id: string, f: (h: HabitRow) => HabitRow, session: string | null = null) => edit((list) => list.map((h) => (h.id === id ? f(h) : h)), session);
/** Цель поменяли сегодня: сегодняшний день считается по новой, прошлые — как было. */
const regoal = (h: HabitRow): HabitRow => ({ ...h, marks: h.marks.map((m) => (m.day === today() ? { ...m, of: h.goal?.n ?? 1 } : m)) });

export const demoHabits = {
  habits: async (from: Day, to: Day): Promise<Habit[]> =>
    state()
      .habits.filter((h) => !h.gone && ((startOf(h) <= to && (!h.until || h.until >= from)) || h.marks.some((m) => inRange(m.day, from, to))))
      .map((h) => {
        const { marks, gone, ...rest } = h;
        const here = marks.filter((m) => inRange(m.day, from, to));
        return { ...rest, done: doneOf({ ...h, marks: here }).sort(), counts: here.filter((m) => m.of > 1), plan: planOf(h, from, to), run: runOf(h) };
      }),
  habitSave: (id: string, h: NewHabit, session: string | null) => {
    const text = h.text.trim();
    if (!text) return Promise.reject('Назовите привычку');
    return edit((list) => (list.some((x) => x.id === id) ? list.map((x) => (x.id === id ? regoal({ ...x, ...h, text }) : x)) : [...list, { ...h, id, text, from: today(), until: null, marks: [] }]), session);
  },
  habitMark: (id: string, day: Day, amount: Amount, session: string | null = null) =>
    change(
      id,
      (h) => {
        const was = h.marks.find((m) => m.day === day);
        const n = Math.max(0, 'by' in amount ? (was?.n ?? 0) + amount.by : amount.n);
        return { ...h, marks: [...h.marks.filter((m) => m.day !== day), ...(n ? [{ day, n, of: was?.of ?? h.goal?.n ?? 1 }] : [])] };
      },
      session,
    ),
  habitMove: (id: string, by: -1 | 1) =>
    edit((list) => {
      const at = list.findIndex((h) => h.id === id);
      const next = [...list];
      const [h] = next.splice(at, 1);
      next.splice(Math.max(0, at + by), 0, h);
      return next;
    }),
  habitEnd: (id: string, until: Day | null) => change(id, (h) => ({ ...h, until })),
  habitRemove: (id: string) => change(id, (h) => ({ ...h, gone: Date.now() })),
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
/** `?late` — снимки приходят на две секунды позже записей, как при обмене с другим устройством. */
const late = typeof location !== 'undefined' && new URLSearchParams(location.search).has('late') ? Date.now() + 2000 : 0;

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
  blobUrl: async (id: string) => (Date.now() < late ? null : (blobs.get(id) ?? samplePhoto(id))),
  photoShare: async (): Promise<string> => {
    throw 'В версии для браузера снимок не сохранить: это умеет сама «Доска»';
  },
};
