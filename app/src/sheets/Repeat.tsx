// Повтор в карточке: вид, а под ним — его дни. Каждое нажатие сразу меняет правило; дни считает ядро.
import { useState } from 'react';
import type { Kind as LineKind } from '../api';
import { SHORT, WEEKDAYS, dayMonth, parts, plural, type Day } from '../dates';
import { KINDS, kindOf, ruleOf, type Kind, type Rule } from '../repeat';
import { Icon, Seg } from '../ui';

const MAX = 99;

type Props = { rule: Rule | null; day: Day; of: LineKind; onPick: (r: Rule | null) => void };

export function RepeatPane({ rule: given, day, of, onPick }: Props) {
  const [rule, setRule] = useState(given);
  const [kind, setKind] = useState<Kind | null>(given && kindOf(given));
  const set = (r: Rule | null) => {
    setRule(r);
    onPick(r);
  };
  const choose = (k: Kind | null) => {
    if (k === kind) return;
    setKind(k);
    set(k && ruleOf(k, day));
  };
  const chip = (label: string, on: boolean, onClick: () => void, name?: string) => (
    <button key={label} type="button" className={`chip${on ? ' sel' : ''}`} aria-pressed={on} aria-label={name} onClick={onClick}>
      {label}
    </button>
  );
  return (
    <div className="repeat" role="group" aria-label="Повтор">
      <div className="chips">
        {chip('Без повтора', !kind, () => choose(null))}
        {KINDS.map(([k, label]) => chip(label, kind === k, () => choose(k)))}
      </div>
      {kind === 'week' && rule?.every === 'week' && (
        <div className="weekdays">{SHORT.map((label, i) => chip(label, rule.days.includes(i + 1), () => set({ every: 'week', days: toggled(rule.days, i + 1) }), WEEKDAYS[i]))}</div>
      )}
      {kind === 'month' && <MonthDays rule={rule} onPick={set} />}
      {kind === 'year' && (
        <p className="small muted">
          Каждый год {dayMonth(day)}
          {parts(day).m === 2 && parts(day).d === 29 ? ', в обычный год — 28 февраля' : ''}. Другая дата — в поле «День».
        </p>
      )}
      {kind === 'days' && (rule?.every === 'days' || rule?.every === 'after') && <Every rule={rule} task={of === 'task'} onPick={set} />}
      {kind === 'workday' && <p className="small muted">По производственному календарю: в праздники и перенесённые выходные дела нет.</p>}
    </div>
  );
}

/** Последний оставшийся день не снимается: повтор убирает «Без повтора». */
const toggled = (list: number[], n: number) => {
  const next = list.includes(n) ? list.filter((x) => x !== n) : [...list, n].sort((a, b) => a - b);
  return next.length ? next : list;
};

function MonthDays({ rule, onPick }: { rule: Rule | null; onPick: (r: Rule) => void }) {
  const last = rule?.every === 'last';
  const days = rule?.every === 'month' ? rule.days : [];
  return (
    <>
      <div className="mini-grid monthdays">
        {Array.from({ length: 31 }, (_, i) => i + 1).map((n) => (
          <button key={n} type="button" className={`md num${days.includes(n) ? ' on' : ''}`} aria-pressed={days.includes(n)} aria-label={`${n}-е число`} onClick={() => onPick({ every: 'month', days: toggled(days, n) })}>
            {n}
          </button>
        ))}
      </div>
      <button type="button" className={`chip${last ? ' sel' : ''}`} aria-pressed={last} onClick={() => onPick({ every: 'last' })}>
        Последний день месяца
      </button>
      {days.some((n) => n > 28) && <p className="small muted">Нет такого числа в месяце — дело встанет на последний день.</p>}
    </>
  );
}

/** Раз в N дней или недель — от даты или после того, как дело сделано. */
function Every({ rule, task, onPick }: { rule: { every: 'days' | 'after'; n: number }; task: boolean; onPick: (r: Rule) => void }) {
  const [unit, setUnit] = useState(rule.n % 7 ? 1 : 7);
  const [typed, setTyped] = useState(String(rule.n / unit));
  const n = Math.round(rule.n / unit);
  const set = (n: number, by = unit, every = rule.every) => {
    setTyped(String(n));
    onPick({ every, n: n * by });
  };
  const step = (by: number, label: string, icon: string) => (
    <button type="button" aria-label={label} disabled={n + by < 1 || n + by > MAX} onClick={() => set(n + by)}>
      <Icon name={icon} size={20} stroke={2} />
    </button>
  );
  return (
    <>
      <div className="every">
        <span>Раз в</span>
        <span className="stepper">
          {step(-1, 'Меньше', 'minus')}
          <input
            className="num"
            type="number"
            inputMode="numeric"
            min={1}
            max={MAX}
            aria-label="Сколько"
            value={typed}
            onChange={(e) => {
              setTyped(e.target.value);
              const n = Number(e.target.value);
              if (Number.isInteger(n) && n >= 1 && n <= MAX) onPick({ every: rule.every, n: n * unit });
            }}
            onBlur={() => setTyped(String(n))}
          />
          {step(1, 'Больше', 'plus')}
        </span>
        <Seg
          small
          label="Дней или недель"
          value={String(unit)}
          options={[
            ['1', plural(n, 'день', 'дня', 'дней')],
            ['7', plural(n, 'неделю', 'недели', 'недель')],
          ]}
          onChange={(u) => {
            setUnit(Number(u));
            set(n, Number(u));
          }}
        />
      </div>
      {(task || rule.every === 'after') && (
        <Seg
          small
          cols
          label="От чего считать"
          value={rule.every}
          options={[
            ['days', 'От даты'],
            ['after', 'После выполнения'],
          ]}
          onChange={(every) => set(n, unit, every)}
        />
      )}
      {rule.every === 'after' && <p className="small muted">Следующий день считается от отметки. Пока дело не сделано, нового нет.</p>}
    </>
  );
}
