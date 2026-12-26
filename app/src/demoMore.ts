// Наборы и поиск для демо в браузере — проще, чем в ядре (`doska_core::sets` и `find`).
import type { Done, Filter, Found, Hit, Line, NewSet, Pack, Packs, Planned, SaidHit, Spots } from './api';
import { add, type Day } from './dates';
import { TRIP, act, demoBook, live, state, today } from './demoBook';
import { demoRead, stem } from './demoRead';
import { fits, isOn } from './filter';

/* ---------- Наборы ---------- */

const packOf = (id: string): Pack => {
  const s = state().sets.find((x) => x.id === id);
  if (!s) throw 'Этого набора уже нет';
  return s;
};

function plan(id: string, first: Day, last: Day, name?: string | null): Planned[] {
  const s = packOf(id);
  const now = today();
  const end = s.long && last > first ? last : first;
  const read = (text: string) => {
    const r = demoRead(text, now, { was: null, skip: [], pen: s.ink, guess: false, typing: false });
    return r.day || r.repeat || !r.text ? { text, time: null, tags: [] } : { text: r.text, time: r.time, tags: r.tags };
  };
  const event: Planned[] = s.event ? [{ ...read(name?.trim() || s.event), day: first, until: end > first ? end : null, kind: 'event', ink: s.ink, late: false, on: true }] : [];
  const lines = s.lines.map((l): Planned => {
    const day = add(l.from === 'first' ? first : end, l.shift);
    const late = day < now;
    return { ...read(l.text), day: late ? now : day, until: null, kind: 'task', ink: s.ink, late, on: !(late && l.from === 'first' && l.shift < 0 && first < now) };
  });
  return [...event, ...lines].sort((a, b) => (a.day < b.day ? -1 : a.day > b.day ? 1 : 0));
}

const id16 = () => Array.from(crypto.getRandomValues(new Uint8Array(8)), (b) => b.toString(16).padStart(2, '0')).join('');

/* ---------- Поиск ---------- */

const plain = (s: string) => s.toLowerCase().replace(/ё/g, 'е');
const EN = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const RU = 'йцукенгшщзхъфывапролджэячсмитьбюё';

/** Слова запроса — началами; `#…` — метки. */
const ask = (q: string) => {
  const all = q.split(/\s+/).filter(Boolean);
  return { tags: all.filter((w) => w.startsWith('#')).map((w) => plain(w.slice(1))).filter(Boolean), words: all.filter((w) => !w.startsWith('#')).map(stem).filter((w) => w.length > 1) };
};
const spots = (text: string, words: string[]): Spots =>
  [...text.matchAll(/[\p{L}\p{N}]+/gu)].filter((m) => words.some((w) => plain(m[0]).startsWith(w))).map((m) => [m.index, m.index + m[0].length]);

/** Сколько строк показать: больше на экране не нужно. */
const MOST = 60;

function look(q: string, filter: Filter): Found {
  const { tags, words } = ask(q);
  if (!tags.length && !words.length && !isOn(filter)) return { ahead: [], past: [], loose: [], said: [], all: 0, other: null };
  const now = today();
  const found: Hit[] = [];
  // Повтор — один раз, ближайшим днём.
  const seen = new Set<string>();
  const near = (l: Line) => (l.day && l.day < now ? 1 : 0);
  for (const l of live().sort((a, b) => near(a) - near(b) || ((a.day ?? '') < (b.day ?? '') ? -1 : 1))) {
    const series = l.id.split('@')[0];
    if ((l.id.includes('@') && seen.has(series)) || !fits(l, filter)) continue;
    const where = [['note', l.note], ...l.subs.map((s) => ['sub', s.text]), ...l.tags.map((t) => ['tag', `#${t}`])] as [NonNullable<Hit['also']>['what'], string][];
    const has = (text: string, w: string) => spots(text, [w]).length > 0;
    if (!words.every((w) => has(l.text, w) || where.some(([, t]) => has(t, w))) || !tags.every((t) => l.tags.some((x) => plain(x).startsWith(t)))) continue;
    const missing = words.filter((w) => !has(l.text, w));
    const also = missing.length ? where.find(([, t]) => missing.some((w) => has(t, w))) : undefined;
    found.push({ ...l, spots: spots(l.text, words), also: also ? { what: also[0], text: also[1], spots: spots(also[1], words) } : null });
    seen.add(series);
  }
  // Итоги своими словами — пока фильтра нет: ни цвета, ни меток у них нет.
  const said: SaidHit[] = [];
  if (words.length && !tags.length && !isOn(filter))
    for (const w of [...state().words].sort((a, b) => (a.from < b.from ? 1 : -1))) {
      if (w.term === 'days' || !words.every((x) => spots(w.text, [x]).length)) continue;
      const text = w.text.split('\n').find((x) => spots(x, words).length)!.trim();
      said.push({ term: w.term, from: w.from, text, spots: spots(text, words) });
    }
  const by = (f: (l: Hit) => boolean) => found.filter(f);
  const first = (list: Hit[]) => list.slice(0, MOST);
  return { ahead: first(by((l) => !!l.day && (l.until ?? l.day) >= now)), past: first(by((l) => !!l.day && (l.until ?? l.day) < now).reverse()), loose: first(by((l) => !l.day)), said, all: found.length + said.length, other: null };
}

export const demoMore = {
  find: async (q: string, filter: Filter): Promise<Found> => {
    const f = look(q, filter);
    if (f.all) return f;
    const other = [...q].map((c) => (EN.includes(c) ? RU[EN.indexOf(c)] : c)).join('');
    const again = other === q ? f : look(other, filter);
    return again.all ? { ...again, other } : f;
  },
  sets: async (): Promise<Packs> => ({ list: state().sets, trip_off: state().tripOff }),
  setPlan: async (id: string, first: Day, last: Day) => plan(id, first, last),
  setPlace: async (id: string, first: Day, last: Day, name: string | null, skip: number[]): Promise<Done & { n: number }> => {
    const list = plan(id, first, last, name).filter((_, i) => !skip.includes(i));
    const session = `set-${id16()}`;
    let done: Done | null = null;
    for (const { late: _, on: __, ...p } of list) done = await demoBook.lineAdd({ ...p, id: id16() }, session);
    return { undo: null, line: null, went: null, full: false, ...done, n: list.length };
  },
  setSave: (id: string, set: NewSet) => {
    const lines = set.lines.filter((l) => l.text.trim());
    if (!set.name.trim()) return Promise.reject('Назовите набор');
    if (!lines.length && !set.event?.trim()) return Promise.reject('В наборе пока нет ни одного дела');
    const next: Pack = { ...set, id, lines, event: set.event?.trim() || null, long: !!set.event?.trim() || lines.some((l) => l.from === 'last') };
    return act(null, () => {
      const s = state();
      s.sets = s.sets.some((x) => x.id === id) ? s.sets.map((x) => (x.id === id ? next : x)) : [...s.sets, next];
    });
  },
  setRemove: (id: string) =>
    act(null, () => {
      const s = state();
      s.sets = s.sets.filter((x) => x.id !== id);
      if (id === TRIP.id) s.tripOff = true;
    }),
  setRestore: () =>
    act(null, () => {
      const s = state();
      s.sets = [TRIP, ...s.sets.filter((x) => x.id !== TRIP.id)];
      s.tripOff = false;
    }),
};
