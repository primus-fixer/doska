// Страницы на экране: что показано, лежит здесь; после каждой правки и после обмена перечитывается у ядра. Правки идут
// строго друг за другом. То, что видно сразу (отметка, текст), меняется на экране до ответа ядра.
import { useEffect, useState, useSyncExternalStore, type Dispatch, type SetStateAction } from 'react';
import { api, type Amount, type DaySum, type Done, type Habit, type Line, type Now, type Packs, type Page, type StatAsk, type Stats, type Tag } from './api';
import type { Day } from './dates';
import { marked } from './habits';

type Key = string;
const SOMEDAY = 'someday';
const keyOf = (day: Day | null): Key => day ?? SOMEDAY;
const dayOf = (key: Key): Day | null => (key === SOMEDAY ? null : key);

const pages = new Map<Key, Page>();
const sums = new Map<Key, DaySum[]>();
const habits = new Map<Key, Habit[]>();
/** Что сейчас на экране: дни, отрезки календаря и привычек — и сколько раз. */
const shown = { pages: new Map<Key, number>(), sums: new Map<Key, number>(), habits: new Map<Key, number>() };
let now: Now | null = null;
let version = 0;
const subs = new Set<() => void>();
/** Чтение не удалось — экран покажет ошибку (или вход, если «Доска» заблокирована). */
let complain: (e: unknown) => void = () => undefined;

const subscribe = (f: () => void) => {
  subs.add(f);
  return () => void subs.delete(f);
};
const bump = () => {
  version++;
  subs.forEach((f) => f());
};

let queue: Promise<unknown> = Promise.resolve();
/** По очереди: следующая команда уходит, когда закончилась прежняя. */
function inOrder<T>(f: () => Promise<T>): Promise<T> {
  const p = queue.then(f, f);
  queue = p.catch(() => undefined);
  return p;
}

const zone = () => {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || null;
  } catch {
    return null;
  }
};

/** Сколько правок ещё не записано: пока они есть, прочитанное раньше них на экран не ставим. */
let writing = 0;
let turn = 0;

const parseSpan = (k: Key) => k.split('..') as [Day, Day];

/** Перечитывает всё, что на экране, и часы. */
export async function reload(): Promise<void> {
  const mine = ++turn;
  try {
    const days = [...shown.pages.keys()];
    const spans = [...shown.sums.keys()];
    const kept = [...shown.habits.keys()];
    const got = await inOrder(() =>
      Promise.all([
        api.now(zone()),
        days.length ? api.pages(days.map(dayOf)) : [],
        Promise.all(spans.map((k) => api.days(...parseSpan(k)))),
        Promise.all(kept.map((k) => api.habits(...parseSpan(k)))),
      ]),
    );
    if (mine !== turn || writing) return;
    const [n, list, dots, marks] = got;
    now = n;
    pages.clear();
    sums.clear();
    habits.clear();
    list.forEach((p) => pages.set(keyOf(p.day), p));
    spans.forEach((k, i) => sums.set(k, dots[i]));
    kept.forEach((k, i) => habits.set(k, marks[i]));
    bump();
  } catch (e) {
    complain(e);
  }
}

/** Только часы: наступил ли новый день. */
export async function tick(): Promise<void> {
  try {
    const n = await inOrder(() => api.now(zone()));
    const turned = now && n.day !== now.day;
    if (!now || JSON.stringify({ ...n, next: 0 }) !== JSON.stringify({ ...now, next: 0 })) {
      now = n;
      bump();
    }
    // Сменился день или пояс: дела с поясом могли встать на другую страницу.
    if (turned) await reload();
  } catch (e) {
    complain(e);
  }
}

let asked = new Set<Key>();
/** Дочитывает страницы, которых ещё нет, — одним запросом. */
function fetchMissing(days: Key[]) {
  const fresh = days.filter((k) => !pages.has(k) && !asked.has(k));
  if (!fresh.length) return;
  const first = asked.size === 0;
  fresh.forEach((k) => asked.add(k));
  if (!first) return;
  queueMicrotask(async () => {
    const list = [...asked];
    asked = new Set();
    try {
      const got = await inOrder(() => api.pages(list.map(dayOf)));
      if (writing) return void reload();
      got.forEach((p) => pages.set(keyOf(p.day), p));
      bump();
    } catch (e) {
      complain(e);
    }
  });
}

function show(map: Map<Key, number>, keys: Key[]) {
  keys.forEach((k) => map.set(k, (map.get(k) ?? 0) + 1));
  return () =>
    keys.forEach((k) => {
      const n = (map.get(k) ?? 1) - 1;
      if (n) map.set(k, n);
      else map.delete(k);
    });
}

/** Меняется после каждой правки и обмена: пора перечитать то, чего на страницах нет. */
export const useVersion = () => useSyncExternalStore(subscribe, () => version);

/** Страницы дней; пока читаются — `undefined`. */
export function usePages(days: (Day | null)[]): (Page | undefined)[] {
  useVersion();
  const keys = days.map(keyOf);
  const all = keys.join(' ');
  useEffect(() => {
    const off = show(shown.pages, keys);
    fetchMissing(keys);
    return off;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [all]);
  return keys.map((k) => pages.get(k));
}

export const usePage = (day: Day | null): Page | undefined => usePages([day])[0];

/** Соседние дни — заранее: перелистывание без ожидания. */
export const prefetch = (days: Day[]) => fetchMissing(days);

/** Что стоит по дням с `from` по `to` — для календаря. */
export function useDays(from: Day, to: Day): Map<Day, DaySum> {
  useVersion();
  const key = `${from}..${to}`;
  useEffect(() => {
    const off = show(shown.sums, [key]);
    if (!sums.has(key))
      inOrder(() => api.days(from, to)).then((s) => {
        sums.set(key, s);
        bump();
      }, complain);
    return off;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return new Map((sums.get(key) ?? []).map((s) => [s.day, s]));
}

/** Привычки, которые шли с `from` по `to`, с отметками; пока читаются — `undefined`. */
export function useHabits(from: Day, to: Day): Habit[] | undefined {
  useVersion();
  const key = `${from}..${to}`;
  useEffect(() => {
    const off = show(shown.habits, [key]);
    if (!habits.has(key))
      inOrder(() => api.habits(from, to)).then((list) => {
        habits.set(key, list);
        bump();
      }, complain);
    return off;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return habits.get(key);
}
/** Привычка, которая уже есть на экране. */
export const findHabit = (id: string): Habit | undefined => [...habits.values()].flat().find((h) => h.id === id);
/** Отметка видна сразу, не дожидаясь ядра. */
export function patchHabit(id: string, day: Day, amount: Amount) {
  for (const [k, list] of habits) {
    const [from, to] = parseSpan(k);
    if (day < from || day > to) continue;
    habits.set(
      k,
      list.map((h) => (h.id === id ? marked(h, day, amount) : h)),
    );
  }
}

/** Строка целиком, где бы она ни стояла: для карточки. Перечитывается после каждой правки и обмена. */
export function useLine(id: string, fresh?: Line): [Line | null, Dispatch<SetStateAction<Line | null>>] {
  const v = useVersion();
  const [line, setLine] = useState<Line | null>(() => fresh ?? find(id) ?? null);
  useEffect(() => {
    if (fresh) return;
    let alive = true;
    inOrder(() => api.line(id)).then((l) => alive && !writing && setLine(l), complain);
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id, v]);
  return [line, setLine];
}

/** То, чего нет на страницах: читается сразу и после каждой правки и обмена. Пока не прочитано — `null`. */
function useRead<T>(f: () => Promise<T>): T | null {
  const v = useVersion();
  const [got, set] = useState<T | null>(null);
  useEffect(() => {
    let alive = true;
    inOrder(f).then((x) => alive && !writing && set(x), complain);
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [v]);
  return got;
}

/** Недоделанное с прошлых страниц. */
export const useLeftovers = () => useRead<Line[]>(api.leftovers);
export const useSets = () => useRead<Packs>(api.sets);
const NONE: Tag[] = [];
/** Метки, которые уже есть: частые — первыми. */
export const useTags = () => useRead<Tag[]>(api.tags) ?? NONE;

/** Итоги за дни, о которых спросили. Пока читаются другие — прежние: экран не мигает; `null` в вопросе — не читать. */
export function useStats(ask: StatAsk | null): Stats | null {
  const v = useVersion();
  const [got, set] = useState<Stats | null>(null);
  const key = JSON.stringify(ask);
  useEffect(() => {
    if (!ask) return;
    let alive = true;
    inOrder(() => api.stats(ask)).then((s) => alive && !writing && set(s), complain);
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, v]);
  return got;
}

/** Который сейчас день и час; `null` — ещё не прочитано. */
export function useNow(): Now | null {
  useVersion();
  return now;
}

export function setComplain(f: (e: unknown) => void) {
  complain = f;
}

/** Все строки страницы по порядку. */
export const linesOf = (p: Page | undefined): Line[] => (p ? [...p.spans, ...p.top, ...p.rest] : []);
/** Строка на экране по номеру (не след). */
export function find(id: string): Line | undefined {
  for (const p of pages.values()) {
    const l = linesOf(p).find((x) => x.id === id && !x.moved);
    if (l) return l;
  }
  return undefined;
}
export const pageOf = (day: Day | null) => pages.get(keyOf(day));

/** Меняет строку на экране, не дожидаясь ядра; `null` — она ушла с этой страницы. */
export function patch(id: string, p: Partial<Line> | null) {
  const map = (list: Line[]) => list.flatMap((l) => (l.id === id && !l.moved ? (p ? [{ ...l, ...p }] : []) : [l]));
  for (const [k, v] of pages) pages.set(k, { ...v, spans: map(v.spans), top: map(v.top), rest: map(v.rest) });
}

/** Ставит на экран новую строку после `after` (нет такой — в конец). */
export function insert(line: Line, after: string | null) {
  const p = pages.get(keyOf(line.day));
  if (!p) return;
  const at = after ? p.rest.findIndex((l) => l.id === after) : -1;
  const rest = at < 0 ? [...p.rest, line] : [...p.rest.slice(0, at + 1), line, ...p.rest.slice(at + 1)];
  pages.set(keyOf(line.day), { ...p, rest });
}

/** Правка: сразу на экране (`local`), потом в ядре, потом перечитать. Не вышло — экран вернётся к тому, что в базе, а
 * ошибка уйдёт вызвавшему. */
export async function act<T extends Done>(run: () => Promise<T>, local?: () => void): Promise<T> {
  if (local) {
    local();
    bump();
  }
  writing++;
  try {
    return await inOrder(run);
  } finally {
    writing--;
    await reload();
  }
}

/** «Вернуть»: действие по номеру или последнее. */
export async function undo(number: number | null): Promise<boolean> {
  writing++;
  try {
    return await inOrder(() => api.undo(number));
  } finally {
    writing--;
    await reload();
  }
}

/** Новый номер строки: 16 шестнадцатеричных знаков. */
export const newId = () => Array.from(crypto.getRandomValues(new Uint8Array(8)), (b) => b.toString(16).padStart(2, '0')).join('');
