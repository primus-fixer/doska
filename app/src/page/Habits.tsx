// Привычки на странице дня: внизу листа, клетками. Отметить можно сегодня и на любой прошлой странице.
import { useLayoutEffect, useRef } from 'react';
import { useHabits } from '../book';
import { add, dayMonth, monday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { due, isDone } from '../habits';
import { look, type Marks } from '../looks';
import { Icon } from '../ui';
import { calm, seeded } from './Strike';

/** Клетка: отмеченная — заштрихована. Штрихи у одной клетки всегда одни и те же. На бумаге знаки свои — `marks`. */
export function Box({ on, seed, marks = look().marks }: { on: boolean; seed: string; marks?: Marks }) {
  const { box, fill } = marks;
  const line = useRef<SVGPathElement>(null);
  const first = useRef(true);
  useLayoutEffect(() => {
    if (first.current) first.current = false;
    else if (on && !calm()) line.current?.animate([{ strokeDashoffset: 1 }, { strokeDashoffset: 0 }], { duration: 240, easing: 'ease-out' });
  }, [on]);
  return (
    <svg className={`box${on ? ' on' : ''}`} viewBox="0 0 28 28" aria-hidden="true">
      <path className="rim" d={box} />
      {on && <path className="fill" ref={line} pathLength="1" d={fill[Math.floor(seeded(seed)() * fill.length)]} />}
    </svg>
  );
}

export function HabitStrip({ day }: { day: Day }) {
  const desk = useDeskContext();
  const week = monday(day);
  const all = useHabits(week, add(week, 6));
  const row = useRef<HTMLDivElement>(null);
  const list = all?.filter((h) => due(h, day)) ?? [];
  const n = list.length;
  // На телефоне привычки в одну линейку: видно с первой неотмеченной.
  useLayoutEffect(() => {
    const el = row.current;
    const next = el?.querySelector<HTMLElement>('[aria-pressed="false"]');
    if (el && next) el.scrollLeft = next.offsetLeft - el.offsetLeft - 8;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [day, n]);
  if (!n || day > desk.today) return null;
  return (
    <section className="habits" aria-label="Привычки">
      <button type="button" className="habits-all" aria-label="Привычки: весь месяц" title="Привычки: весь месяц" onClick={() => desk.openHabits(day)}>
        <Icon name="habits" size={20} />
      </button>
      <div className="habits-row" ref={row}>
        {list.map((h) => {
          const on = isDone(h, day);
          return (
            <button key={h.id} type="button" className={`habit ${h.ink}${on ? ' on' : ''}`} aria-pressed={on} aria-label={`${h.text}, ${dayMonth(day)}`} onClick={() => desk.markHabit(h, day, !on)}>
              <Box on={on} seed={`${h.id}@${day}`} />
              <span className="t">{h.text}</span>
              {'times' in h.often && (
                <span className="habit-n num">
                  {h.done.length}/{h.often.times}
                </span>
              )}
            </button>
          );
        })}
      </div>
    </section>
  );
}
