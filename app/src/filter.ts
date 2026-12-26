// Фильтр: что показать на всех экранах сразу. Скрытое никуда не девается — о нём говорит полоска вверху страницы.
import type { Filter, Kind, Line, Page, What } from './api';

export const NO_FILTER: Filter = { ink: null, what: [], tags: [], hide: [] };
export const isOn = (f: Filter) => !!f.ink || f.what.length + f.tags.length + f.hide.length > 0;

export const WHAT: [What, string][] = [
  ['task', 'Дела'],
  ['event', 'События'],
  ['note', 'Заметки'],
  ['main', 'Главное'],
];
export const HIDE: [Filter['hide'][number], string][] = [
  ['done', 'Без сделанного'],
  ['repeat', 'Без повторов'],
];

/** Метки сравниваются без оглядки на заглавные и «ё» — как и везде. */
const key = (t: string) => t.toLowerCase().replace(/ё/g, 'е');

/** Подходит ли строка: личное или рабочее, любой из видов, любая из меток, и не из того, что велено убрать. */
export function fits(l: Line, f: Filter): boolean {
  if (f.ink && l.ink !== f.ink) return false;
  if (f.what.length && !f.what.some((w) => (w === 'main' ? l.top > 0 : l.kind === w))) return false;
  if (f.tags.length && !l.tags.some((t) => f.tags.some((x) => key(x) === key(t)))) return false;
  return !((f.hide.includes('done') && (l.state || l.moved)) || (f.hide.includes('repeat') && l.repeat));
}

/** Страница, на которой только подходящее. `kept` — строки, которых коснулись при этом фильтре: отметили сделанным — черта на
 * месте, а не пустота под рукой. */
export function sift(page: Page, f: Filter, kept: ReadonlySet<string>): Page {
  if (!isOn(f)) return page;
  const some = (list: Line[]) => list.filter((l) => kept.has(l.id) || fits(l, f));
  return { ...page, spans: some(page.spans), top: some(page.top), rest: some(page.rest) };
}

/** Что из фильтра относится к итогам: сделанное и события в них — своим порядком. */
export const forStats = (f: Filter): Filter => ({ ...f, what: f.what.filter((w) => w === 'main'), hide: f.hide.filter((h) => h === 'repeat') });
/** Относится ли он к привычкам: у них есть только цвет. */
export const forHabits = (f: Filter) => !f.what.length && !f.tags.length;

const and = (list: string[]) => list.join(' и ');
const WORDS: Record<What, string> = { task: 'дела', event: 'события', note: 'заметки', main: 'главное' };

/** Словами: «Только рабочее, события, #объект, без повторов». */
export function filterText(f: Filter): string {
  const only = [f.ink && { own: 'личное', work: 'рабочее' }[f.ink], and(WHAT.filter(([w]) => f.what.includes(w)).map(([w]) => WORDS[w])), and(f.tags.map((t) => `#${t}`))].filter(Boolean);
  const text = [...(only.length ? [`Только ${only.join(', ')}`] : []), ...HIDE.filter(([h]) => f.hide.includes(h)).map(([, name]) => name.toLowerCase())].join(', ');
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Какой начать новую строку, чтобы она подошла: если выбран один вид или одна метка — сразу с ними. */
export function bornAs(f: Filter): { kind?: Kind; tags?: string[] } {
  const [what] = f.what;
  return { ...(f.what.length === 1 && what !== 'main' && { kind: what }), ...(f.tags.length === 1 && { tags: f.tags }) };
}
