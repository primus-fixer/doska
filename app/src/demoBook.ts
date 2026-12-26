// Страница дня для демо в браузере: то же, что делает ядро (`doska_core::book` и `edit`), но в памяти и проще — для
// разработки экранов без Tauri. Настоящие правила — в ядре; расхождение — ошибка здесь.
import type { DaySum, Deleted, Done, Line, Mark, NewLine, Now, Pack, Page, Patch, Reading, Spot, SubEdit, Tag, Words, Written } from './api';
import { add, clock as short, dayMonth, daysIn, diff, make, parts, toMin, weekday, whenText, type Day } from './dates';
import { samplePast } from './demoPast';
import { demoRead } from './demoRead';
import { sample as photos, sampleHabits, type HabitRow } from './demoSamples';
import { ruleText, type Rule } from './repeat';

type Item = Line & { order: number; gone?: number };
type Trace = { line: string; day: Day; time: string | null; order: number };
/** Серия повторов: правила по дням, с которых они действуют; `null` — дальше серии нет. */
type Series = { id: string; base: Item; rules: [Day, Rule | null][] };
export type State = { items: Item[]; series: Series[]; traces: Trace[]; settled: Day | null; sets: Pack[]; tripOff: boolean; habits: HabitRow[]; words: Words[] };

// `?now=2026-12-24T23:59:50` — открыть в другое время: посмотреть полночь или чужой день. Часы идут как обычно.
// `?past=0` — без прожитого года: только три прошлых дня.
const params = new URLSearchParams(typeof location === 'undefined' ? '' : location.search);
const asked = params.get('now');
// Время не разобрать — как будто его и не называли.
const shift = asked ? new Date(asked).getTime() - Date.now() || 0 : 0;
const clock = () => new Date(Date.now() + shift);
let start = 0;
/** За сколько минут напоминать о деле со временем; часы шкалы. */
export const common = { before: [0], hours: [8, 22] as [number, number] };
export const today = (): Day => {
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
  subs: [],
  repeat: null,
  remind: null,
  photos: [],
  order: n,
  ...more,
});
const work = { ink: 'work' as const };
const done = { state: 'done' as const };
/** Подпункты: «+» впереди — сделан. */
const subs = (...list: string[]) => ({ subs: list.map((t, i) => ({ id: (i + 1).toString(16), text: t.replace('+', ''), done: t.startsWith('+') })) });

export const TRIP: Pack = {
  id: 'trip',
  name: 'Командировка',
  ink: 'work',
  event: 'Командировка',
  lines: [
    { text: 'Купить билеты', from: 'first', shift: -3 },
    { text: 'Собрать вещи', from: 'first', shift: -1 },
    { text: 'Отчёт по командировке', from: 'last', shift: 1 },
  ],
  long: true,
};
const GUESTS: Pack = {
  id: '00000000000000f1',
  name: 'Гости',
  ink: 'own',
  event: null,
  lines: [
    { text: 'Купить продукты #дом', from: 'first', shift: -1 },
    { text: 'Убрать квартиру', from: 'first', shift: -1 },
    { text: 'в 17:00 поставить пирог', from: 'first', shift: 0 },
  ],
  long: false,
};

/** Выдуманные записи: прошлые дни, сегодня и неделя вперёд. */
const sample = (): Item[] => [
  row(-3, 'План на неделю', { ...work, ...done }),
  row(-3, 'Записаться к стоматологу', done),
  row(-2, 'Планёрка', { ...work, ...done, time: '09:00', dur: 60 }),
  row(-2, 'Отправить чертежи монтажникам', { ...work, ...done }),
  row(-2, 'Забрать куртку из химчистки', { ...done, time: '19:00' }),
  row(-1, 'Созвон с подрядчиком', { ...work, ...done, time: '14:00', dur: 30 }),
  row(-1, 'Проверить смету', { ...work, ...done, tags: ['объект', 'бухгалтерия'] }),
  row(-1, 'Заказать пропуск на объект', work),
  row(-1, 'Оплатить интернет'),
  row(-1, 'Позвонить в автосервис'),
  row(0, 'Отправить акты заказчику', { ...work, top: 1, tags: ['объект'], ...subs('+Подписать', 'Отсканировать', 'Отправить письмом') }),
  row(0, 'Выбрать подарки', { top: 2 }),
  row(0, 'Созвон с монтажниками', { ...work, ...done, time: '09:30', dur: 30 }),
  row(0, 'Согласовать спецификацию', { ...work, ...done }),
  row(0, 'Совещание по проекту', { ...work, kind: 'event', time: '11:00', dur: 90 }),
  row(0, 'Ответить проектировщикам про кабель и шкафы', { ...work, photos: photos('cabinet', 'strip') }),
  row(0, 'Забрать посылку', { time: '16:00', dur: 30, note: 'Пункт выдачи на углу, работает до 20:00', remind: [60, 0], photos: photos('parcel') }),
  row(0, 'Завтра склад до обеда', { ...work, kind: 'note' }),
  row(1, 'Дежурство по отделу', { ...work, kind: 'event', until: day(3) }),
  row(1, 'Сдать отчёт за месяц', { ...work, top: 1 }),
  row(1, 'Купить билеты', work),
  row(1, 'Созвон по срокам', { ...work, time: '15:00', dur: 30 }),
  row(1, 'Каток', { time: '19:00', dur: 120 }),
  row(2, 'Продукты на праздник', { time: '12:00', tags: ['дом'] }),
  row(3, 'Собрать вещи в поездку', work),
  row(4, 'Командировка в Екатеринбург', { ...work, kind: 'event', until: day(6) }),
  row(4, 'Поезд', { ...work, kind: 'event', time: '07:10' }),
  row(5, 'Созвон с Москвой', { ...work, time: '12:00', dur: 60, zoned: { day: day(5), time: '10:00', zone: 'Europe/Moscow' } }),
  row(null, 'Разобрать фотографии за год'),
  row(null, 'Починить велосипед', { tags: ['дом'] }),
  row(null, 'Навести порядок в шаблонах писем', work),
];

const weekly = (d: number, text: string, more: Partial<Item>): Series => {
  const base = row(d, text, more);
  return { id: base.id, base, rules: [[day(d), { every: 'week', days: [weekday(day(d)) + 1] }]] };
};

const recent = sample();
const past = params.get('past') === '0' ? null : samplePast(T, day(-4), day(-400), (d, text, more) => ({ ...row(null, text, more), day: d }));

let S: State = {
  items: [...recent, ...(past?.items ?? [])],
  series: [weekly(0, 'Тренировка', { time: '18:30', dur: 90 })],
  traces: [{ line: recent[7].id, day: day(-3), time: null, order: 1.5 }, ...(past?.traces ?? [])],
  settled: past && day(-1),
  sets: [TRIP, GUESTS],
  tripOff: false,
  habits: sampleHabits(T),
  words: past?.words ?? [],
};

/* ---------- Повторы: строки появляются, когда на их день посмотрели ---------- */

function hits(r: Rule, start: Day, d: Day, id: string): boolean {
  const { y, m, d: num } = parts(d);
  const end = daysIn(y, m);
  if (d < start) return false;
  switch (r.every) {
    case 'day':
      return true;
    case 'workday':
      return !isOff(d);
    case 'last':
      return num === end;
    case 'week':
      return r.days.includes(weekday(d) + 1);
    case 'month':
      return r.days.some((x) => Math.min(x, end) === num);
    case 'year':
      return m === r.month && num === Math.min(r.day, end);
    case 'days':
      return diff(start, d) % r.n === 0;
    case 'after': {
      const done = S.items.filter((i) => i.id.startsWith(`${id}@`) && i.state).map((i) => i.repeat!.day).sort();
      return d === (done.length ? add(done[done.length - 1], r.n) : start);
    }
  }
}
const ruleAt = (s: Series, d: Day) => [...s.rules].reverse().find(([from]) => from <= d) ?? s.rules[0];
const first = (r: Rule, from: Day, id: string) => Array.from({ length: 800 }, (_, i) => add(from, i)).find((d) => hits(r, from, d, id));
/** Ставит на день `d` строки серий, которых там ещё нет. */
function grow(d: Day | null) {
  if (!d) return;
  for (const s of S.series) {
    const [from, rule] = ruleAt(s, d);
    const id = `${s.id}@${d}`;
    if (!rule || !hits(rule, from, d, s.id) || S.items.some((i) => i.id === id)) continue;
    const until = s.base.until && s.base.day ? add(d, diff(s.base.day, s.base.until)) : null;
    S.items.push({ ...s.base, id, day: d, until, state: null, top: 0, subs: s.base.subs.map((x) => ({ ...x, done: false })), photos: [], repeat: { rule, label: ruleText(rule), day: d } });
  }
}
const seriesOf = (id: string) => (id.includes('@') ? S.series.find((s) => s.id === id.split('@')[0]) : undefined);
/** Строки серии с этого дня: их меняет «Это и следующие». */
const following = (s: Series, from: Day) => S.items.filter((i) => i.id.startsWith(`${s.id}@`) && i.repeat && i.repeat.day >= from);
/** Серия с этого дня идёт по другому правилу; отмеченное остаётся. */
function reRule(s: Series, from: Day, rule: Rule | null) {
  S.items = S.items.filter((i) => i.state || !following(s, from).includes(i));
  s.rules = [...s.rules.filter(([d]) => d < from), [from, rule]];
}
/** Задаёт повтор и возвращает новый номер строки. */
function repeat(id: string, rule: Rule | null): string {
  const it = get(id);
  const s = seriesOf(id);
  const from = it.repeat?.day ?? it.day!;
  if (!rule) {
    if (s) reRule(s, from, null);
    S.items = [...S.items.filter((i) => i.id !== id), { ...it, repeat: null }];
    return id;
  }
  const start = first(rule, from, s?.id ?? id) ?? from;
  if (s) reRule(s, from, rule);
  else S.series.push({ id, base: { ...it, state: null, top: 0 }, rules: [[start, rule]] });
  const next = `${s?.id ?? id}@${start}`;
  S.items = [...S.items.filter((i) => i.id !== id && i.id !== next), { ...it, id: next, day: start, repeat: { rule, label: ruleText(rule), day: start } }];
  return next;
}

const history: { n: number; session: string | null; was: State }[] = [];
let count = 0;
/** Меняет записи и запоминает, как было: сохранения одной строки подряд — одно действие. */
export function act(session: string | null, f: () => void | Partial<Done>): Promise<Done> {
  const was = S;
  S = { ...S, items: S.items.map((i) => ({ ...i })), series: S.series.map((s) => ({ ...s, base: { ...s.base } })), traces: [...S.traces] };
  let more: void | Partial<Done>;
  try {
    more = f();
  } catch (e) {
    S = was;
    return Promise.reject(e);
  }
  const last = history[history.length - 1];
  if (!session || last?.session !== session) history.push({ n: ++count, session, was });
  // Копия всех строк на каждое действие: сотни в памяти не нужны.
  if (history.length > 80) history.shift();
  return Promise.resolve({ undo: history[history.length - 1].n, line: null, went: null, full: false, ...more });
}

export const live = () => S.items.filter((i) => !i.gone);
export const state = () => S;
const get = (id: string) => {
  const it = S.items.find((i) => i.id === id);
  if (!it) throw 'Этой строки уже нет';
  return it;
};
const covers = (i: Line, d: Day | null) => i.day === d || !!(i.until && d && i.day && i.day <= d && d <= i.until);
/** Нерабочие будни — те же, что в календаре ядра (`kit_core::calendar`); суббота 20 февраля 2027 года — рабочая. */
const HOLIDAYS: Record<string, string> = {
  2026: '01-01 01-02 01-05 01-06 01-07 01-08 01-09 02-23 03-09 05-01 05-11 06-12 11-04 12-31',
  2027: '01-01 01-04 01-05 01-06 01-07 01-08 02-22 02-23 03-08 05-03 05-10 06-14 11-04 11-05 12-31',
};
const isOff = (d: Day) => (weekday(d) > 4 && d !== '2027-02-20') || !!HOLIDAYS[d.slice(0, 4)]?.includes(d.slice(5));
const byOrder = (a: Item, b: Item) => a.order - b.order || (a.id < b.id ? -1 : 1);
const slots = (d: Day | null) => live().filter((i) => i.day === d && i.top > 0 && i.kind === 'task');
const free = (d: Day) => [1, 2, 3].find((k) => !slots(d).some((i) => i.top === k)) ?? 0;

/** Строки по дням: чтобы собрать год, не перебирают все строки на каждый день. */
function byDay(): (d: Day | null) => Item[] {
  const days = new Map<Day | null, Item[]>();
  const long: Item[] = [];
  for (const i of live()) {
    const list = i.until ? long : (days.get(i.day) ?? []);
    list.push(i);
    if (!i.until) days.set(i.day, list);
  }
  return (d) => [...long.filter((i) => covers(i, d)), ...(days.get(d) ?? [])];
}

function page(d: Day | null, on = (grow(d), byDay())): Page {
  const traces = S.traces
    .filter((t) => t.day === d)
    .flatMap((t) => S.items.filter((i) => i.id === t.line && !i.gone && i.day !== d).map((i): Item => ({ ...i, day: d, until: null, time: t.time, dur: null, zoned: null, state: null, top: 0, moved: { to: i.day }, note: '', subs: [], photos: [], order: t.order })));
  const all = [...on(d), ...traces].sort(byOrder);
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

/** Меняет поля строки; `next` — у этого дня повтора и у всех следующих. */
function change(id: string, p: Patch, next = false) {
  if (p.tags) p = { ...p, tags: cleanTags(p.tags) };
  const s = next ? seriesOf(id) : undefined;
  if (s) {
    const from = get(id).repeat!.day;
    following(s, from).forEach((i) => change(i.id, p));
    const { zone: _, ...rest } = p;
    Object.assign(s.base, rest);
    return;
  }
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

/** Метка в том написании, в каком она уже есть. */
const key = (t: string) => t.toLowerCase().replace(/ё/g, 'е');
const known = (): Tag[] => {
  const n = new Map<string, Tag>();
  for (const t of live().flatMap((i) => i.tags)) n.set(key(t), { name: n.get(key(t))?.name ?? t, n: (n.get(key(t))?.n ?? 0) + 1 });
  return [...n.values()].sort((a, b) => b.n - a.n || (a.name < b.name ? -1 : 1));
};
const cleanTags = (list: string[]) => {
  const all = known();
  const names = list.map((t) => t.replace(/^[#\s]+/, '').trim().replace(/\s+/g, '_').replace(/[^\p{L}\p{N}_-]/gu, '')).filter(Boolean);
  return [...new Map(names.map((t) => [key(t), all.find((k) => key(k.name) === key(t))?.name ?? t])).values()];
};

const nextAfter = (d: Day | null, id: string) => {
  const list = page(d).rest;
  return list[list.findIndex((i) => i.id === id) + 1]?.id ?? null;
};

function send(ids: string[], to: Day | null, spot: Spot, trace = true) {
  for (const id of ids) {
    const it = get(id);
    const from = it.day;
    const away = from !== to;
    const order = typeof spot === 'object' ? orderAt(to, spot.before, id) : spot === 'keep' && !away ? it.order : lastOrder();
    if (away) {
      if (trace && from && from <= today() && it.kind === 'task' && !it.state) S.traces.push({ line: id, day: from, time: it.time, order: it.order });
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
  return { day: today(), time: `${two(d.getHours())}:${two(d.getMinutes())}`, zone: Intl.DateTimeFormat().resolvedOptions().timeZone, start, next: Math.max(1, Math.round(next / 1000)), left: old.length, yesterday: old.every((l) => l.day === add(today(), -1)), before: common.before, hours: common.hours };
};

const leftovers = (): Line[] =>
  live()
    .filter((i) => i.kind === 'task' && !i.repeat && i.day && i.day < today() && (!S.settled || i.day >= S.settled) && !i.state)
    .sort((a, b) => (a.day! < b.day! ? -1 : a.day! > b.day! ? 1 : byOrder(a, b)));

export const demoBook = {
  now: async () => now(),
  pages: async (days: (Day | null)[]) => {
    days.forEach(grow);
    const on = byDay();
    return days.map((d) => page(d, on));
  },
  days: async (from: Day, to: Day): Promise<DaySum[]> =>
    Array.from({ length: diff(from, to) + 1 }, (_, i) => add(from, i)).map((d) => (grow(d), {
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
      const { id, day: d, after: _, top, repeat: rule, ...rest } = l;
      change(id, rest);
      if (top && d) get(id).top = free(d);
      return rule ? { line: repeat(id, rule) } : undefined;
    }),
  lineChange: (id: string, p: Patch, next: boolean, session: string | null) => act(session, () => change(id, p, next)),
  lineRead: async (_: string, text: string, __: Day | null, how: Reading) => demoRead(text, today(), how),
  lineWrite: (w: Written, session: string | null) =>
    act(session, () => {
      const page = w.new ? w.new.day : get(w.id).day;
      const r = demoRead(w.text, today(), w.how);
      if (!r.text) Object.assign(r, { ...demoRead('', today(), w.how), text: w.text });
      const ink = r.ink ?? w.how.pen;
      if (w.new) S.items.push(row(null, r.text, { id: w.id, day: page, ink: w.new.ink, kind: w.new.kind, time: w.new.time ?? null, dur: w.new.dur ?? null, tags: w.new.tags ?? [], top: w.new.top && page ? free(page) : 0, order: w.new.after ? orderAt(page, nextAfter(page, w.new.after), w.id) : lastOrder() }));
      if (r.day && r.day !== page && !r.repeat) send([w.id], r.day, 'end', w.how.was !== null);
      const tags = r.tags.length ? { tags: [...get(w.id).tags, ...r.tags] } : {};
      change(w.id, { text: r.text, ink, ...(r.kind && { kind: r.kind }), ...(r.time && { time: r.time, zone: null }), ...(r.dur && { dur: r.dur }), ...tags }, w.next);
      const line = r.repeat ? repeat(w.id, r.repeat) : null;
      const it = get(line ?? w.id);
      if (r.top && it.day) it.top = free(it.day);
      const day = it.day;
      const full = r.top && !!day && !it.top;
      if (!r.repeat && day === page) return { full };
      const since = r.repeat && day !== page && `с ${dayMonth(day!, today())}`;
      const said = [r.repeat ? ruleText(r.repeat) : whenText(day, today()), it.time && short(it.time), since, ink !== w.how.pen && (ink === 'work' ? 'рабочее' : 'личное')].filter(Boolean).join(', ');
      return { line, full, went: { day, said } };
    }),
  lineRepeat: (id: string, rule: Rule | null, session: string | null) => act(session, () => ({ line: repeat(id, rule) })),
  lineMark: (id: string, mark: Mark | null, session: string | null) => act(session, () => void (get(id).state = mark)),
  lineSub: (id: string, n: string, edit: SubEdit, next: boolean, session: string | null) =>
    act(session, () => {
      const s = next && !(typeof edit === 'object' && 'done' in edit) ? seriesOf(id) : undefined;
      for (const it of s ? [...following(s, get(id).repeat!.day), s.base] : [get(id)]) {
        const has = it.subs.some((x) => x.id === n);
        if (edit === 'gone' || ('text' in edit && !edit.text.trim())) it.subs = it.subs.filter((x) => x.id !== n);
        else if (!has && 'text' in edit) it.subs = [...it.subs, { id: n, text: edit.text.trim(), done: false }];
        else it.subs = it.subs.map((x) => (x.id === n ? { ...x, ...edit } : x));
      }
    }),
  lineStar: (id: string, on: boolean, session: string | null) =>
    act(session, () => {
      const it = get(id);
      const k = on && it.day ? it.top || free(it.day) : 0;
      if (on && !k) throw 'Главных дел на день — не больше трёх';
      it.top = k;
    }),
  lineSend: (ids: string[], to: Day | null, spot: Spot, session: string | null) => act(session, () => send(ids, to, spot)),
  // Серия сдвигается только в «по дням недели»; остальные виды — в ядре.
  lineSendNext: (id: string, to: Day, session: string | null) =>
    act(session, () => {
      const it = get(id);
      const rule = it.repeat?.rule;
      if (!rule || rule.every !== 'week') return send([id], to, 'keep');
      const [was, now] = [weekday(it.day!) + 1, weekday(to) + 1];
      it.repeat!.day = to < it.repeat!.day ? to : it.repeat!.day;
      it.day = to;
      return { line: repeat(id, { every: 'week', days: rule.days.map((d) => (d === was ? now : d)).sort() }) };
    }),
  lineRemove: (id: string, next: boolean) =>
    act(null, () => {
      const it = get(id);
      const s = next ? seriesOf(id) : undefined;
      if (s) reRule(s, it.repeat!.day, null);
      else it.gone = Date.now();
    }),
  lineRestore: (id: string) => act(null, () => void delete (S.habits.find((h) => h.id === id) ?? get(id)).gone),
  lineUntrace: (id: string, d: Day) => act(null, () => void (S.traces = S.traces.filter((t) => t.line !== id || t.day !== d))),
  settle: () => act(null, () => void (S.settled = today())),
  undo: async (number: number | null) => {
    const at = number === null ? history.length - 1 : history.findIndex((h) => h.n === number);
    if (at < 0) return false;
    S = history[at].was;
    history.length = at;
    return true;
  },
  deleted: async (): Promise<Deleted[]> =>
    [...S.items.map((i) => ({ ...i, habit: false })), ...S.habits.map((h) => ({ ...h, day: null, habit: true }))]
      .filter((i) => i.gone)
      .map(({ id, text, ink, day, habit, gone }) => ({ id, text, ink, day, repeat: null, habit, at: Math.floor(gone! / 1000) })),
  dayStart: (hour: number) => act(null, () => void (start = hour)),
  dayHours: (from: number, to: number) => act(null, () => void (common.hours = [from, to])),
  tags: async () => known(),
};

/** Сколько строк в демо — для «О приложении». */
export const demoCount = () => live().length;
