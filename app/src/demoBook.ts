// Страница дня для демо в браузере: то же, что делает ядро (`doska_core::book` и `edit`), но в памяти и проще — для
// разработки экранов без Tauri. Настоящие правила — в ядре; расхождение — ошибка здесь.
import type { DaySum, Deleted, Done, Line, Mark, NewLine, Now, Page, Patch, Spot } from './api';
import { add, diff, make, toMin, weekday, type Day } from './dates';

type Item = Line & { order: number; gone?: number };
type Trace = { line: string; day: Day; time: string | null; order: number };
type State = { items: Item[]; traces: Trace[]; settled: Day | null };

// `?now=2026-12-24T23:59:50` — открыть в другое время: посмотреть полночь или чужой день. Часы идут как обычно.
const asked = typeof location === 'undefined' ? null : new URLSearchParams(location.search).get('now');
const shift = asked ? new Date(asked).getTime() - Date.now() : 0;
const clock = () => new Date(Date.now() + shift);
let start = 0;
const today = (): Day => {
  const d = clock();
  const day = make(d.getFullYear(), d.getMonth() + 1, d.getDate());
  return d.getHours() < start ? add(day, -1) : day;
};

const T = today();
const day = (n: number) => add(T, n);

let n = 0;
const row = (d: number | null, text: string, more: Partial<Item> = {}): Item => ({
  id: (++n).toString(16).padStart(16, '0'),
  day: d === null ? null : day(d),
  until: null,
  kind: 'task',
  ink: 'own',
  text,
  time: null,
  dur: null,
  zoned: null,
  state: null,
  top: 0,
  moved: null,
  note: '',
  tags: [],
  order: n,
  ...more,
});
const work = { ink: 'work' as const };
const done = { state: 'done' as const };

/** Выдуманные записи: прошлые дни, сегодня и неделя вперёд. */
const sample = (): Item[] => [
  row(-3, 'План на неделю', { ...work, ...done }),
  row(-3, 'Записаться к стоматологу', done),
  row(-2, 'Планёрка', { ...work, ...done, time: '09:00', dur: 60 }),
  row(-2, 'Отправить чертежи монтажникам', { ...work, ...done }),
  row(-2, 'Забрать куртку из химчистки', { ...done, time: '19:00' }),
  row(-1, 'Созвон с подрядчиком', { ...work, ...done, time: '14:00', dur: 30 }),
  row(-1, 'Проверить смету', { ...work, ...done }),
  row(-1, 'Заказать пропуск на объект', work),
  row(-1, 'Оплатить интернет'),
  row(-1, 'Позвонить в автосервис'),
  row(0, 'Отправить акты заказчику', { ...work, top: 1 }),
  row(0, 'Выбрать подарки', { top: 2 }),
  row(0, 'Созвон с монтажниками', { ...work, ...done, time: '09:30', dur: 30 }),
  row(0, 'Согласовать спецификацию', { ...work, ...done }),
  row(0, 'Совещание по проекту', { ...work, kind: 'event', time: '11:00', dur: 90 }),
  row(0, 'Ответить проектировщикам про кабель и шкафы', work),
  row(0, 'Забрать посылку', { time: '16:00', dur: 30, note: 'Пункт выдачи на углу, работает до 20:00' }),
  row(0, 'Тренировка', { time: '18:30', dur: 90 }),
  row(0, 'Завтра склад до обеда', { ...work, kind: 'note' }),
  row(1, 'Дежурство по отделу', { ...work, kind: 'event', until: day(3) }),
  row(1, 'Сдать отчёт за месяц', { ...work, top: 1 }),
  row(1, 'Купить билеты', work),
  row(1, 'Созвон по срокам', { ...work, time: '15:00', dur: 30 }),
  row(1, 'Каток', { time: '19:00', dur: 120 }),
  row(2, 'Продукты на праздник', { time: '12:00' }),
  row(3, 'Собрать вещи в поездку', work),
  row(4, 'Командировка в Екатеринбург', { ...work, kind: 'event', until: day(6) }),
  row(4, 'Поезд', { ...work, kind: 'event', time: '07:10' }),
  row(5, 'Созвон с Москвой', { ...work, time: '12:00', dur: 60, zoned: { day: day(5), time: '10:00', zone: 'Europe/Moscow' } }),
  row(null, 'Разобрать фотографии за год'),
  row(null, 'Починить велосипед'),
  row(null, 'Навести порядок в шаблонах писем', work),
];

let S: State = { items: sample(), traces: [{ line: '', day: day(-3), time: null, order: 1.5 }], settled: null };
S.traces[0].line = S.items[7].id;

const history: { n: number; session: string | null; was: State }[] = [];
let count = 0;
/** Меняет записи и запоминает, как было: сохранения одной строки подряд — одно действие. */
function act(session: string | null, f: () => void): Promise<Done> {
  const was = S;
  S = { ...S, items: S.items.map((i) => ({ ...i })), traces: [...S.traces] };
  try {
    f();
  } catch (e) {
    S = was;
    return Promise.reject(e);
  }
  const last = history[history.length - 1];
  if (session && last?.session === session) return Promise.resolve({ undo: last.n });
  history.push({ n: ++count, session, was });
  return Promise.resolve({ undo: count });
}

const live = () => S.items.filter((i) => !i.gone);
const get = (id: string) => {
  const it = S.items.find((i) => i.id === id);
  if (!it) throw 'Этой строки уже нет';
  return it;
};
const covers = (i: Line, d: Day | null) => i.day === d || !!(i.until && d && i.day && i.day <= d && d <= i.until);
/** Выходные и новогодние праздники; переносы по годам знает ядро (`kit_core::calendar`). */
const isOff = (d: Day) => weekday(d) > 4 || (d.slice(5) >= '01-01' && d.slice(5) <= '01-08') || d === '2026-12-31';
const byOrder = (a: Item, b: Item) => a.order - b.order || (a.id < b.id ? -1 : 1);
const slots = (d: Day | null) => live().filter((i) => i.day === d && i.top > 0 && i.kind === 'task');
const free = (d: Day) => [1, 2, 3].find((k) => !slots(d).some((i) => i.top === k)) ?? 0;

function page(d: Day | null): Page {
  const traces = S.traces
    .filter((t) => t.day === d)
    .flatMap((t) => live().filter((i) => i.id === t.line && i.day !== d).map((i): Item => ({ ...i, day: d, until: null, time: t.time, dur: null, zoned: null, state: null, top: 0, moved: { to: i.day }, note: '', order: t.order })));
  const all = [...live().filter((i) => covers(i, d)), ...traces].sort(byOrder);
  const spans = all.filter((i) => i.until);
  const top = all.filter((i) => i.top && !i.until).sort((a, b) => a.top - b.top);
  const rest = all.filter((i) => !i.until && !i.top);
  const rank = (i: Item) => (toMin(i.time!) - start * 60 + 1440) % 1440;
  const timed = rest.filter((i) => i.time).sort((a, b) => rank(a) - rank(b));
  return { day: d, off: !!d && isOff(d), short: false, spans, top, rest: rest.map((i) => (i.time ? timed.shift()! : i)) };
}

const lastOrder = () => Math.max(0, ...S.items.map((i) => i.order)) + 1;
function orderAt(d: Day | null, before: string | null, id: string): number {
  const list = (page(d).rest as Item[]).filter((i) => i.id !== id);
  const keys = list.map((i) => i.order).sort((a, b) => a - b);
  const at = before === null ? keys.length : Math.max(0, list.findIndex((i) => i.id === before));
  if (at === keys.length) return lastOrder();
  return at === 0 ? keys[0] - 1 : (keys[at - 1] + keys[at]) / 2;
}

function change(id: string, p: Patch) {
  const it = get(id);
  const { zone, ...rest } = p;
  Object.assign(it, rest);
  if (p.text !== undefined) it.text = p.text.trim() || it.text;
  if (it.kind !== 'task') Object.assign(it, { top: 0, state: null });
  if (it.kind !== 'event' || !it.day || (it.until && it.until <= it.day)) it.until = null;
  if (!it.day) it.time = null;
  // Пояса в демо не пересчитываются: время показывается как записано.
  if (zone !== undefined || p.time !== undefined) it.zoned = it.time && (zone ?? null) ? { day: it.day, time: it.time, zone: zone! } : zone === undefined && it.zoned && it.time ? { ...it.zoned, time: it.time } : null;
}

function send(ids: string[], to: Day | null, spot: Spot) {
  for (const id of ids) {
    const it = get(id);
    const from = it.day;
    const away = from !== to;
    const order = typeof spot === 'object' ? orderAt(to, spot.before, id) : spot === 'keep' && !away ? it.order : lastOrder();
    if (away) {
      if (from && from <= today() && it.kind === 'task' && !it.state) S.traces.push({ line: id, day: from, time: it.time, order: it.order });
      const was = it.top;
      it.top = was && to ? free(to) : 0;
      if (it.until) it.until = to && from ? add(it.until, diff(from, to)) : null;
      if (!to) Object.assign(it, { time: null, zoned: null });
      it.day = to;
      S.traces = S.traces.filter((t) => t.line !== id || t.day !== to);
    }
    it.order = order;
  }
}

const now = (): Now => {
  const d = clock();
  const two = (x: number) => String(x).padStart(2, '0');
  const left = d.getTime();
  const next = new Date(d.getFullYear(), d.getMonth(), d.getDate() + (d.getHours() < start ? 0 : 1), start).getTime() - left;
  const old = leftovers();
  return { day: today(), time: `${two(d.getHours())}:${two(d.getMinutes())}`, zone: Intl.DateTimeFormat().resolvedOptions().timeZone, start, next: Math.max(1, Math.round(next / 1000)), left: old.length, yesterday: old.every((l) => l.day === add(today(), -1)) };
};

const leftovers = (): Line[] =>
  live()
    .filter((i) => i.kind === 'task' && i.day && i.day < today() && (!S.settled || i.day >= S.settled) && !i.state)
    .sort((a, b) => (a.day! < b.day! ? -1 : a.day! > b.day! ? 1 : byOrder(a, b)));

export const demoBook = {
  now: async () => now(),
  pages: async (days: (Day | null)[]) => days.map(page),
  days: async (from: Day, to: Day): Promise<DaySum[]> =>
    Array.from({ length: diff(from, to) + 1 }, (_, i) => add(from, i)).map((d) => ({
      day: d,
      off: isOff(d),
      short: false,
      dots: live().filter((i) => i.kind !== 'note' && covers(i, d)).sort(byOrder).map((i) => ({ ink: i.ink, done: !!i.state })),
    })),
  leftovers: async () => leftovers(),
  line: async (id: string) => live().find((i) => i.id === id) ?? null,
  lineAdd: (l: NewLine, session: string | null) =>
    act(session, () => {
      if (!l.text?.trim()) return;
      const list = page(l.day).rest;
      const at = l.after ? list.findIndex((i) => i.id === l.after) : -1;
      const order = at < 0 ? lastOrder() : orderAt(l.day, list[at + 1]?.id ?? null, l.id);
      S.items.push(row(null, l.text.trim(), { id: l.id, day: l.day, order }));
      const { id, day: d, after: _, top, ...rest } = l;
      change(id, rest);
      if (top && d) get(id).top = free(d);
    }),
  lineChange: (id: string, p: Patch, session: string | null) => act(session, () => change(id, p)),
  lineMark: (id: string, mark: Mark | null, session: string | null) => act(session, () => void (get(id).state = mark)),
  lineStar: (id: string, on: boolean, session: string | null) =>
    act(session, () => {
      const it = get(id);
      const k = on && it.day ? it.top || free(it.day) : 0;
      if (on && !k) throw 'Главных дел на день — не больше трёх';
      it.top = k;
    }),
  lineSend: (ids: string[], to: Day | null, spot: Spot, session: string | null) => act(session, () => send(ids, to, spot)),
  lineRemove: (id: string) => act(null, () => void (get(id).gone = Date.now())),
  lineRestore: (id: string) => act(null, () => void delete get(id).gone),
  lineUntrace: (id: string, d: Day) => act(null, () => void (S.traces = S.traces.filter((t) => t.line !== id || t.day !== d))),
  settle: () => act(null, () => void (S.settled = today())),
  undo: async (number: number | null) => {
    const at = number === null ? history.length - 1 : history.findIndex((h) => h.n === number);
    if (at < 0) return false;
    S = history[at].was;
    history.length = at;
    return true;
  },
  deleted: async (): Promise<Deleted[]> => S.items.filter((i) => i.gone).map((i) => ({ id: i.id, text: i.text, ink: i.ink, day: i.day, at: Math.floor(i.gone! / 1000) })),
  dayStart: (hour: number) => act(null, () => void (start = hour)),
};

/** Сколько строк в демо — для «О приложении». */
export const demoCount = () => live().length;
