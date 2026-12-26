// Итоги для демо в браузере — по тем же страницам, что на экране (в приложении их считает ядро).
import type { Both, Done, Ink, Line, Page, StatLine, Stats, Tally, Term, Words } from './api';
import { act, demoBook, live, state, today } from './demoBook';
import { add, diff, type Day } from './dates';
import { busy } from './hours';
import { stepTerm, termOf } from './stats';

const both = <T,>(f: (ink: Ink) => T): Both<T> => ({ own: f('own'), work: f('work') });
const daysOf = (from: Day, to: Day) => Array.from({ length: diff(from, to) + 1 }, (_, i) => add(from, i));
const linesIn = (p: Page): Line[] => [...p.spans, ...p.top, ...p.rest];
const isTask = (l: Line) => l.kind === 'task' && !l.moved;
const isDone = (l: Line) => l.state === 'done';

export const demoStats = {
  stats: async (term: Term, day: Day): Promise<Stats> => {
    const [from, to] = termOf(term, day);
    const now = today();
    const { start } = await demoBook.now();
    const pages = await demoBook.pages(daysOf(from, to));
    // Прошлый такой же период, а если этот ещё идёт — столько же его дней.
    const [a, b] = termOf(term, stepTerm(term, from, -1));
    const part = add(a, diff(from, now));
    const before = await demoBook.pages(daysOf(a, to >= now && part < b ? part : b));

    const all = pages.flatMap((p) => linesIn(p).filter((l) => !l.until && l.day === p.day));
    const tasks = all.filter(isTask);
    const moves = new Map<string, number>();
    for (const t of state().traces) moves.set(t.line, (moves.get(t.line) ?? 0) + 1);
    const brief = (l: Line): StatLine => ({ id: l.id, day: l.day!, ink: l.ink, text: l.text, main: l.top > 0, moves: moves.get(l.id) ?? 0, repeat: !!l.repeat });
    const count = (list: Line[], ink: Ink): [number, number] => {
      const mine = list.filter((l) => l.ink === ink);
      return [mine.filter(isDone).length, mine.length];
    };
    const tally = (p: Page, ink: Ink): Tally => {
      const mine = linesIn(p).filter((l) => isTask(l) && l.ink === ink);
      const open = mine.filter((l) => !l.state).length;
      return { done: mine.filter(isDone).length, left: p.day! < now ? open : 0, ahead: p.day! < now ? 0 : open, dropped: mine.filter((l) => l.state === 'dropped').length };
    };
    const gone = [...new Map(all.filter((l) => l.moved).map((l) => [l.id, l])).values()];
    const spans = [...new Map(pages.flatMap((p) => p.spans).map((l) => [l.id, l])).values()];
    const tags = new Map<string, Line[]>();
    for (const l of tasks) for (const t of l.tags) tags.set(t, [...(tags.get(t) ?? []), l]);
    const dated = live().flatMap((l) => l.day ?? []).sort();
    const hours = (list: Line[]) => pages.reduce((sum, p) => sum + busy(list.filter((l) => l.day === p.day), start), 0);
    return {
      from,
      to,
      first: dated[0] ?? null,
      days: pages.map((p) => ({ day: p.day!, off: p.off, ...both((ink) => tally(p, ink)) })),
      before: both((ink) => count(before.flatMap((p) => linesIn(p).filter((l) => isTask(l) && l.day === p.day)), ink)),
      main: both((ink) => count(tasks.filter((l) => l.top), ink)),
      busy: { all: hours(all), ...both((ink) => hours(all.filter((l) => l.ink === ink))) },
      moved: both((ink) => gone.filter((l) => l.ink === ink).length),
      tags: [...tags].map(([name, list]) => ({ name, ...both((ink) => count(list, ink)) })).sort((x, y) => y.own[1] + y.work[1] - x.own[1] - x.work[1] || (x.name < y.name ? -1 : 1)),
      events: spans.map((l) => ({ id: l.id, day: l.day!, until: l.until!, ink: l.ink, text: l.text })).sort((x, y) => (x.day < y.day ? -1 : 1)),
      done: tasks.filter((l) => isDone(l) && (term !== 'year' || l.top)).map(brief),
      left: term === 'year' ? [] : tasks.filter((l) => !l.state && l.day! < now).map(brief),
      later: term === 'year' ? [] : gone.flatMap((l) => {
        const it = live().find((x) => x.id === l.id)!;
        return !it.state && (!it.day || it.day > to) ? [{ ...brief(l), to: it.day }] : [];
      }),
      words: state().words.filter((w) => inside(w, term, from, to)).sort((x, y) => (x.from < y.from ? -1 : 1)),
    };
  },
  wordsSave: (w: Words, session: string | null): Promise<Done> =>
    act(session, () => {
      const s = state();
      const text = w.text.trim();
      s.words = [...s.words.filter((x) => x.term !== w.term || x.from !== w.from), ...(text ? [{ ...w, text }] : [])];
    }),
};

/** Своими словами: за сам период и за те, из которых он состоит. Неделя относится к месяцу, где её четверг. */
const inside = (w: Words, term: Term, from: Day, to: Day): boolean => {
  if (w.term === term) return w.from === from;
  const at = w.term === 'week' ? add(w.from, 3) : w.from;
  return ({ week: '', month: 'week', year: 'month' }[term] as string) === w.term && from <= at && at <= to;
};
