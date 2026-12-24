// Маленький календарь: выбрать день, видя, где сколько дел.
import { useState } from 'react';
import { useDays } from '../book';
import { MONTH_NAMES, SHORT, WEEKDAYS, add, dayMonth, daysIn, make, monday, near, parts, plural, stepMonth, weekday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { Icon } from '../ui';

/** Дни сетки месяца — целыми неделями. */
export function gridOf(y: number, m: number): Day[] {
  const first = make(y, m, 1);
  const count = Math.ceil((weekday(first) + daysIn(y, m)) / 7) * 7;
  return Array.from({ length: count }, (_, i) => add(monday(first), i));
}

export function MiniMonth({ value, until, onPick }: { value: Day | null; until?: Day | null; onPick: (d: Day) => void }) {
  const { today } = useDeskContext();
  const [ym, setYm] = useState(() => parts(value ?? today));
  const { y, m } = ym;
  const grid = gridOf(y, m);
  const sums = useDays(grid[0], grid[grid.length - 1]);
  const step = (n: number) => setYm({ ...stepMonth(ym, n), d: 1 });
  return (
    <div className="mini">
      <div className="mini-head">
        <button type="button" className="icon-btn" aria-label="Предыдущий месяц" onClick={() => step(-1)}>
          <Icon name="left" stroke={2} />
        </button>
        <span className="num" aria-live="polite">
          {MONTH_NAMES[m - 1]} {y}
        </span>
        <button type="button" className="icon-btn" aria-label="Следующий месяц" onClick={() => step(1)}>
          <Icon name="right" stroke={2} />
        </button>
      </div>
      <div className="mini-grid">
        {SHORT.map((w) => (
          <span key={w} className="small muted" aria-hidden="true">
            {w}
          </span>
        ))}
        {grid.map((d) => {
          const s = sums.get(d);
          const left = s?.dots.filter((x) => !x.done).length ?? 0;
          const on = d === value || d === until;
          const inside = !!(value && until && value < d && d < until);
          const cls = ['md', parts(d).m !== m && 'other', (s?.off ?? weekday(d) > 4) && 'off', d === today && 'today', on && 'on', inside && 'inside'].filter(Boolean).join(' ');
          return (
            <button key={d} type="button" className={cls} aria-label={`${dayMonth(d)}, ${WEEKDAYS[weekday(d)]}: ${left} ${plural(left, 'дело', 'дела', 'дел')}`} aria-pressed={on} onClick={() => onPick(d)}>
              <span className="num">{parts(d).d}</span>
              <span className="load" aria-hidden="true">
                {Array.from({ length: Math.min(left, 4) }, (_, i) => (
                  <i key={i} />
                ))}
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
}

/** Готовые сроки: сегодня, завтра, ближайшая суббота, понедельник, через неделю. */
function presets(today: Day): [Day, string][] {
  const next = (w: number) => add(today, (w - weekday(today) + 7) % 7 || 7);
  const list: [Day, string][] = [
    [today, 'Сегодня'],
    [add(today, 1), 'Завтра'],
    [next(5), 'В субботу'],
    [next(0), 'В понедельник'],
    [add(today, 7), 'Через неделю'],
  ];
  return list.filter(([d], i) => list.findIndex(([x]) => x === d) === i);
}

/** Готовые сроки и календарь: под числом видно, сколько дел уже стоит. */
export function DayChoice({ value, onPick, noDate = true }: { value: Day | null | undefined; onPick: (d: Day | null) => void; noDate?: boolean }) {
  const { today } = useDeskContext();
  return (
    <div className="choice">
      <div className="chips">
        {presets(today).map(([d, l]) => (
          <button key={d} type="button" className={`chip${d === value ? ' sel' : ''}`} aria-pressed={d === value} onClick={() => onPick(d)}>
            {l}
          </button>
        ))}
        {noDate && (
          <button type="button" className={`chip${value === null ? ' sel' : ''}`} aria-pressed={value === null} onClick={() => onPick(null)}>
            Без даты
          </button>
        )}
      </div>
      <MiniMonth value={value ?? null} onPick={onPick} />
    </div>
  );
}

/** «четверг, сегодня» */
export const dayWords = (d: Day, today: Day) => [WEEKDAYS[weekday(d)], near(d, today)].filter(Boolean).join(', ');
