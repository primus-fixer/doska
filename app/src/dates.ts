// Даты без часового пояса — строкой «2026-12-24». Счёт идёт в целых днях; время устройства не участвует: какой сегодня
// день, говорит ядро.
export type Day = string;

export const MONTHS = ['января', 'февраля', 'марта', 'апреля', 'мая', 'июня', 'июля', 'августа', 'сентября', 'октября', 'ноября', 'декабря'];
export const MONTH_NAMES = ['Январь', 'Февраль', 'Март', 'Апрель', 'Май', 'Июнь', 'Июль', 'Август', 'Сентябрь', 'Октябрь', 'Ноябрь', 'Декабрь'];
/** «В декабре». */
export const MONTHS_IN = ['январе', 'феврале', 'марте', 'апреле', 'мае', 'июне', 'июле', 'августе', 'сентябре', 'октябре', 'ноябре', 'декабре'];
export const WEEKDAYS = ['понедельник', 'вторник', 'среда', 'четверг', 'пятница', 'суббота', 'воскресенье'];
export const SHORT = ['пн', 'вт', 'ср', 'чт', 'пт', 'сб', 'вс'];

const NB = '\u00a0';
const two = (n: number) => String(n).padStart(2, '0');
const num = (s: Day) => {
  const { y, m, d } = parts(s);
  return Date.UTC(y, m - 1, d) / 864e5;
};

export function parts(s: Day): { y: number; m: number; d: number } {
  const [y, m, d] = s.split('-').map(Number);
  return { y, m, d };
}

export const make = (y: number, m: number, d: number): Day => `${y}-${two(m)}-${two(d)}`;

export function add(s: Day, n: number): Day {
  const d = new Date((num(s) + n) * 864e5);
  return make(d.getUTCFullYear(), d.getUTCMonth() + 1, d.getUTCDate());
}

/** На сколько дней b позже a. */
export const diff = (a: Day, b: Day) => num(b) - num(a);

/** День недели: 0 — понедельник, 6 — воскресенье. */
export const weekday = (s: Day) => (((num(s) + 3) % 7) + 7) % 7;
export const monday = (s: Day) => add(s, -weekday(s));
export const daysIn = (y: number, m: number) => new Date(Date.UTC(y, m, 0)).getUTCDate();
/** Месяц через n месяцев. */
export const stepMonth = ({ y, m }: { y: number; m: number }, n: number) => {
  const all = y * 12 + (m - 1) + n;
  return { y: Math.floor(all / 12), m: (all % 12) + 1 };
};

/** «24 декабря»; в другом году — «24 декабря 2025». */
export const dayMonth = (s: Day, today?: Day) => `${parts(s).d}${NB}${MONTHS[parts(s).m - 1]}${today && parts(today).y !== parts(s).y ? ` ${parts(s).y}` : ''}`;
/** «24 дек» */
export const brief = (s: Day) => `${parts(s).d}${NB}${MONTHS[parts(s).m - 1].slice(0, 3)}`;
/** «чт, 24 дек» */
export const shortDay = (s: Day) => `${SHORT[weekday(s)]}, ${brief(s)}`;

/** «21–27 декабря», а через границу месяца — «28 декабря – 3 января»; short — «28 дек – 3 янв». */
export const range = (a: Day, b: Day, short = false) =>
  parts(a).m === parts(b).m ? `${parts(a).d}–${dayMonth(b)}` : short ? `${brief(a)} – ${brief(b)}` : `${dayMonth(a)} – ${dayMonth(b)}`;

export const toMin = (t: string) => Number(t.slice(0, 2)) * 60 + Number(t.slice(3));
export const toTime = (m: number) => `${two(Math.floor(m / 60) % 24)}:${two(m % 60)}`;
/** «9:30» — без нуля впереди. */
export const clock = (t: string) => t.replace(/^0/, '');
/** «1 ч 30 мин» */
export const span = (m: number) => [m >= 60 && `${Math.floor(m / 60)}${NB}ч`, m % 60 > 0 && `${m % 60}${NB}мин`].filter(Boolean).join(' ') || `0${NB}мин`;

/** «сегодня», «завтра», «вчера»…; дальше — пусто. */
export function near(day: Day, today: Day): string {
  return ({ '-2': 'позавчера', '-1': 'вчера', '0': 'сегодня', '1': 'завтра', '2': 'послезавтра' } as Record<string, string>)[diff(today, day)] ?? '';
}

/** Куда перенесли: «сегодня», «завтра», «26 декабря», «когда-нибудь». */
export function whenText(day: Day | null, today: Day): string {
  if (day === null) return 'когда-нибудь';
  const n = near(day, today);
  return n === 'сегодня' || n === 'завтра' ? n : dayMonth(day, today);
}

/** Слово в нужной форме: plural(3, 'дело', 'дела', 'дел') → «дела». */
export const plural = (n: number, one: string, few: string, many: string) => {
  const a = n % 10;
  const b = n % 100;
  return a === 1 && b !== 11 ? one : a > 1 && a < 5 && (b < 12 || b > 14) ? few : many;
};

/** Часовые пояса для карточки дела: сначала Россия с запада на восток, потом соседи и дальние. */
export const ZONES: [string, string][] = [
  ['Europe/Kaliningrad', 'Калининград'],
  ['Europe/Moscow', 'Москва'],
  ['Europe/Samara', 'Самара'],
  ['Asia/Yekaterinburg', 'Екатеринбург'],
  ['Asia/Omsk', 'Омск'],
  ['Asia/Novosibirsk', 'Новосибирск'],
  ['Asia/Krasnoyarsk', 'Красноярск'],
  ['Asia/Irkutsk', 'Иркутск'],
  ['Asia/Yakutsk', 'Якутск'],
  ['Asia/Vladivostok', 'Владивосток'],
  ['Asia/Magadan', 'Магадан'],
  ['Asia/Kamchatka', 'Петропавловск-Камчатский'],
  ['Europe/Minsk', 'Минск'],
  ['Asia/Almaty', 'Алматы'],
  ['Asia/Tashkent', 'Ташкент'],
  ['Asia/Tbilisi', 'Тбилиси'],
  ['Asia/Yerevan', 'Ереван'],
  ['Asia/Baku', 'Баку'],
  ['Europe/Istanbul', 'Стамбул'],
  ['Asia/Dubai', 'Дубай'],
  ['Asia/Kolkata', 'Дели'],
  ['Asia/Shanghai', 'Пекин'],
  ['Europe/Berlin', 'Берлин'],
  ['Europe/London', 'Лондон'],
  ['UTC', 'Гринвич (UTC)'],
];

/** Город пояса: «Екатеринбург»; незнакомый — как называется в системе. */
export const zoneCity = (zone: string) => ZONES.find(([z]) => z === zone)?.[1] ?? zone.split('/').pop()?.replace(/_/g, ' ') ?? zone;
/** Время по часам пояса у строки: «10:00 мск», «10:00, Омск». */
export const zoneTime = (time: string, zone: string) => (zone === 'Europe/Moscow' ? `${clock(time)}${NB}мск` : `${clock(time)}, ${zoneCity(zone)}`);
