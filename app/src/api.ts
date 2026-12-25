// Команды приложения: вход, связь по Wi-Fi, облако, резервные копии и обновления — общие, из kit; страница дня — ниже
// (`src-tauri/src/day.rs`). В браузере (`npm run dev`) вместо них — демо в памяти (demo.ts).
import { backupCommands, cloudCommands, lockCommands, updateCommands, wifiCommands } from '@primus-fixer/kit/ui';
import type { Day } from './dates';
import { demo } from './demo';
import type { Rule } from './repeat';

export { LOCKED, type LockStatus } from '@primus-fixer/kit/ui';

/** Запущено внутри приложения (Tauri), а не в браузере. */
export const inApp = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** О приложении — для экрана настроек. */
export type About = { version: string; key_method: string; device: string; records: number };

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
  repeat: Every | null;
};

/** К какому повтору относится строка: правило, оно же словами, и день, за который она, — её могли перенести. */
export type Every = { rule: Rule; label: string; day: Day };

export type Page = { day: Day | null; off: boolean; short: boolean; spans: Line[]; top: Line[]; rest: Line[] };
/** День в календаре: выходной ли и что на нём стоит. */
export type DaySum = { day: Day; off: boolean; short: boolean; dots: { ink: Ink; done: boolean }[] };
/** repeat — удалили повтор с этого дня: его правило словами. */
export type Deleted = { id: string; text: string; ink: Ink; day: Day | null; repeat: string | null; at: number };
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

export type NewLine = Partial<Pick<Line, 'text' | 'kind' | 'ink' | 'time' | 'dur' | 'until'>> & { id: string; day: Day | null; after?: string | null; zone?: string | null; top?: boolean; repeat?: Rule | null };
/** Что поменять: поля, которых нет, остаются как есть; null — убрать. */
export type Patch = Partial<Pick<Line, 'text' | 'kind' | 'ink' | 'time' | 'dur' | 'until' | 'note'>> & { zone?: string | null };
/** Куда поставить: на то же место (на новой странице — в конец), в конец, перед строкой. */
export type Spot = 'keep' | 'end' | { before: string };

/** Понятое из строки: как показать, из каких слов и — у цвета — какое слово его подсказало. */
export type Part = { what: 'day' | 'repeat' | 'time' | 'dur' | 'zone' | 'kind' | 'ink' | 'top'; label: string; words: string[]; why?: string };
/** Что понятно из строки: текст без этих слов и поля дела. */
export type Read = { text: string; day: Day | null; until: Day | null; time: string | null; zone: string | null; dur: number | null; repeat: Rule | null; kind: Kind | null; ink: Ink | null; top: boolean; parts: Part[] };
/** Как читать: `was` — текст готовой строки, когда её открыли (понимаются только новые слова), `skip` — слова, которые
 * велено оставить текстом, `pen` — ручка в руке, `guess` — подсказывать ли цвет, `typing` — слово может быть недописано. */
export type Reading = { was: string | null; skip: string[]; pen: Ink; guess: boolean; typing: boolean };
/** Строку дописали. `next` — и у всех следующих повторов. */
export type Written = { id: string; text: string; new: NewLine | null; next: boolean; how: Reading };

const call = async <T,>(cmd: string, args?: Record<string, unknown>) => (await import('@tauri-apps/api/core')).invoke<T>(cmd, args);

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
