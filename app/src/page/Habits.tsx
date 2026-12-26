// Привычки на странице дня: внизу листа, клетками. Отметить можно сегодня и на любой прошлой странице.
import { useLayoutEffect, useRef } from 'react';
import type { Habit } from '../api';
import { useHabits } from '../book';
import { add, dayMonth, monday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { forHabits } from '../filter';
import { amountOf, amountText, due, hasRun, isDone, partOf, runText } from '../habits';
import { look, type Marks } from '../looks';
import { Icon } from '../ui';
import { calm } from './Strike';
import { seeded } from './seeded';

/** Клетка: отмеченная — заштрихована, `part` — какая её часть. Штрихи у одной клетки всегда одни и те же. На бумаге знаки
 * свои — `marks`. */
export function Box({ on, part = on ? 1 : 0, seed, marks = look().marks }: { on: boolean; part?: number; seed: string; marks?: Marks }) {
  const { box, fill, level } = marks;
  const line = useRef<SVGPathElement>(null);
  const was = useRef(part);
  useLayoutEffect(() => {
    const from = was.current;
    was.current = part;
    if (part > from && !calm()) line.current?.animate([{ strokeDashoffset: 1 - from }, { strokeDashoffset: 1 - part }], { duration: 240, easing: 'ease-out' });
  }, [part]);
  // Без штрихов часть клетки залита снизу, как в мерном стакане, а галочка — только когда сделано всё.
  const high = 14 * part;
  return (
    <svg className={`box${on ? ' on' : ''}`} viewBox="0 0 28 28" aria-hidden="true">
      <path className="rim" d={box} />
      {level && !on && part > 0 && <rect className="level" x="7" y={21 - high} width="14" height={high} rx="2" />}
      {(on || (part > 0 && !level)) && <path className="fill" ref={line} pathLength="1" strokeDashoffset={1 - part} d={fill[Math.floor(seeded(seed)() * fill.length)]} />}
    </svg>
  );
}

/** Одно число рядом с именем: «3/8» — сколько сделано, «3/4» — сколько раз за неделю; у остальных — серия. */
function Extra({ h, day }: { h: Habit; day: Day }) {
  const { today } = useDeskContext();
  const [n, of] = amountOf(h, day);
  if (h.goal) return <span className="habit-n num">{`${n}/${of}`}</span>;
  if ('times' in h.often) return <span className="habit-n num">{`${h.done.length}/${h.often.times}`}</span>;
  // Серия — о сегодняшнем дне: на прошлой странице она бы путала.
  return day === today && hasRun(h) ? <Run n={h.run.now} /> : null;
}

/** Сколько раз подряд. */
export const Run = ({ n }: { n: number }) => (
  <span className="habit-n run num">
    <Icon name="flame" size={14} stroke={2} />
    {n}
  </span>
);

export function HabitStrip({ day }: { day: Day }) {
  const desk = useDeskContext();
  const week = monday(day);
  const all = useHabits(week, add(week, 6));
  const row = useRef<HTMLDivElement>(null);
  const { ink } = desk.filter;
  const list = (forHabits(desk.filter) && all?.filter((h) => due(h, day) && (!ink || h.ink === ink))) || [];
  const n = list.length;
  // На телефоне привычки в одну линейку: видно с первой неотмеченной.
  useLayoutEffect(() => {
    const el = row.current;
    const next = el?.querySelector<HTMLElement>('.habit:not(.on)');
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
          const said = [h.goal && amountText(...amountOf(h, day), h.goal.unit), runText(h)].filter(Boolean).join('. ');
          return (
            <button
              key={h.id}
              type="button"
              className={`habit ${h.ink}${on ? ' on' : ''}`}
              aria-pressed={h.goal ? undefined : on}
              aria-label={[`${h.text}, ${dayMonth(day)}`, said].filter(Boolean).join('. ')}
              title={[said, h.goal && 'Правой кнопкой — другое число'].filter(Boolean).join('\n') || undefined}
              onClick={() => void desk.tapHabit(h, day)}
              onContextMenu={(e) => {
                e.preventDefault();
                desk.openSheet(h.goal ? { type: 'count', id: h.id, day } : { type: 'habit', id: h.id });
              }}
            >
              <Box on={on} part={partOf(h, day)} seed={`${h.id}@${day}`} />
              <span className="t">{h.text}</span>
              <Extra h={h} day={day} />
            </button>
          );
        })}
      </div>
    </section>
  );
}
