// Разбор строки для демо в браузере: самое частое из того, что понимает ядро (`doska_core::parse` и `ink`). Настоящие
// правила и набор фраз с ответами — в ядре.
import type { Ink, Kind, Part, Read, Reading } from './api';
import { MONTHS, SHORT, add, clock, dayMonth, daysIn, diff, make, parts, span, toTime, weekday, type Day } from './dates';
import { ruleText, type Rule } from './repeat';

const B = '(?<![\\p{L}\\p{N}.:])';
const E = '(?![\\p{L}\\p{N}:]|\\.\\d)';
const rx = (s: string) => new RegExp(`${B}(?:${s})${E}`, 'iu');
const WD = ['понедельник', 'вторник', 'сред[ау]', 'четверг', 'пятниц[ау]', 'суббот[ау]', 'воскресенье'];
const WDS = ['понедельникам', 'вторникам', 'средам', 'четвергам', 'пятницам', 'субботам', 'воскресеньям'];
const index = (list: string[], word: string) => list.findIndex((w) => new RegExp(`^${w}$`, 'iu').test(word));
/** Час 1–7 без «утра» — после полудня: «в 3» — это 15:00. */
const hour = (h: string, part?: string) => {
  const n = Number(h);
  if (part) return /утра|ночи/i.test(part) ? n % 12 : n < 12 ? n + 12 : n;
  return n >= 1 && n <= 7 ? n + 12 : n;
};
const PART = '(?:\\s+(утра|дня|вечера|ночи))?';

/** Основа слова: «смету» и «смета» — одно и то же. */
export const stem = (w: string) => {
  const s = w.toLowerCase().replace(/ё/g, 'е');
  const cut = s.replace(s.length > 4 ? /(?:ями|ами|ого|его|ому|ему|ах|ях|ам|ям|ом|ем|ой|ей|ов|ев|ий|ый|ая|ое|ее|ые|ие|ую|ия|ию|ии|[аяоеыиуюьй])$/ : /[аяоеыиуюьй]$/, '');
  return cut.length < 3 ? s : cut;
};
const USUAL: Record<Ink, Set<string>> = {
  work: new Set('планёрка совещание созвон заказчик подрядчик монтажник инженер смета акт договор чертёж отчёт заявка объект склад командировка протокол клиент проект начальник'.split(' ').map(stem)),
  own: new Set('мама папа бабушка жена муж сын дочка дети семья друзья гости врач стоматолог аптека тренировка бассейн каток кино театр подарки подарок ужин уборка дача отпуск школа дом'.split(' ').map(stem)),
};
/** Чем писали бы эту строку, судя по словам; спорное — ничем. */
function guess(text: string): { ink: Ink; word: string } | null {
  const words = (text.match(/\p{L}{3,}/gu) ?? []).flatMap((word) => (['work', 'own'] as Ink[]).filter((ink) => USUAL[ink].has(stem(word))).map((ink) => ({ ink, word })));
  return words.length && words.every((w) => w.ink === words[0].ink) ? words[0] : null;
}

export function demoRead(source: string, today: Day, how: Reading): Read {
  const skip = how.was === null ? how.skip : [...how.skip, ...demoRead(how.was, today, { ...how, was: null }).parts.flatMap((p) => p.words)];
  const out: Read = { text: '', day: null, until: null, time: null, zone: null, dur: null, repeat: null, kind: null, ink: null, top: false, tags: [], parts: [] };
  let rest = source;
  /** Ищет слова и, если они не оставлены текстом, забирает их из строки. */
  const take = (what: Part['what'], re: RegExp, use: (m: RegExpExecArray) => string | null) => {
    const m = re.exec(rest);
    if (!m || skip.includes(m[0].trim())) return !!m;
    const label = use(m);
    if (!label) return false;
    rest = `${rest.slice(0, m.index)} ${rest.slice(m.index + m[0].length)}`;
    out.parts.push({ what, label, words: [m[0].trim()] });
    return true;
  };
  take('kind', /^\s*[-–—]\s+/, () => ((out.kind = 'note' as Kind), 'заметка'));

  const every = (rule: Rule) => ruleText((out.repeat = rule));
  take('repeat', rx('кажд(?:ый|ые)\\s+день|ежедневно'), () => every({ every: 'day' })) ||
    take('repeat', rx('по\\s+будням|каждый\\s+будний\\s+день'), () => every({ every: 'workday' })) ||
    take('repeat', rx('кажд(?:ый|ую|ое)\\s+([\\p{L}]+)'), (m) => (index(WD, m[1]) < 0 ? null : every({ every: 'week', days: [index(WD, m[1]) + 1] }))) ||
    take('repeat', rx('по\\s+([\\p{L}]+)(?:\\s+и\\s+([\\p{L}]+))?'), (m) => {
      const days = [m[1], m[2]].filter(Boolean).map((w) => index(WDS, w) + 1);
      return days.includes(0) ? null : every({ every: 'week', days });
    }) ||
    take('repeat', rx('в\\s+последний\\s+день\\s+месяца'), () => every({ every: 'last' })) ||
    take('repeat', rx('каждое\\s+(\\d{1,2})(?:-е)?(?:\\s+число)?'), (m) => (Number(m[1]) > 31 ? null : every({ every: 'month', days: [Number(m[1])] }))) ||
    take('repeat', rx('кажды[ей]\\s+(\\d{1,2})\\s+(?:дня|дней)'), (m) => every({ every: 'days', n: Number(m[1]) }));

  const at = (min: number) => clock((out.time = toTime(min)));
  take('time', rx(`с\\s+(\\d{1,2})(?::(\\d\\d))?\\s+до\\s+(\\d{1,2})(?::(\\d\\d))?${PART}`), (m) => {
    const [a, b] = [hour(m[1], m[5]) * 60 + Number(m[2] ?? 0), hour(m[3], m[5]) * 60 + Number(m[4] ?? 0)];
    if (a >= 1440 || b > 1440 || b <= a) return null;
    out.dur = b - a;
    return `${at(a)}–${clock(toTime(b))}`;
  }) ||
    take('time', rx(`в\\s+(\\d{1,2})(?::(\\d\\d))?(?:\\s+час(?:а|ов)?)?${PART}`), (m) => {
      const h = m[2] && !m[3] ? Number(m[1]) : hour(m[1], m[3]);
      return h > 23 || Number(m[2] ?? 0) > 59 ? null : at(h * 60 + Number(m[2] ?? 0));
    }) ||
    take('time', rx('(\\d{1,2}):(\\d\\d)'), (m) => (Number(m[1]) > 23 || Number(m[2]) > 59 ? null : at(Number(m[1]) * 60 + Number(m[2]))));

  const long = (min: number) => span((out.dur = min));
  if (out.dur === null)
    take('dur', rx('на\\s+полчаса'), () => long(30)) ||
      take('dur', rx('на\\s+(?:(\\d{1,2})\\s+)?час(?:а|ов)?'), (m) => long(Number(m[1] ?? 1) * 60)) ||
      take('dur', rx('на\\s+(\\d{1,3})\\s+мин(?:ут[ыу]?)?'), (m) => long(Number(m[1])));

  const on = (day: Day) => `${dayMonth((out.day = day), today)}, ${SHORT[weekday(day)]}`;
  /** Число и месяц без года — ближайшие впереди. */
  const date = (d: number, m: number) => {
    const y = parts(today).y;
    if (m < 1 || m > 12 || d < 1 || d > daysIn(y, m)) return null;
    return on(make(diff(today, make(y, m, d)) < 0 ? y + 1 : y, m, d));
  };
  if (!out.repeat)
    take('day', rx('послезавтра'), () => on(add(today, 2))) ||
      take('day', rx('завтра'), () => on(add(today, 1))) ||
      take('day', rx('сегодня'), () => on(today)) ||
      take('day', rx('через\\s+(?:(\\d{1,3})\\s+)?(день|дня|дней|неделю|недели|недель)'), (m) => on(add(today, Number(m[1] ?? 1) * (/^нед/i.test(m[2]) ? 7 : 1)))) ||
      take('day', rx('(\\d{1,2})\\.(\\d{1,2})'), (m) => date(Number(m[1]), Number(m[2]))) ||
      take('day', rx(`(\\d{1,2})\\s+(${MONTHS.join('|')})`), (m) => date(Number(m[1]), MONTHS.indexOf(m[2].toLowerCase()) + 1)) ||
      take('day', rx('во?\\s+([\\p{L}]+)'), (m) => (index(WD, m[1]) < 0 ? null : on(add(today, (index(WD, m[1]) - weekday(today) + 7) % 7 || 7))));

  // Метки: «#объект»; «#личное» и «#работа» — чем написано.
  rest = rest.replace(/(?<![\p{L}\p{N}])#(?!(?:личное|работа|рабочее)(?![\p{L}\p{N}_-]))((?=\S*\p{L})[\p{L}\p{N}]+(?:[-_][\p{L}\p{N}]+)*)/giu, (word: string, name: string) => {
    if (skip.includes(word.toLowerCase())) return word;
    out.tags.push(name);
    out.parts.push({ what: 'tag', label: word, words: [word.toLowerCase()] });
    return ' ';
  });
  for (const [ink, label, words] of [
    ['work', 'рабочее', '#работа|#рабочее|по\\s+работе|^\\s*рабочее(?!\\s+мест)|рабочее\\s*$'],
    ['own', 'личное', '#личное|по\\s+личному|^\\s*личное(?!\\s+дел)|личное\\s*$'],
  ] as [Ink, string, string][])
    if (!out.ink) take('ink', new RegExp(`(?<!\\p{L})(?:${words})(?!\\p{L})`, 'iu'), () => ((out.ink = ink), label));
  take('top', /(?:^\s*!+\s*|\s!+\s*$)/, () => ((out.top = true), 'главное'));

  const text = rest.replace(/\s+/g, ' ').replace(/^[\s,.;:–—-]+|[\s,;:–—-]+$/g, '');
  out.text = out.parts.length && /^\p{Lu}/u.test(source.trim()) ? text.slice(0, 1).toUpperCase() + text.slice(1) : text;
  const hint = !out.ink && how.guess ? guess(how.typing ? text.replace(/(?<!\p{L})\p{L}{1,4}$/u, '') : text) : null;
  const label = hint?.ink === 'work' ? 'рабочее' : 'личное';
  if (hint && hint.ink !== how.pen && !skip.includes(`цвет ${label}`)) {
    out.ink = hint.ink;
    out.parts.push({ what: 'ink', label, words: [`цвет ${label}`], why: hint.word });
  }
  const order: Part['what'][] = ['day', 'repeat', 'time', 'dur', 'zone', 'kind', 'ink', 'top', 'tag'];
  out.parts.sort((a, b) => order.indexOf(a.what) - order.indexOf(b.what));
  return out;
}
