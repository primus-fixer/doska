// Сколько сделано за день: «3 из 8 стаканов». Точное число — когда нажатий мало или день прошёл.
import { useState } from 'react';
import type { Habit } from '../api';
import * as book from '../book';
import { WEEKDAYS, dayMonth, near, weekday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { amountOf } from '../habits';
import { Icon } from '../ui';
import { Sheet } from './Sheet';

const MOST = 1_000_000;

/** Минус, число и плюс; число можно и напечатать. Всё, что меняли здесь, возвращается одним «Вернуть». */
export function Counter({ habit: h, day }: { habit: Habit; day: Day }) {
  const desk = useDeskContext();
  const [key] = useState(() => `count-${h.id}-${day}-${Date.now()}`);
  const [typed, setTyped] = useState<string | null>(null);
  const [n, of] = amountOf(h, day);
  const { step, unit } = h.goal!;
  const set = (v: number) => {
    setTyped(null);
    if (v !== n) void desk.markHabit(h, day, { n: Math.max(0, Math.min(MOST, v)) }, key);
  };
  return (
    <div className={`counter ${h.ink}`}>
      <div className="counter-row">
        <button type="button" className="round-btn" aria-label={`Меньше на ${step}`} disabled={!n} onClick={() => set(n - step)}>
          <Icon name="minus" size={24} stroke={2} />
        </button>
        <label className="counter-n">
          <input
            className="num"
            inputMode="numeric"
            enterKeyHint="done"
            aria-label={`${h.text}: сколько сделано`}
            value={typed ?? n}
            onFocus={(e) => e.target.select()}
            onChange={(e) => setTyped(e.target.value.replace(/\D/g, '').slice(0, 7))}
            onBlur={() => typed !== null && set(Number(typed))}
            onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
          />
          <span className="small">
            из {of} {unit}
          </span>
        </label>
        <button type="button" className="round-btn" aria-label={`Больше на ${step}`} onClick={() => set(n + step)}>
          <Icon name="plus" size={24} stroke={2} />
        </button>
      </div>
      <div className="chips">
        <button type="button" className={`chip${n ? '' : ' sel'}`} aria-pressed={!n} onClick={() => set(0)}>
          Ничего
        </button>
        <button type="button" className={`chip${n === of ? ' sel' : ''}`} aria-pressed={n === of} onClick={() => set(of)}>
          Всё: {of}
        </button>
      </div>
    </div>
  );
}

export function CountSheet({ id, day }: { id: string; day: Day }) {
  const desk = useDeskContext();
  const h = book.useHabits(day, day)?.find((x) => x.id === id) ?? book.findHabit(id);
  if (!h?.goal) return null;
  return (
    <Sheet title={h.text} className="count" onClose={desk.closeSheet}>
      <p className="muted">{[dayMonth(day, desk.today), WEEKDAYS[weekday(day)], near(day, desk.today)].filter(Boolean).join(', ')}</p>
      <Counter habit={h} day={day} />
      <div className="sheet-actions sec-actions">
        <button type="button" className="btn primary" onClick={desk.closeSheet}>
          Готово
        </button>
        <button type="button" className="link-btn" onClick={() => desk.openSheet({ type: 'habit', id })}>
          Открыть привычку
        </button>
      </div>
    </Sheet>
  );
}
