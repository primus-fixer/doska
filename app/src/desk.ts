// Что происходит на экране: какой раздел и день открыт, что пишут, что тащат, какое окно открыто. Записи — в book.ts.
import { createContext, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { store, stored } from '@primus-fixer/kit/ui';
import { api, isMobileApp, message, type Amount, type Done, type Filter, type Habit, type Ink, type Kind, type Line, type Mark, type NewLine, type Pack, type Page, type Part, type Patch, type Read, type Reading, type Spot, type Term } from './api';
import * as book from './book';
import { add, diff, monday, parts, stepMonth, toTime, whenText, type Day } from './dates';
import { NO_FILTER, bornAs, isOn, sift } from './filter';
import { amountOf, amountText, isDone } from './habits';
import type { StrikeApi } from './page/Strike';
import type { Shots } from './photos';
import { stepRange, stepTerm, termOf, type Range } from './stats';

export type Tab = 'day' | 'week' | 'month' | 'someday' | 'stats' | 'search' | 'settings';
/** `left` — недоделанное: с прошлых страниц или только за период, итоги которого открыты; `span` — выбрать свои дни для
 * итогов; `filter` — фильтр на телефоне; `set` — поставить набор на дни, `pack` — новый набор или правка прежнего, `habit` — привычка (`null` — новая), `count` —
 * сколько сделано за день,
 * `photos` — снимки строки на весь экран (`back` — открыли из карточки, туда и вернуться). */
export type Sheet =
  | { type: 'card'; id: string; fresh?: Line }
  | { type: 'pick'; id: string }
  | { type: 'jump' }
  | { type: 'left'; term?: Term }
  | { type: 'span' }
  | { type: 'filter' }
  | { type: 'keys' }
  | { type: 'set'; pack: Pack }
  | { type: 'pack'; pack: Pack | null }
  | { type: 'habit'; id: string | null; text?: string }
  | { type: 'count'; id: string; day: Day }
  | { type: 'photos'; line: Line; at: number; back?: boolean }
  | { type: 'print'; what: Printed };
/** Что печатают. */
export type Printed = 'day' | 'week';
/** Сообщение внизу: `undo` — номер действия для «Вернуть», `open` — открыть страницу, куда всё ушло, `next` — у повтора
 * поменяли один день: то же самое и у следующих, `more` — ещё одна кнопка. */
export type Toast = { text: string; undo?: number | null; open?: () => void; next?: () => void; more?: [string, () => void] };
/** Куда попадёт дело, которое тащат: час на шкале, место в списке или просто день; `part` — раздел страницы. */
export type Over = { day: Day | null; min?: number; index?: number; before?: string | null; end?: boolean; part?: Kind };
export type Drag = { line: Line; w: number; over: Over | null };
/** Строка, которую пишут. `draft` — она новая и ещё не записана; `hold` — строки над ней: пока пишут, она не прыгает;
 * `got` — что из неё понятно, `bare` — остановились, а кроме даты и времени ничего нет; `part` — в каком разделе её начали. */
export type Edit = { id: string; day: Day | null; draft: Line | null; empty: boolean; hold: string[]; got: Read | null; bare: boolean; part: Kind };
export type Turn = -1 | 0 | 1;

type Session = {
  key: string;
  id: string;
  /** Строка, какой её открыли или начали. */
  draft: Line;
  /** Под какой строкой начали новую. */
  after: string | null;
  text: string;
  /** Есть ли в базе; написано ли что-то с последнего сохранения; писали ли вообще. */
  saved: boolean;
  dirty: boolean;
  touched: boolean;
  /** Как читать эту строку. */
  how: Reading;
  /** Последнее понятое и текст, к которому оно относится. */
  got: { text: string; read: Read } | null;
  turn: number;
  /** Что меняли на полочке: у повтора это можно распространить на следующие. */
  patch: Patch | null;
  undo: number | null;
  timers: number[];
};

/** Сколько ждать после последней буквы: слово уже не допишут; пора сохранить. */
const WORD = 600;
const PAUSE = 1500;

export const blank = (more: Partial<Line>): Line => ({
  id: book.newId(),
  day: null,
  until: null,
  kind: 'task',
  ink: 'own',
  text: '',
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
  ...more,
});

/** Поля новой строки — как их ждёт ядро. */
export const asNew = (l: Line, text: string, after: string | null): NewLine => ({
  id: l.id,
  day: l.day,
  after,
  text,
  kind: l.kind,
  ink: l.ink,
  time: l.zoned?.time ?? l.time,
  zone: l.zoned?.zone ?? null,
  dur: l.dur,
  until: l.until,
  top: l.top > 0,
  repeat: l.repeat?.rule ?? null,
  remind: l.remind,
  tags: l.tags,
});

/** Какой станет строка, когда понятое превратится в её поля; `null` — уйдёт с этой страницы. */
function applied(l: Line, text: string, r: Read | null): Line | null {
  if (!r?.text) return { ...l, text };
  if (r.day && r.day !== l.day) return null;
  const time = r.time && !r.zone ? { time: r.time, zoned: null } : {};
  return { ...l, ...time, text: r.text, ink: r.ink ?? l.ink, kind: r.kind ?? l.kind, dur: r.dur ?? l.dur, tags: [...l.tags, ...r.tags] };
}

const NOTHING: ReadonlySet<string> = new Set();

export type Desk = ReturnType<typeof useDesk>;

/** `guess` — подсказывать ли цвет по словам. */
export function useDesk(wide: boolean, guess: boolean, fail: (e: unknown) => void) {
  const now = book.useNow();
  const today = now?.day ?? '';
  const [tab, setTab] = useState<Tab>('day');
  const [day, setDay] = useState<Day>(today);
  const [turn, setTurn] = useState<Turn>(0);
  // День, который был сегодняшним, когда страницу открыли: наступил новый — скажем, но сами не перелистнём.
  const [seen, setSeen] = useState<Day>(today);
  const [view, setViewState] = useState<'list' | 'hours'>(() => (stored('doska.view', 'list') === 'hours' ? 'hours' : 'list'));
  /** Страница дня: одним списком или по разделам — дела, события, заметки. */
  const [layout, setLayoutState] = useState<'list' | 'parts'>(() => (stored('doska.page', 'list') === 'parts' ? 'parts' : 'list'));
  const [week, setWeek] = useState<Day>(() => (today ? monday(today) : ''));
  const [month, setMonth] = useState(() => ({ y: 0, m: 1 }));
  const [picked, setPicked] = useState<Day>(today);
  /** «Месяц»: дела или сетка привычек. */
  const [grid, setGridState] = useState<'lines' | 'habits'>(() => (stored('doska.month', 'lines') === 'habits' ? 'habits' : 'lines'));
  /** «Итоги»: за неделю, месяц или год, в которых стоит этот день; `came` — откуда их открыли. */
  const [term, setTermState] = useState<Term>(() => (['month', 'year'] as Term[]).find((t) => t === stored('doska.term', 'week')) ?? 'week');
  const [statDay, setStatDay] = useState<Day>(today);
  const [came, setCame] = useState<Tab>('week');
  /** Свои дни: с какого по какой. */
  const [span, setSpan] = useState<Range | null>(null);
  /** Фильтр — один на все экраны; `kept` — строки, которых при нём коснулись: они не пропадают под рукой. */
  const [filter, setFilterState] = useState<Filter>(NO_FILTER);
  const [kept, setKept] = useState<ReadonlySet<string>>(NOTHING);
  const [pen, setPenState] = useState<Ink>(() => (stored('doska.pen', 'own') === 'work' ? 'work' : 'own'));
  const [edit, setEdit] = useState<Edit | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [sheet, setSheetState] = useState<Sheet | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  /** «Когда-нибудь»: дела без даты или наборы. */
  const [shelf, setShelf] = useState<'list' | 'sets'>('list');
  /** Что ищут: вернулись к поиску — запрос на месте. */
  const [query, setQuery] = useState('');
  /** Строка, которую открыли из поиска: её видно сразу. */
  const [flash, setFlash] = useState<string | null>(null);
  // Пока ни одной даты словами не написали, пустая строка подсказывает, что так можно.
  const [fresh, setFresh] = useState(() => stored('doska.dated', '0') === '0');
  const strikes = useMemo(() => new Map<string, StrikeApi>(), []);
  /** День, который сейчас сверху списка недели: туда пишет «+». */
  const here = useRef<Day | null>(null);
  const session = useRef<Session | null>(null);

  // Первое «сегодня» пришло от ядра.
  useEffect(() => {
    if (!today || day) return;
    setDay(today);
    setSeen(today);
    setPicked(today);
    setStatDay(today);
    setWeek(monday(today));
    setMonth({ y: parts(today).y, m: parts(today).m });
  }, [today, day]);

  // Новый день начинается без фильтра: утром видно всё.
  const lived = useRef(today);
  useEffect(() => {
    if (lived.current && today !== lived.current) setFilterState(NO_FILTER);
    lived.current = today;
  }, [today]);
  const keep = (id: string) => isOn(filter) && setKept((k) => (k.has(id) ? k : new Set(k).add(id)));

  // Соседние страницы — заранее, чтобы перелистывалось сразу.
  useEffect(() => {
    if (tab === 'day' && day) book.prefetch([add(day, -1), add(day, 1)]);
  }, [tab, day, now]);

  useEffect(() => {
    if (!toast) return;
    const t = window.setTimeout(() => setToast(null), 5000);
    return () => window.clearTimeout(t);
  }, [toast]);

  useEffect(() => {
    if (!flash) return;
    const t = window.setTimeout(() => setFlash(null), 2400);
    return () => window.clearTimeout(t);
  }, [flash]);

  const say = (t: string | Toast) => setToast(typeof t === 'string' ? { text: t } : t);

  /** Сохраняет то, что уже написано, — как есть: понятое станет полями дела, когда строку допишут. */
  const save = async (s: Session) => {
    const text = s.text.trim();
    if (!s.dirty || !text) return;
    s.dirty = false;
    try {
      if (s.saved) s.undo = (await book.act(() => api.lineChange(s.id, { text }, false, s.key))).undo;
      else {
        s.saved = true;
        await book.act(() => api.lineAdd(asNew(s.draft, text, s.after), s.key));
      }
    } catch (e) {
      s.dirty = true;
      if (!book.find(s.id)) s.saved = false;
      fail(e);
    }
  };

  /** Понимает строку, пока её пишут. */
  const read = async (s: Session, typing: boolean) => {
    const { text } = s;
    const turn = ++s.turn;
    try {
      const got = await api.lineRead(s.id, text, s.draft.day, { ...s.how, typing });
      if (session.current !== s || turn !== s.turn) return;
      s.got = { text, read: got };
      const bare = !typing && !got.text && got.parts.length > 0;
      const same = (e: Edit) => e.bare === bare && JSON.stringify(e.got?.parts ?? []) === JSON.stringify(got.parts);
      setEdit((e) => (e?.id === s.id && !same(e) ? { ...e, got, bare } : e));
    } catch {
      /* «Доска» заблокирована — об этом скажет сохранение */
    }
  };

  /** Сообщение о правке повтора: поменяли один день, а кнопка делает то же самое у всех следующих. */
  const sayOne = (text: string, undo: number, next: (key: string) => Promise<Done>) => {
    const spread = async () => {
      setToast(null);
      try {
        const done = await book.act(async () => {
          await api.undo(undo);
          return next(`next-${Date.now()}`);
        });
        say({ text: 'Изменено это и следующие', undo: done.undo });
      } catch (e) {
        fail(e);
      }
    };
    say({ text, undo, next: () => void spread() });
  };

  /** Строка стала повтором, и номер у неё другой: следующая, которую уже пишут, остаётся под ней, а карточка — с ней. */
  const follow = (was: string, id: string) => {
    keep(id);
    if (session.current?.after === was) session.current.after = id;
    setEdit((e) => e && { ...e, hold: e.hold.map((x) => (x === was ? id : x)) });
    setSheetState((x) => (x && 'id' in x && x.id === was ? { ...x, id } : x));
  };

  /** Записывает дописанную строку: дата, время, повтор и цвет становятся её полями. */
  const finish = async (s: Session) => {
    const text = s.text.trim();
    const got = s.got?.text === s.text ? s.got.read : null;
    const line = applied((s.saved && book.find(s.id)) || s.draft, text, got);
    const write = (next: boolean, key: string) => api.lineWrite({ id: s.id, text, new: s.saved ? null : asNew(s.draft, text, s.after), next, how: { ...s.how, typing: false } }, key);
    try {
      const done = await book.act(
        async () => {
          const done = await write(false, s.key);
          if (done.line) follow(s.id, done.line);
          return done;
        },
        () => (s.saved ? book.patch(s.id, line) : line && book.insert(line, s.after)),
      );
      if (done.undo === null) return;
      timed(line?.time ?? (got?.text ? got.time : null));
      if (fresh && got?.text && (got.day || got.time || got.repeat)) {
        store('doska.dated', '1');
        setFresh(false);
      }
      const full = done.full ? 'Главных дел на день — не больше трёх' : '';
      const { went } = done;
      if (s.draft.repeat && !done.line)
        sayOne(went ? `Перенесено: ${went.said}` : 'Изменено только это', done.undo, async (key) => {
          if (s.patch) await api.lineChange(s.id, s.patch, true, key);
          return write(true, key);
        });
      else if (went) say({ text: [`Записано: ${went.said}`, full].filter(Boolean).join('. '), undo: done.undo, open: went.day !== s.draft.day ? () => (went.day ? desk.openDay(went.day) : desk.go('someday')) : undefined });
      else if (full) say(full);
    } catch (e) {
      fail(e);
    }
  };

  /** Появилось дело со временем: телефон один раз спрашивает, показывать ли уведомления, — раньше незачем. */
  const timed = (time: string | null | undefined) => {
    if (!time || !isMobileApp || stored('doska.asked', '0') === '1') return;
    store('doska.asked', '1');
    void api.phone('ask').catch(() => undefined);
  };

  /** Что над строкой: пока её пишут, она остаётся под ними, даже если время или звёздочка поставили бы её иначе. */
  const above = (to: Day | null, id: string | null): string[] => {
    const p = book.pageOf(to);
    const ids = p ? [...p.top, ...p.rest].map((l) => l.id) : [];
    const at = id ? ids.indexOf(id) : -1;
    return at < 0 ? ids : ids.slice(0, at);
  };

  const begin = (line: Line, after: string | null, saved: boolean, on: Day | null = line.day) => {
    session.current = {
      key: `${line.id}-${Date.now()}`,
      id: line.id,
      draft: line,
      after,
      text: line.text,
      saved,
      dirty: false,
      touched: false,
      // Цвет подсказывают только новой строке; в готовой понимаются только новые слова.
      // Смотрят только личное или только рабочее — таким и пишут.
      how: { was: saved ? line.text : null, skip: [], pen: line.ink, guess: guess && !saved && !filter.ink, typing: false },
      got: null,
      turn: 0,
      patch: null,
      undo: null,
      timers: [],
    };
    keep(line.id);
    const hold = saved ? above(on, line.id) : after ? [...above(on, after), after] : above(on, null);
    setEdit({ id: line.id, day: on, draft: saved ? null : line, empty: !line.text, hold, got: null, bare: false, part: line.kind });
  };

  /** Правка готовой строки одним движением. У повтора — только у этого дня, а сообщение предлагает то же у следующих. */
  const alter = async (l: Line, run: (next: boolean, key: string) => Promise<Done>, words: { text?: string; open?: () => void; once?: boolean } = {}, local?: () => void) => {
    keep(l.id);
    try {
      const { undo } = await book.act(() => run(false, `one-${l.id}-${Date.now()}`), local);
      if (undo === null) return;
      if (l.repeat && !words.once) sayOne(words.text ?? 'Изменено только это', undo, (key) => run(true, key));
      else if (words.text) say({ text: words.text, undo, open: words.open });
    } catch (e) {
      fail(e);
    }
  };
  /** Перенос на другой день: у повтора со всеми следующими сдвигается и сама серия. */
  const send = (l: Line, to: Day | null, spot: Spot) => (next: boolean, key: string) => (next && to ? api.lineSendNext(l.id, to, key) : api.lineSend([l.id], to, spot, key));

  const desk = {
    wide,
    today,
    now,
    tab,
    day: day || today,
    turn,
    view,
    layout,
    week,
    month,
    picked,
    grid,
    term,
    came,
    /** За какие дни итоги. */
    range: (term === 'days' ? (span ?? [today, today]) : termOf(term, statDay || today)) as Range,
    span,
    filter,
    pen,
    edit,
    drag,
    sheet,
    toast,
    strikes,
    here,
    fresh,
    shelf,
    query,
    flash,
    setShelf,
    setQuery,
    setWeek,
    setMonth,
    setPicked,
    setDrag,
    timed,
    say,
    hush: () => setToast(null),
    /** Наступил новый день, а открыта страница прошедшего. */
    turned: tab === 'day' && !!seen && day === seen && today !== seen,
    setView(v: 'list' | 'hours') {
      store('doska.view', v);
      setViewState(v);
    },
    setLayout(v: 'list' | 'parts') {
      desk.commit();
      store('doska.page', v);
      setLayoutState(v);
    },
    setGrid(v: 'lines' | 'habits') {
      store('doska.month', v);
      setGridState(v);
    },
    /** Сетка привычек за месяц, в котором стоит этот день. */
    openHabits(d: Day) {
      desk.go('month');
      setMonth({ y: parts(d).y, m: parts(d).m });
      desk.setGrid('habits');
    },
    setTerm(t: Exclude<Term, 'days'>) {
      store('doska.term', t);
      setTermState(t);
    },
    setStatDay,
    /** Итоги недели, месяца или года, в которых стоит этот день. */
    openStats(t: Exclude<Term, 'days'>, d: Day) {
      desk.go('stats');
      desk.setTerm(t);
      setStatDay(d);
    },
    /** Итоги за свои дни. */
    openSpan(r: Range) {
      desk.go('stats');
      setSpan(r);
      setTermState('days');
    },
    /** Меняет фильтр: выбрали личное или рабочее — в руке та же ручка. */
    setFilter(p: Partial<Filter>) {
      desk.commit();
      setFilterState((f) => ({ ...f, ...p }));
      setKept(NOTHING);
      if (p.ink) setPenState(p.ink);
    },
    /** Эту строку правят: под фильтром она остаётся на месте. */
    keep,
    /** Страница под фильтром. */
    show: (p: Page | undefined) => p && sift(p, filter, kept),
    /** Сколько строк на этих страницах скрыто. */
    hidden(pages: (Page | undefined)[]): number {
      const ids = (list: (Page | undefined)[]) => new Set(list.flatMap((p) => book.linesOf(p).map((l) => `${l.id} ${l.moved ? p!.day : ''}`))).size;
      return isOn(filter) ? ids(pages) - ids(pages.map(desk.show)) : 0;
    },
    markHabit(h: Habit, d: Day, amount: Amount, key: string | null = null) {
      return desk.run(
        () => api.habitMark(h.id, d, amount, key),
        () => book.patchHabit(h.id, d, amount),
      );
    },
    /** Нажали на клетку: обычная привычка отмечена или нет, а где считают — стало больше на одно нажатие. */
    async tapHabit(h: Habit, d: Day) {
      const [n, of] = amountOf(h, d);
      if (!h.goal) return void desk.markHabit(h, d, { n: isDone(h, d) ? 0 : of });
      const { step, unit } = h.goal;
      const done = await desk.markHabit(h, d, { by: step });
      if (done) say({ text: `${h.text}: ${amountText(n + step, of, unit)}`, undo: done.undo, more: ['Другое число', () => desk.openSheet({ type: 'count', id: h.id, day: d })] });
    },
    go(next: Tab) {
      desk.commit();
      setTab(next);
      setSheetState(null);
      if (next === 'someday') setShelf('list');
      if (next === 'stats') {
        setStatDay(today);
        if (tab !== next) setCame(tab);
        else if (term === 'days') setTermState('week');
      }
      setKept(NOTHING);
      // Нажали на раздел, который и так открыт, — вернулись к текущей неделе или месяцу.
      if (next === tab && next === 'week') setWeek(monday(today));
      if (next === tab && next === 'month') setMonth({ y: parts(today).y, m: parts(today).m });
      if (next === 'day') {
        setTurn(0);
        setDay(today);
        setSeen(today);
      }
    },
    openDay(d: Day) {
      desk.commit();
      setTurn(diff(day, d) < 0 ? -1 : diff(day, d) > 0 ? 1 : 0);
      setDay(d);
      setKept(NOTHING);
      if (d === today) setSeen(today);
      setTab('day');
    },
    openSets() {
      desk.go('someday');
      setShelf('sets');
    },
    /** Открывает страницу, на которой стоит найденная строка, и показывает её. */
    reveal(l: Pick<Line, 'id' | 'day'>) {
      if (l.day) desk.openDay(l.day);
      else desk.go('someday');
      setViewState('list');
      setFlash(l.id);
    },
    flip(n: 1 | -1) {
      desk.commit();
      setTurn(n);
      setDay(add(day, n));
      setKept(NOTHING);
    },
    /** Соседняя неделя, месяц или — в «Итогах» — ещё и год. Итогов будущего нет. */
    page(n: 1 | -1) {
      setKept(NOTHING);
      if (tab === 'stats' && (n < 0 || desk.range[1] < today)) {
        if (term === 'days') setSpan(stepRange(desk.range, n));
        else setStatDay([stepTerm(term, statDay, n), today].sort()[0]);
      }
      if (tab === 'week') setWeek(add(week, 7 * n));
      else if (tab === 'month') setMonth((x) => stepMonth(x, n));
    },
    /** Вернулись в приложение: если за это время наступил новый день — открыть его. */
    wake() {
      if (!session.current && !sheet && tab === 'day' && day === seen && today && today !== seen) desk.go('day');
    },

    /** Окно открывается — недописанная строка сначала записывается. */
    openSheet(next: Sheet) {
      desk.commit();
      setSheetState(next);
    },
    closeSheet: () => setSheetState(null),
    /** «Назад»: снимки, открытые из карточки, возвращают в неё. */
    back: () => setSheetState((x) => (x?.type === 'photos' && x.back ? { type: 'card', id: x.line.id } : null)),
    pickDay: (id: string) => desk.openSheet({ type: 'pick', id }),

    /** Действие без сообщения: вернуть его можно клавишами Ctrl+Z. */
    async run(f: () => Promise<Done>, local?: () => void): Promise<Done | null> {
      try {
        return await book.act(f, local);
      } catch (e) {
        fail(e);
        return null;
      }
    },
    /** То же с сообщением и «Вернуть». */
    async act<T extends Done>(text: string | ((done: T) => string), f: () => Promise<T>, open?: () => void): Promise<T | null> {
      try {
        const done = await book.act(f);
        if (done.undo !== null) say({ text: typeof text === 'string' ? text : text(done), undo: done.undo, open });
        return done;
      } catch (e) {
        fail(e);
        return null;
      }
    },
    async undo(number: number | null) {
      setToast(null);
      try {
        if (await book.undo(number)) {
          if (number === null) say('Отменено');
        } else if (number === null) say('Отменять больше нечего');
      } catch (e) {
        fail(e);
      }
    },

    toggle(id: string) {
      const l = book.find(id);
      if (!l || l.kind !== 'task') return;
      keep(id);
      const mark: Mark | null = l.state ? null : 'done';
      void desk.run(
        () => api.lineMark(id, mark, null),
        () => book.patch(id, { state: mark }),
      );
    },
    /** Снимки к строке: «Вернуть» убирает сразу все. */
    async addPhotos(id: string, got: Promise<Shots>) {
      const key = `photos-${id}-${Date.now()}`;
      let undo: number | null = null;
      let n = 0;
      let why = '';
      try {
        const shots = await got;
        why = shots.why;
        for (const p of shots.photos) {
          undo = (await book.act(() => api.photoAdd(id, p, key))).undo;
          n++;
        }
      } catch (e) {
        why = message(e);
      }
      // Прикреплённое возвращается и тогда, когда со следующим не вышло.
      const text = [n > 1 ? `Добавлено фото: ${n}` : n ? 'Фото добавлено' : '', why].filter(Boolean).join('. ');
      if (text) say({ text, undo });
    },
    /** Снимок сам по себе — новая заметка на этой странице: подпись пишут сразу. */
    async photoLine(to: Day | null, got: Promise<Shots>) {
      const shots = await got;
      if (!shots.photos.length) return void (shots.why && say(shots.why));
      desk.commit();
      const line = blank({ day: to, ink: pen, ...bornAs(filter), kind: 'note' });
      keep(line.id);
      if (!(await desk.run(() => api.lineAdd(asNew(line, 'Фото', null), `photos-${line.id}`)))) return;
      await desk.addPhotos(line.id, got);
      const made = book.find(line.id);
      if (made) desk.open(made, to);
    },
    mark(id: string, mark: Mark | null, text: string) {
      keep(id);
      void desk.act(text, () => api.lineMark(id, mark, null));
    },
    star(id: string, on: boolean) {
      const s = session.current;
      if (s?.id === id && !s.saved) {
        const taken = book.pageOf(s.draft.day)?.top.length ?? 0;
        if (on && taken >= 3) return say('Главных дел на день — не больше трёх');
        return desk.change({ top: on ? 1 : 0 });
      }
      keep(id);
      void desk.run(() => api.lineStar(id, on, s?.id === id ? s.key : null));
    },
    /** Меняет поля готовой строки; `local` — что видно сразу. */
    alter(l: Line, patch: Patch, local?: Partial<Line>) {
      return alter(l, (next, key) => api.lineChange(l.id, patch, next, key), {}, local && (() => book.patch(l.id, local)));
    },
    /** На другой день (`null` — «Когда-нибудь»). */
    put(l: Line, to: Day | null) {
      const open = to === (tab === 'day' ? day : null) ? undefined : () => (to ? desk.openDay(to) : desk.go('someday'));
      return alter(l, send(l, to, 'keep'), { text: `Перенесено: ${whenText(to, today)}`, open, once: !to });
    },
    async drop(line: Line, over: Over) {
      try {
        if (over.min !== undefined && over.day) {
          const to = over.day;
          const patch = { time: toTime(over.min), zone: null, dur: line.dur ?? 60 };
          await alter(line, async (next, key) => {
            const moved = line.day !== to ? await send(line, to, 'keep')(next, key) : null;
            return api.lineChange(moved?.line ?? line.id, patch, next, key);
          });
        } else if (over.end) {
          if (line.day !== over.day) await desk.put(line, over.day);
        } else if (over.part && over.part !== line.kind) {
          // Перетащили в другой раздел — это уже дело, событие или заметка.
          if (line.until) return;
          const { part } = over;
          await alter(
            line,
            async (next, key) => {
              const done = await api.lineChange(line.id, { kind: part }, next, key);
              if (!next && !line.time) await api.lineSend([line.id], over.day, over.before ? { before: over.before } : 'end', key);
              return done;
            },
            { text: { task: 'Теперь это дело', event: 'Теперь это событие', note: 'Теперь это заметка' }[part] },
          );
        } else if (line.day !== over.day) {
          await alter(line, send(line, over.day, over.before ? { before: over.before } : 'end'), { text: `Перенесено: ${whenText(over.day, today)}`, once: !over.day });
        } else if (line.time) say('Дела со временем стоят по часам: время меняется на шкале или в карточке');
        else if (!line.until) await book.act(() => api.lineSend([line.id], over.day, over.before ? { before: over.before } : 'end', null));
      } catch (e) {
        fail(e);
      }
    },
    /** `next` — этот день повтора и все следующие. */
    remove(id: string, next = false) {
      session.current = null;
      setEdit(null);
      void desk.act(next ? 'Удалено это и следующие' : 'Удалено', () => api.lineRemove(id, next));
    },
    untrace(id: string, from: Day) {
      void desk.act('След убран', () => api.lineUntrace(id, from));
    },

    /** Пишем в готовой строке. `on` — на какой странице: событие на несколько дней стоит на каждой. */
    open(line: Line, on: Day | null = line.day) {
      desk.commit();
      begin(line, null, true, on);
    },
    /** Новая строка: в конце страницы или сразу после `after`. */
    add(to: Day | null, after: string | null = null, more: Partial<Line> = {}) {
      desk.commit();
      begin(blank({ day: to, ink: pen, ...bornAs(filter), ...more }), after, false);
    },
    /** «+» на полочке: чистая строка на том дне, что на экране, даже если пустого места не видно. */
    addHere() {
      desk.add({ day, week: here.current ?? today, month: picked, someday: null, stats: today, search: today, settings: today }[tab]);
    },
    /** Нажали на пустой час: на компьютере строка появляется в списке, на телефоне открывается карточка. */
    addAt(to: Day, min: number) {
      const more = { time: toTime(min) };
      if (wide) return desk.add(to, null, more);
      const line = blank({ day: to, ink: pen, ...bornAs(filter), ...more });
      keep(line.id);
      desk.openSheet({ type: 'card', id: line.id, fresh: line });
    },
    write(id: string, text: string) {
      const s = session.current;
      if (!s || s.id !== id) return;
      s.text = text;
      s.dirty = true;
      s.touched = true;
      s.timers.forEach((t) => window.clearTimeout(t));
      const later = (f: () => void, ms: number) => window.setTimeout(() => session.current === s && f(), ms);
      s.timers = [later(() => void read(s, false), WORD), later(() => void save(s), PAUSE)];
      const empty = !text.trim();
      setEdit((e) => (e && e.id === id && e.empty !== empty ? { ...e, empty } : e));
      void read(s, true);
    },
    /** Понято не так: слова остаются текстом, цвет — как у ручки. */
    refuse(p: Part) {
      const s = session.current;
      if (!s) return;
      s.how.skip.push(...p.words);
      s.touched = true;
      void read(s, false);
    },
    /** Меняет вид, время, ручку у строки, которую пишут. */
    change(p: Partial<Line>) {
      const s = session.current;
      if (!s) return;
      if (p.kind && p.kind !== 'task') p = { ...p, top: 0, state: null };
      if (!s.saved) {
        Object.assign(s.draft, p);
        setEdit((e) => e && { ...e, draft: { ...s.draft } });
        return;
      }
      const { top: _, state: __, zoned: ___, repeat: ____, ...rest } = p;
      const patch: Patch = p.time !== undefined ? { ...rest, zone: null } : rest;
      s.patch = { ...s.patch, ...patch };
      void desk
        .run(
          () => api.lineChange(s.id, patch, false, s.key),
          () => book.patch(s.id, p),
        )
        .then((done) => (s.undo = done?.undo ?? s.undo));
    },
    setInk(ink: Ink) {
      store('doska.pen', ink);
      setPenState(ink);
      const s = session.current;
      if (!s) return;
      // Ручку взяли сами — слова её больше не меняют.
      const said = s.got?.read.parts.find((p) => p.what === 'ink');
      if (said && s.got?.read.ink !== ink) s.how.skip.push(...said.words);
      Object.assign(s.how, { pen: ink, guess: false });
      desk.change({ ink });
      if (s.touched) void read(s, false);
    },
    /** Ушли со строки: пустая исчезает, написанное записывается. */
    commit(id?: string) {
      const s = session.current;
      if (!s || (id !== undefined && s.id !== id)) return;
      session.current = null;
      s.timers.forEach((t) => window.clearTimeout(t));
      setEdit(null);
      if (!s.text.trim()) {
        if (s.saved) void desk.act('Удалено', () => api.lineRemove(s.id, false));
      } else if (s.touched) void finish(s);
      else if (s.patch && s.draft.repeat && s.undo !== null) {
        const { id, patch } = s;
        sayOne('Изменено только это', s.undo, (key) => api.lineChange(id, patch, true, key));
      }
    },
    /** Enter: следующая строка. Под делом без времени — сразу за ним, иначе в конце страницы. */
    enter(id: string) {
      const s = session.current;
      if (!s || s.id !== id) return;
      if (!s.text.trim()) return void (document.activeElement as HTMLElement | null)?.blur();
      const line = book.find(id) ?? s.draft;
      const got = s.got?.text === s.text && s.got.read.text ? s.got.read : null;
      // Строка ушла на другой день — следующая встаёт на её место.
      const gone = !!got?.day && got.day !== line.day;
      const after = gone ? s.after : line.time || line.top || line.until || got?.time || got?.top || got?.until ? null : id;
      const part = tab === 'day' && layout === 'parts' ? edit?.part : undefined;
      desk.commit(id);
      desk.add(line.day, after, part && { kind: part });
    },
  };
  return desk;
}

export const DeskContext = createContext<Desk | null>(null);
export function useDeskContext(): Desk {
  const d = useContext(DeskContext);
  if (!d) throw new Error('нет DeskContext');
  return d;
}
