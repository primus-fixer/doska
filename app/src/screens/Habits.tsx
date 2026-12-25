// Сетка привычек — вторая половина «Месяца». На компьютере таблица: привычки строками, дни столбцами. На телефоне у
// каждой привычки имя с клеткой сегодняшнего дня, а под ним — полоса всего месяца; нажали — открылся её календарь.
import { useRef, useState, type CSSProperties, type KeyboardEvent } from 'react';
import { api, type Habit } from '../api';
import * as book from '../book';
import { SHORT, WEEKDAYS, add, dayMonth, daysIn, make, parts, weekday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { EVERY, goes, isDone, sumText, wanted } from '../habits';
import { Box } from '../page/Habits';
import { Icon } from '../ui';
import { Halo } from './Week';

/** С чего обычно начинают. */
const IDEAS = ['Зарядка', 'Вода', 'Читать 20 минут', 'Лечь до 23:00'];

export default function Habits({ y, m }: { y: number; m: number }) {
  const desk = useDeskContext();
  const { today, wide } = desk;
  const first = make(y, m, 1);
  const days = Array.from({ length: daysIn(y, m) }, (_, i) => add(first, i));
  const last = days[days.length - 1];
  const sums = book.useDays(first, last);
  const list = book.useHabits(first, last);
  const now = book.useHabits(today, today);
  if (!list || !now) return null;
  const off = (d: Day) => sums.get(d)?.off ?? weekday(d) > 4;
  if (!list.length) return <Empty any={now.length > 0} past={last < today} />;
  return wide ? <Table list={list} days={days} off={off} /> : <Strips list={list} days={days} off={off} />;
}

type Props = { list: Habit[]; days: Day[]; off: (d: Day) => boolean };

/** Как выглядит клетка: выходной, сегодня, начало недели, в этот день не нужна, уже закончена, ещё не наступила. */
const cellClass = (h: Habit, d: Day, today: Day, off: boolean) =>
  [off && 'off', d === today && 'today', weekday(d) === 0 && 'mon', !wanted(h, d) && 'free', h.until && d > h.until && 'over', d > today && 'later'].filter(Boolean).join(' ');

function NewHabit() {
  const desk = useDeskContext();
  return (
    <button type="button" className="hnew" onClick={() => desk.openSheet({ type: 'habit', id: null })}>
      <Icon name="plus" size={18} stroke={2} />
      Новая привычка
    </button>
  );
}

function Table({ list, days, off }: Props) {
  const desk = useDeskContext();
  const { today } = desk;
  const box = useRef<HTMLDivElement>(null);
  // С клавиатуры в сетку входят один раз, дальше — стрелками.
  const [at, setAt] = useState('');
  const active = [...days].reverse().find((d) => d <= today) ?? '';
  const stop = at || `${list[0].id} ${active}`;
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    const from = e.target instanceof HTMLElement ? e.target.closest<HTMLElement>('button.hc') : null;
    const step = { ArrowLeft: [0, -1], ArrowRight: [0, 1], ArrowUp: [-1, 0], ArrowDown: [1, 0] }[e.key];
    if (!from || !step) return;
    e.preventDefault();
    e.stopPropagation();
    const rows = [...box.current!.querySelectorAll('.htr')];
    const row = from.closest('.htr')!;
    const i = [...row.children].indexOf(from);
    const next = rows[rows.indexOf(row) + step[0]]?.children[i + step[1]];
    if (next instanceof HTMLElement && next.matches('button.hc')) next.focus();
  };
  return (
    <div className="hwrap">
      <div className="htable" role="group" aria-label="Привычки за месяц" ref={box} style={{ '--n': days.length } as CSSProperties} onKeyDown={keys}>
        <div className="hhead" aria-hidden="true">
          <span />
          {days.map((d) => (
            <span key={d} className={['hd', off(d) && 'off', d === today && 'today', weekday(d) === 0 && 'mon'].filter(Boolean).join(' ')}>
              <span className="ww">{SHORT[weekday(d)]}</span>
              <span className="wn num">
                {parts(d).d}
                {d === today && <Halo />}
              </span>
            </span>
          ))}
          <span />
        </div>
        {list.map((h) => (
          <div key={h.id} className={`htr ${h.ink}`}>
            <button type="button" className="hname" title="Изменить привычку" onClick={() => desk.openSheet({ type: 'habit', id: h.id })}>
              <span className="t">{h.text}</span>
            </button>
            {days.map((d) => {
              const on = isDone(h, d);
              const cls = `hc ${cellClass(h, d, today, off(d))}`;
              const mark = <Box on={on} seed={`${h.id}@${d}`} />;
              const key = `${h.id} ${d}`;
              // Будущее не отмечают, законченное — тоже.
              if (d > today || (h.until && d > h.until))
                return (
                  <span key={d} className={cls} aria-hidden="true">
                    {mark}
                  </span>
                );
              return (
                <button key={d} type="button" className={cls} aria-pressed={on} aria-label={`${h.text}, ${dayMonth(d)}, ${WEEKDAYS[weekday(d)]}`} tabIndex={key === stop ? 0 : -1} onFocus={() => setAt(key)} onClick={() => desk.markHabit(h, d, !on)}>
                  {mark}
                </button>
              );
            })}
            <span className="hsum num">{sumText(h)}</span>
          </div>
        ))}
        <NewHabit />
      </div>
    </div>
  );
}

function Strips({ list, days, off }: Props) {
  const desk = useDeskContext();
  const { today } = desk;
  const now = days.includes(today);
  return (
    <div className="weekbody hstrips" data-pager>
      <div className="hruler" aria-hidden="true">
        {days.map((d) => (
          <span key={d} className={['num', off(d) && 'off', d === today && 'today', weekday(d) === 0 && 'mon'].filter(Boolean).join(' ')}>
            {weekday(d) === 0 || (parts(d).d === 1 && weekday(d) < 6) ? parts(d).d : ''}
          </span>
        ))}
      </div>
      {list.map((h) => {
        const open = () => desk.openSheet({ type: 'habit', id: h.id });
        const on = isDone(h, today);
        return (
          <section key={h.id} className={`hrow ${h.ink}`}>
            <button type="button" className="hname" onClick={open}>
              <span className="t">{h.text}</span>
              <span className="hsum num">{sumText(h)}</span>
            </button>
            {now && goes(h, today) && (
              <button type="button" className="hc today" aria-pressed={on} aria-label={`${h.text}, сегодня`} onClick={() => desk.markHabit(h, today, !on)}>
                <Box on={on} seed={`${h.id}@${today}`} />
              </button>
            )}
            <button type="button" className="hline" aria-label={`${h.text}: отмечено ${sumText(h)}. Открыть календарь`} onClick={open}>
              {days.map((d) => (
                <i key={d} className={`${cellClass(h, d, today, off(d))}${isDone(h, d) ? ' on' : ''}`} />
              ))}
            </button>
          </section>
        );
      })}
      <NewHabit />
    </div>
  );
}

function Empty({ any, past }: { any: boolean; past: boolean }) {
  const desk = useDeskContext();
  const [used, setUsed] = useState<string[]>([]);
  if (any)
    return (
      <div className="hempty">
        <p>{past ? 'В этом месяце привычек ещё не было.' : 'Привычек на этот месяц нет.'}</p>
      </div>
    );
  const start = (text: string) => {
    setUsed([...used, text]);
    void desk.act(`Привычка добавлена: ${text}`, () => api.habitSave(book.newId(), { text, ink: 'own', often: { days: EVERY }, remind: null }, null));
  };
  return (
    <div className="hempty">
      <p>То, что делаете каждый день или по дням недели: одна строка — одна привычка, одна клетка — один день. Отмечают их здесь и внизу страницы дня.</p>
      <div className="chips">
        {IDEAS.filter((t) => !used.includes(t)).map((t) => (
          <button key={t} type="button" className="chip" onClick={() => start(t)}>
            {t}
          </button>
        ))}
      </div>
      <NewHabit />
    </div>
  );
}
