// Команды приложения: вход, связь по Wi-Fi, облако, резервные копии и обновления — общие, из kit; страница дня — ниже
// (`src-tauri/src/day.rs`). В браузере (`npm run dev`) вместо них — демо в памяти (demo.ts).
import { backupCommands, cloudCommands, lockCommands, printPage, updateCommands, wifiCommands, type Paper } from '@primus-fixer/kit/ui';
import type { Day } from './dates';
import { demo } from './demo';
import type { Rule } from './repeat';

export { LOCKED, type LockStatus, type Paper } from '@primus-fixer/kit/ui';

/** Запущено внутри приложения (Tauri), а не в браузере. */
export const inApp = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** О приложении — для экрана настроек; `photos` — сколько фото и сколько байт они занимают. */
export type About = { version: string; key_method: string; device: string; records: number; photos: [number, number] };

export type Kind = 'task' | 'event' | 'note';
export type Ink = 'own' | 'work';
export type Mark = 'done' | 'dropped';

/** Строка страницы. */
export type Line = {
  id: string;
  /** Страница, на которой строка стоит здесь; null — «Когда-нибудь». */
  day: Day | null;
  /** Последний день события на несколько дней. */
  until: Day | null;
  kind: Kind;
  ink: Ink;
  text: string;
  /** Местное время «15:00». */
  time: string | null;
  /** Длительность, минут. */
  dur: number | null;
  /** Закреплено за поясом: как записано. */
  zoned: { day: Day | null; time: string; zone: string } | null;
  state: Mark | null;
  /** Место среди главных: 1–3, 0 — не главное. */
  top: number;
  /** Это след: само дело ушло; to — где оно теперь (null — «Когда-нибудь»). */
  moved: { to: Day | null } | null;
  note: string;
  tags: string[];
  /** Подпункты дела. */
  subs: Point[];
  repeat: Every | null;
  /** За сколько минут напомнить; null — как в настройках, пустой список — не напоминать. */
  remind: number[] | null;
  /** Фото — только у этого дня повтора. */
  photos: Photo[];
};

/** Фото к строке: `photo` и `small` — номера вложений, снимок целиком и уменьшенный для страницы; `size` — байт. */
export type Photo = { id: string; photo: string; small: string; w: number; h: number; size: number };
/** Новое фото: оба снимка — JPEG в base64. */
export type NewPhoto = { id: string; data: string; small: string; w: number; h: number };

/** Подпункт: номер у каждого свой. */
export type Point = { id: string; text: string; done: boolean };
/** Правка подпункта: текст (нового ещё нет — появится), отметка, удаление. */
export type SubEdit = { text: string } | { done: boolean } | 'gone';
/** Метка и сколько строк с ней. */
export type Tag = { name: string; n: number };

/** К какому повтору относится строка: правило, оно же словами, и день, за который она, — её могли перенести. */
export type Every = { rule: Rule; label: string; day: Day };

export type Page = { day: Day | null; off: boolean; short: boolean; spans: Line[]; top: Line[]; rest: Line[] };
/** День в календаре: выходной ли и что на нём стоит. */
export type DaySum = { day: Day; off: boolean; short: boolean; dots: { ink: Ink; done: boolean }[] };
/** repeat — удалили повтор с этого дня: его правило словами; habit — это привычка. */
export type Deleted = { id: string; text: string; ink: Ink; day: Day | null; repeat: string | null; habit: boolean; at: number };
export type Now = {
  day: Day;
  time: string;
  zone: string | null;
  /** С какого часа начинается новый день: 0–5. */
  start: number;
  /** Через сколько секунд он наступит. */
  next: number;
  /** Сколько недоделанного на прошлых страницах… */
  left: number;
  /** …и всё ли оно вчерашнее. */
  yesterday: boolean;
  /** За сколько минут напоминать о деле со временем, если у него нет своего. */
  before: number[];
  /** С какого часа и по какой идёт шкала «По часам». */
  hours: [number, number];
};
/** Действие сделано. */
export type Done = {
  /** Номер для «Вернуть»; null — ничего не поменялось. */
  undo: number | null;
  /** Новый номер строки: у повтора он свой на каждый день. */
  line: string | null;
  /** Дописанная строка ушла на другую страницу или стала повтором. */
  went: { day: Day | null; said: string } | null;
  /** Просили сделать главным, а главных уже три. */
  full: boolean;
};

export type NewLine = Partial<Pick<Line, 'text' | 'kind' | 'ink' | 'time' | 'dur' | 'until' | 'note' | 'remind' | 'tags'>> & { id: string; day: Day | null; after?: string | null; zone?: string | null; top?: boolean; repeat?: Rule | null };
/** Что поменять: поля, которых нет, остаются как есть; null — убрать. */
export type Patch = Partial<Pick<Line, 'text' | 'kind' | 'ink' | 'time' | 'dur' | 'until' | 'note' | 'remind' | 'tags'>> & { zone?: string | null };
/** Куда поставить: на то же место (на новой странице — в конец), в конец, перед строкой. */
export type Spot = 'keep' | 'end' | { before: string };

/** Понятое из строки: как показать, из каких слов и — у цвета — какое слово его подсказало. */
export type Part = { what: 'day' | 'repeat' | 'time' | 'dur' | 'zone' | 'kind' | 'ink' | 'top' | 'tag'; label: string; words: string[]; why?: string };
/** Что понятно из строки: текст без этих слов и поля дела. */
export type Read = { text: string; day: Day | null; until: Day | null; time: string | null; zone: string | null; dur: number | null; repeat: Rule | null; kind: Kind | null; ink: Ink | null; top: boolean; tags: string[]; parts: Part[] };
/** Как читать: `was` — текст готовой строки, когда её открыли (понимаются только новые слова), `skip` — слова, которые
 * велено оставить текстом, `pen` — ручка в руке, `guess` — подсказывать ли цвет, `typing` — слово может быть недописано. */
export type Reading = { was: string | null; skip: string[]; pen: Ink; guess: boolean; typing: boolean };
/** Строку дописали. `next` — и у всех следующих повторов. */
export type Written = { id: string; text: string; new: NewLine | null; next: boolean; how: Reading };

/** Дело набора: на сколько дней позже первого или последнего дня (раньше — меньше нуля). Время и метки — в тексте. */
export type SetLine = { text: string; from: 'first' | 'last'; shift: number };
/** Из чего состоит набор: `event` — событие на все дни. */
export type NewSet = { name: string; ink: Ink; event: string | null; lines: SetLine[] };
/** `long` — нужен и последний день. */
export type Pack = NewSet & { id: string; long: boolean };
/** `trip_off` — готовую «Командировку» убрали: её можно вернуть. */
export type Packs = { list: Pack[]; trip_off: boolean };
/** Куда встанет строка набора: `late` — её день прошёл, встанет на сегодня; `on` — ставить ли, пока не сказали иначе. */
export type Planned = { day: Day; until: Day | null; time: string | null; kind: Kind; ink: Ink; text: string; late: boolean; on: boolean };

/** Когда привычка нужна: в какие дни недели (1 — понедельник; все семь — каждый день) или сколько раз в неделю. */
export type Often = { days: number[] } | { times: number };
/** Сколько нужно за день: «8 стаканов». Одно нажатие прибавляет `step`. */
export type Goal = { n: number; unit: string; step: number };
/** Сколько сделано за день и сколько было нужно тогда: цель могли поменять. */
export type Count = { day: Day; n: number; of: number };
/** Отметка: прибавить столько-то или поставить ровно столько; 0 — не сделано. */
export type Amount = { by: number } | { n: number };
/** Привычка за дни, о которых спросили. */
export type Habit = {
  id: string;
  text: string;
  ink: Ink;
  often: Often;
  /** Во сколько напомнить, если к этому часу не отмечена; null — не напоминать. */
  remind: string | null;
  /** Сколько за день; null — просто сделана или нет. */
  goal: Goal | null;
  /** С какого дня она идёт и по какой; null — идёт и сейчас. */
  from: Day;
  until: Day | null;
  /** Дни, которые засчитаны. */
  done: Day[];
  /** Сколько сделано по дням — у привычки с количеством. */
  counts: Count[];
  /** Сколько раз она была нужна за эти дни по сегодняшний. */
  plan: number;
  /** Серия: сколько раз подряд — дней, а у «4 раз в неделю» недель, — сейчас и в лучший раз. */
  run: { now: number; best: number };
};
export type NewHabit = Pick<Habit, 'text' | 'ink' | 'often' | 'remind' | 'goal'>;

/** Виды строк для фильтра; `main` — главное. */
export type What = Kind | 'main';
/** Фильтр: личное или рабочее, любой из видов, любая из меток; `hide` — что убрать: сделанное, повторы. */
export type Filter = { ink: Ink | null; what: What[]; tags: string[]; hide: ('done' | 'repeat')[] };

/** За сколько подводят итоги; `days` — за свои дни. */
export type Term = 'week' | 'month' | 'year' | 'days';
/** Что посчитать: дни, такие же дни раньше и какие дела. */
export type StatAsk = { term: Term; from: Day; to: Day; before: [Day, Day]; filter: Filter };
/** Личное и рабочее порознь. */
export type Both<T> = Record<Ink, T>;
/** Дела за день: сделано, не сделано, ещё впереди, вычеркнуто. */
export type Tally = { done: number; left: number; ahead: number; dropped: number };
/** Дело в итогах: `main` — было главным, `moves` — сколько раз его переносили, `repeat` — это повтор. */
export type StatLine = { id: string; day: Day; ink: Ink; text: string; main: boolean; moves: number; repeat: boolean };
/** Написанное своими словами; `from` — первый день недели, месяца или года. */
export type Words = { term: Term; from: Day; text: string };
export type Stats = {
  term: Term;
  from: Day;
  to: Day;
  /** Самая ранняя страница, на которой что-то есть: дальше назад смотреть нечего. */
  first: Day | null;
  days: ({ day: Day; off: boolean } & Both<Tally>)[];
  /** Те же дни раньше: сколько сделано и сколько было всего. */
  before: Both<[number, number]>;
  /** Главные дела: сделано и всего. */
  main: Both<[number, number]>;
  /** Занято по часам, минут; `all` — пересечения личного и рабочего считаются один раз. */
  busy: Both<number> & { all: number };
  /** Сколько дел ушло на другой день хотя бы раз. */
  moved: Both<number>;
  /** Метки: сделано и всего. */
  tags: ({ name: string } & Both<[number, number]>)[];
  /** События на несколько дней. */
  events: { id: string; day: Day; until: Day; ink: Ink; text: string }[];
  /** Сделанное, по дням; за много дней — только главное. */
  done: StatLine[];
  /** Не сделанное на прошлых страницах; за много дней не перечисляется. */
  left: StatLine[];
  /** Ушедшее дальше этого периода и ещё не сделанное; `to` — где оно теперь (null — «Когда-нибудь»). */
  later: (StatLine & { to: Day | null })[];
  /** Своими словами: за этот период и за недели или месяцы внутри него. */
  words: Words[];
};

/** Подошедшие слова: с какого знака и по какой, без него. */
export type Spots = [number, number][];
/** Найденная строка; `also` — слово нашлось не в тексте. */
export type Hit = Line & { spots: Spots; also: { what: 'note' | 'sub' | 'tag'; text: string; spots: Spots } | null };
/** Слово нашлось в итогах своими словами: за какой срок и строчка с ним. */
export type SaidHit = Words & { term: Exclude<Term, 'days'>; spots: Spots };
/** Что нашлось: впереди, на прошлых страницах, без даты, в итогах; `all` — сколько всего, `other` — искали в другой
 * раскладке. */
export type Found = { ahead: Hit[]; past: Hit[]; loose: Hit[]; said: SaidHit[]; all: number; other: string | null };

/** Что показывать на этом устройстве: `morning` и `evening` — во сколько, null — не нужно; `open` — текст дел и при
 * PIN-коде. */
export type RemindPrefs = { on: boolean; morning: string | null; evening: string | null; open: boolean };
/** Что разрешает телефон; `free` — не ограничивает «Доску» ради батареи, `pins` — умеет ставить виджеты сам. */
export type Phone = { allowed: boolean; exact: boolean; free: boolean; maker: string; pins: boolean; widgets: string[] };
/** Работа в фоне на компьютере; `keys` — сочетание быстрого ввода, `taken` — его держит другая программа. */
export type Computer = { tray: boolean; autostart: boolean; keys: string | null; taken: boolean };
/** `before` — за сколько минут напоминать о деле со временем: у всех устройств одинаково. */
export type Reminders = RemindPrefs & { before: number[]; pin: boolean; phone: Phone | null; computer: Computer | null };
export type RemindChange = { prefs?: RemindPrefs; before?: number[]; tray?: boolean; autostart?: boolean; keys?: string };

/** Обращение Claude: `wrote` — что-то записал, это можно вернуть. */
export type ClaudeEntry = { id: number; at: number; text: string; wrote: boolean; undone: boolean };
export type ClaudeStatus = { desktop: boolean; on: boolean; write: boolean; log: ClaudeEntry[] };

/** Строка из окошка быстрого ввода. */
export type Quick = { text: string; pen: Ink; skip: string[]; guess: boolean; typing: boolean };

const call = async <T,>(cmd: string, args?: Record<string, unknown>) => (await import('@tauri-apps/api/core')).invoke<T>(cmd, args);

const on = async <T = void,>(event: string, f: (payload: T) => void) => (await import('@tauri-apps/api/event')).listen<T>(event, (e) => f(e.payload));

const real = {
  // Вход по PIN-коду, отпечатку и Windows Hello — команды kit-tauri.
  ...lockCommands(),
  // Связь по Wi-Fi, облако и резервные копии — команды kit-tauri.
  ...wifiCommands(),
  ...cloudCommands(),
  ...backupCommands(),
  // Обновления из выпусков на GitHub — плагин kit-update.
  ...updateCommands(),
  about: () => call<About>('about'),
  /** Открывает ссылку, телефон или почту тем, чем их открывает система. */
  openLink: (url: string) => call<void>('open_link', { url }),
  /** Который сейчас день; zone — пояс, который видит экран. */
  now: (zone: string | null) => call<Now>('now', { zone }),
  pages: (days: (Day | null)[]) => call<Page[]>('pages', { days }),
  days: (from: Day, to: Day) => call<DaySum[]>('days', { from, to }),
  leftovers: () => call<Line[]>('leftovers'),
  line: (id: string) => call<Line | null>('line', { id }),
  /** session — строка, которую сейчас пишут: все её сохранения возвращаются одним «Вернуть». */
  lineAdd: (line: NewLine, session: string | null) => call<Done>('line_add', { line, session }),
  /** next — у этого дня повтора и у всех следующих. */
  lineChange: (id: string, patch: Patch, next: boolean, session: string | null) => call<Done>('line_change', { id, patch, next, session }),
  /** Что понятно из строки, которую пишут на странице day. */
  lineRead: (id: string, text: string, day: Day | null, how: Reading) => call<Read>('line_read', { id, text, day, how }),
  lineWrite: (line: Written, session: string | null) => call<Done>('line_write', { line, session }),
  /** Повтор: появился, поменялся с этого дня или (null) больше не нужен. */
  lineRepeat: (id: string, rule: Rule | null, session: string | null) => call<Done>('line_repeat', { id, rule, session }),
  lineMark: (id: string, mark: Mark | null, session: string | null) => call<Done>('line_mark', { id, mark, session }),
  lineStar: (id: string, on: boolean, session: string | null) => call<Done>('line_star', { id, on, session }),
  /** Подпункт `n`; отметка — всегда только у этого дня повтора. */
  lineSub: (id: string, n: string, edit: SubEdit, next: boolean, session: string | null) => call<Done>('line_sub', { id, n, edit, next, session }),
  lineSend: (ids: string[], day: Day | null, spot: Spot, session: string | null) => call<Done>('line_send', { ids, day, spot, session }),
  lineSendNext: (id: string, day: Day, session: string | null) => call<Done>('line_send_next', { id, day, session }),
  lineRemove: (id: string, next: boolean) => call<Done>('line_remove', { id, next }),
  lineRestore: (id: string) => call<Done>('line_restore', { id }),
  lineUntrace: (id: string, day: Day) => call<Done>('line_untrace', { id, day }),
  settle: () => call<Done>('settle'),
  /** «Вернуть»: действие по номеру или последнее. false — возвращать нечего. */
  undo: (number: number | null) => call<boolean>('undo', { number }),
  deleted: () => call<Deleted[]>('deleted'),
  dayStart: (hour: number) => call<Done>('day_start', { hour }),
  dayHours: (from: number, to: number) => call<Done>('day_hours', { from, to }),

  // Метки, поиск и наборы (`src-tauri/src/find.rs` и `sets.rs`).
  tags: () => call<Tag[]>('tags'),
  /** Пустой запрос без фильтра готовит слова заранее: первый поиск самый долгий. С фильтром — все подходящие строки. */
  find: (q: string, filter: Filter) => call<Found>('find', { q, filter }),
  sets: () => call<Packs>('sets'),
  setPlan: (id: string, first: Day, last: Day) => call<Planned[]>('set_plan', { id, first, last }),
  /** Ставит набор: `name` — как назвать событие, `skip` — какие строки плана не ставить; `n` — сколько встало. */
  setPlace: (id: string, first: Day, last: Day, name: string | null, skip: number[]) => call<Done & { n: number }>('set_place', { id, first, last, name, skip }),
  setSave: (id: string, set: NewSet) => call<Done>('set_save', { id, set }),
  setRemove: (id: string) => call<Done>('set_remove', { id }),
  setRestore: () => call<Done>('set_restore'),

  // Привычки (`src-tauri/src/habits.rs`): что было с `from` по `to`.
  habits: (from: Day, to: Day) => call<Habit[]>('habits', { from, to }),
  /** Новая или поправленная: сохранения одного окна возвращаются одним «Вернуть». */
  habitSave: (id: string, habit: NewHabit, session: string | null) => call<Done>('habit_save', { id, habit, session }),
  /** `session` — нажатия «+» подряд возвращаются одним «Вернуть». */
  habitMark: (id: string, day: Day, amount: Amount, session: string | null = null) => call<Done>('habit_mark', { id, day, amount, session }),
  /** На место выше (-1) или ниже (1). */
  habitMove: (id: string, by: -1 | 1) => call<Done>('habit_move', { id, by }),
  /** Последний день; null — идёт дальше. */
  habitEnd: (id: string, until: Day | null) => call<Done>('habit_end', { id, until }),
  habitRemove: (id: string) => call<Done>('habit_remove', { id }),

  // Итоги (`src-tauri/src/stats.rs`).
  stats: (ask: StatAsk) => call<Stats>('stats', { ask }),
  /** Своими словами; пусто — убрать. `session` — всё написанное подряд возвращается одним «Вернуть». */
  wordsSave: (words: Words, session: string | null) => call<Done>('words_save', { words, session }),

  // Фото (`src-tauri/src/photos.rs`).
  photoAdd: (line: string, photo: NewPhoto, session: string | null) => call<Done>('photo_add', { line, photo, session }),
  photoRemove: (line: string, id: string) => call<Done>('photo_remove', { line, id }),
  /** Снимок по номеру вложения — адресом `data:`; null — ещё не пришёл с другого устройства. */
  blobUrl: (id: string) => call<string | null>('blob_url', { id }),
  /** На компьютере сохраняет снимок в «Загрузки» и говорит куда, на телефоне — «Поделиться». */
  photoShare: (id: string, name: string) => call<string>('photo_share', { id, name }),

  /** Печатает то, что лежит в `.paper-root`: на компьютере — окно печати WebView, на телефоне — печать Android. */
  print: (name: string, paper: Paper) => printPage(name, paper),

  // Коннектор Claude (`src-tauri/src/claude.rs`).
  claudeStatus: () => call<ClaudeStatus>('claude_status'),
  claudeSet: (on: boolean, write: boolean) => call<ClaudeStatus>('claude_set', { on, write }),
  /** Журнал дальше — раньше обращения `before`. */
  claudeLog: (before: number) => call<ClaudeEntry[]>('claude_log', { before }),
  claudeLogClear: () => call<void>('claude_log_clear'),
  claudeUndo: (id: number) => call<void>('claude_undo', { id }),
  /** Сохраняет расширение в «Загрузки»; open — и открывает: приложение Claude предложит его установить. */
  claudeBundle: (open: boolean) => call<string>('claude_bundle', { open }),
  /** Claude что-то сделал; undo — номер действия для «Вернуть». */
  onClaude: (f: (e: { entry: ClaudeEntry; undo: number | null }) => void) => on('claude', f),

  // Напоминания, виджеты и быстрый ввод (`src-tauri/src/ring.rs` и `quick.rs`).
  reminders: () => call<Reminders>('reminders'),
  remindersSet: (change: RemindChange) => call<Reminders>('reminders_set', { change }),
  /** Пробное напоминание через `secs` секунд. */
  reminderTest: (secs: number) => call<void>('reminder_test', { secs }),
  /** Оформление — виджетам телефона (looks/outside.ts). */
  outsideStyle: (style: string) => call<void>('outside_style', { style }),
  /** Телефон: спросить разрешение на уведомления (`allow` — а если он больше не спрашивает, открыть настройки), открыть его
   * настройки, поставить виджет. */
  phone: (what: 'ask' | 'allow' | 'notices' | 'exact' | 'battery' | 'pin', name?: string) => call<void>('phone', { what, name }),
  /** Страница, которую просили открыть нажатием на виджет или уведомление; пусто — никакую. */
  opened: () => call<{ day: Day; what: '' | 'week' | 'left' | 'sets' | 'habits' | 'stats_week' | 'stats_month' }>('opened'),
  onOpened: (f: () => void) => on('opened', f),
  /** Записи поменяли без этого окна: кнопкой уведомления, в виджете, в окошке быстрого ввода. */
  onChanged: (f: () => void) => on('changed', f),
  quickRead: (quick: Quick) => call<Read>('quick_read', { quick }),
  quickAdd: (quick: Quick) => call<{ said: string; day: Day | null }>('quick_add', { quick }),
  quickFit: (height: number) => call<void>('quick_fit', { height }),
  quickHide: () => call<void>('quick_hide'),
};

export type Api = typeof real;

export const api: Api = inApp ? real : demo;

/** Телефон: в приложении на Android. */
export const isMobileApp = inApp && /android|iphone|ipad/i.test(navigator.userAgent);

/** QR-код связи по Wi-Fi — камерой телефона. */
export async function scanQr(): Promise<string> {
  const scanner = await import('@tauri-apps/plugin-barcode-scanner');
  let perm = await scanner.checkPermissions();
  if (perm !== 'granted') perm = await scanner.requestPermissions();
  if (perm !== 'granted') throw new Error('Нет доступа к камере. Разрешите его в настройках телефона');
  const res = await scanner.scan({ windowed: false, formats: [scanner.Format.QRCode] });
  return res.content;
}

export function message(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  return String(e);
}
