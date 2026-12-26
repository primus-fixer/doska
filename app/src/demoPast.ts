// Прожитый год для демо в браузере: итогам и месяцам нужны прошлые страницы. У каждого числа дела всегда одни и те же.
import type { Ink, Line, Words } from './api';
import { add, diff, monday, parts, weekday, type Day } from './dates';
import { seeded } from './page/seeded';

type Row = Line & { order: number };
type Trace = { line: string; day: Day; time: string | null; order: number };

/** Дела с меткой: «Проверить смету #объект». */
const WORK = [
  'Проверить смету #объект',
  'Отправить акты #документы',
  'Согласовать спецификацию #объект',
  'Ответить заказчику',
  'Обновить схему подключения #объект',
  'Подписать накладные #документы',
  'Проверить протокол испытаний #объект',
  'Заказать кабель #склад',
  'Подготовить предложение',
  'Разобрать замечания #объект',
  'Отправить чертежи монтажникам #объект',
  'Проверить уставки #объект',
  'Оформить пропуск',
  'Выставить счёт #документы',
  'Собрать комплект документов #документы',
  'Проверить график работ #объект',
  'Ответить проектировщикам',
  'Заполнить табель #документы',
  'Сверить остатки #склад',
  'Договориться о приёмке #объект',
  'Дописать инструкцию',
  'Отдать приборы на поверку #склад',
  'Обновить прошивку на стенде',
  'Написать план испытаний #объект',
  'Подписать договор #документы',
  'Сверить список кабелей #объект',
  'Проверить маркировку в шкафах #объект',
  'Отправить запрос поставщику #склад',
  'Собрать замечания по схеме',
  'Согласовать отключение #объект',
  'Ответить на письмо из сетей',
  'Обновить перечень приборов',
  'Подготовить стенд к показу',
  'Проверить доставку реле #склад',
  'Записать показания счётчиков #объект',
  'Разобрать почту за неделю',
  'Сдать отчёт по объекту #документы',
  'Проверить расчёт токов',
  'Распечатать комплект схем #документы',
  'Договориться о пусконаладке #объект',
  'Описать неисправность для завода',
  'Проверить права доступа на сервере',
  'Подписать акт сверки #документы',
  'Найти замену блоку питания #склад',
];
const CALLS = ['Созвон с подрядчиком', 'Созвон с заказчиком', 'Совещание по срокам', 'Разбор на стенде', 'Встреча с поставщиком'];
const OWN = [
  'Купить продукты #дом',
  'Оплатить интернет #дом',
  'Позвонить маме',
  'Забрать посылку',
  'Поменять лампу в коридоре #дом',
  'Заправить машину #машина',
  'Записаться на шиномонтаж #машина',
  'Полить цветы #дом',
  'Постричься',
  'Вынести старые коробки #дом',
  'Помыть машину #машина',
  'Выбрать подарок',
  'Купить билеты в кино',
  'Разобрать шкаф #дом',
  'Починить кран #дом',
  'Оплатить квартиру #дом',
  'Вернуть книгу',
  'Договориться о встрече с друзьями',
  'Заменить масло #машина',
  'Навести порядок на столе',
  'Отдать куртку в химчистку',
  'Купить корм коту #дом',
  'Продлить страховку #машина',
  'Позвонить в поликлинику',
  'Заказать стол на субботу',
  'Повесить полку #дом',
  'Перебрать лекарства #дом',
  'Скачать карты для поездки',
  'Поздравить Андрея',
  'Проверить давление в шинах #машина',
  'Сварить суп на два дня #дом',
];
/** Поездки: за сколько недель до сегодняшнего дня, с какого дня недели и сколько дней. */
const AWAY: [number, number, number, string, Ink][] = [
  [5, 1, 3, 'Командировка в Тюмень', 'work'],
  [13, 0, 5, 'Командировка в Пермь', 'work'],
  [20, 0, 14, 'Отпуск', 'own'],
  [29, 1, 4, 'Командировка в Омск', 'work'],
  [41, 0, 3, 'Командировка в Казань', 'work'],
];
/** Своими словами: за сколько недель или месяцев до этого. */
const WEEKS: [number, string][] = [
  [1, 'Смету доделал, акты ушли. Письма откладывал до пятницы — отвечать на них с утра.'],
  [2, 'Приёмку перенесли, зато стенд готов. Дома почти ничего не успел.'],
  [3, 'Ровная неделя. Больше шести дел в день не ставить.'],
];
const MONTHS: [number, string][] = [
  [1, 'Две недели съел стенд. Закрыли замечания, спецификацию согласовали с третьего раза.'],
  [2, 'Пять дней в Перми. Отчёт сдал сразу — так и делать.'],
  [4, 'Отпуск. Перед ним отдал все документы, никто не звонил.'],
];

/** `last` — последний день, который здесь заполняется; `from` — первый. */
export function samplePast(now: Day, last: Day, from: Day, make: (day: Day, text: string, more: Partial<Row>) => Row) {
  const items: Row[] = [];
  const traces: Trace[] = [];
  const put = (day: Day, text: string, more: Partial<Row> = {}) => {
    const [name, tag] = text.split(' #');
    const it = make(day, name, { tags: tag ? [tag] : [], ...more });
    items.push(it);
    return it;
  };
  const away = AWAY.map(([weeks, w, long, text, ink]) => {
    const a = add(monday(now), w - 7 * weeks);
    return { a, b: add(a, long - 1), text, ink };
  });
  for (const x of away) if (x.b <= last && x.a >= from) put(x.a, x.text, { kind: 'event', ink: x.ink, until: x.b });

  // Одно и то же дело — не чаще раза в десять дней.
  const used = new Map<string, Day>();
  for (let d = from; d <= last; d = add(d, 1)) {
    const r = seeded(d);
    const pace = 0.7 + seeded(monday(d))() * 0.55;
    const w = weekday(d);
    const { m, d: num } = parts(d);
    const trip = away.find((x) => x.a <= d && d <= x.b);
    const rest = w > 4 || (m === 1 && num < 9) || trip?.ink === 'own';
    const pick = (pool: string[], n: number) => {
      const left = pool.filter((t) => !used.has(t) || diff(used.get(t)!, d) > 9);
      const out = Array.from({ length: Math.min(n, left.length) }, () => left.splice(Math.floor(r() * left.length), 1)[0]);
      out.forEach((t) => used.set(t, d));
      return out;
    };
    const work = rest ? 0 : Math.round((trip ? 2 + r() * 2 : 2.4 + r() * 4) * pace);
    const own = Math.round((trip ? r() * 1.2 : w > 4 ? 1.2 + r() * 3.6 : r() * 2.6) * pace);
    const rows = [...pick(WORK, work).map((t) => put(d, t, { ink: 'work' })), ...pick(OWN, own).map((t) => put(d, t))];
    if (!rest && w === 0) rows.push(put(d, 'Планёрка', { ink: 'work', time: '09:00', dur: 60 }));
    if (!rest && r() < 0.62) rows.push(put(d, CALLS[Math.floor(r() * CALLS.length)], { ink: 'work', time: ['10:00', '11:30', '14:00', '16:00'][Math.floor(r() * 4)], dur: [30, 60, 90][Math.floor(r() * 3)] }));
    if (!trip && w === weekday(now)) rows.push(put(d, 'Тренировка', { time: '18:30', dur: 90 }));
    if (!rest && r() < 0.7) rows[0].top = 1;
    if (!rest && rows.length > 3 && r() < 0.34) rows[1].top = 2;
    for (const it of rows) {
      const luck = r();
      if (it.top ? luck < 0.9 : luck < 0.83) it.state = 'done';
      else if (it.time || luck > 0.97) it.state = it.time ? null : 'dropped';
      else if (luck < 0.965) {
        // Не сделано — ушло на день-другой вперёд, иногда не один раз.
        let day = d;
        for (let i = 0; i < 1 + Math.floor(r() * 3); i++) {
          const next = add(day, 1 + Math.floor(r() * 2));
          if (next > last) break;
          traces.push({ line: it.id, day, time: null, order: it.order });
          day = next;
        }
        Object.assign(it, { day, top: 0, state: r() < 0.72 ? 'done' : null });
      }
    }
  }
  const words: Words[] = [
    ...WEEKS.map(([n, text]): Words => ({ term: 'week', from: add(monday(now), -7 * n), text })),
    ...MONTHS.map(([n, text]): Words => {
      const { y, m } = parts(now);
      const all = y * 12 + m - 1 - n;
      return { term: 'month', from: `${Math.floor(all / 12)}-${String((all % 12) + 1).padStart(2, '0')}-01`, text };
    }),
  ].filter((x) => diff(from, x.from) >= 0);
  return { items, traces, words };
}
