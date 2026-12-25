// Привычка: имя, когда она нужна, напоминание и её календарь — здесь отмечают и пропущенный день.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { api, type Goal, type Habit, type NewHabit, type Often } from '../api';
import * as book from '../book';
import { MONTH_NAMES, SHORT, WEEKDAYS, add, dayMonth, daysIn, make, parts, plural, stepMonth, weekday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { EVERY, STEPS, amountOf, amountText, isDone, partOf, runText, stepFor, sumText, wanted } from '../habits';
import { gridOf } from '../page/MiniMonth';
import { Icon, Seg } from '../ui';
import { Counter } from './Count';
import { Sheet } from './Sheet';

type How = 'every' | 'days' | 'times';
const HOW: [How, string][] = [
  ['every', 'Каждый день'],
  ['days', 'По дням недели'],
  ['times', 'В любые дни'],
];
const howOf = (o: Often): How => ('times' in o ? 'times' : o.days.length === 7 ? 'every' : 'days');

export function HabitSheet({ id: given, text = '' }: { id: string | null; text?: string }) {
  const desk = useDeskContext();
  const { today } = desk;
  const [id] = useState(() => given ?? book.newId());
  const was = given ? book.findHabit(given) : undefined;
  const [h, setH] = useState<NewHabit>(() => (was ? { text: was.text, ink: was.ink, often: was.often, remind: was.remind, goal: was.goal } : { text, ink: 'own', often: { days: EVERY }, remind: null, goal: null }));
  const [how, setHow] = useState<How>(howOf(h.often));
  const [session] = useState(() => `habit-${id}-${Date.now()}`);
  const field = useRef<HTMLTextAreaElement>(null);
  const list = book.useHabits(today, today);
  const place = list?.findIndex((x) => x.id === id) ?? -1;
  const live = given ? (book.findHabit(given) ?? was) : undefined;

  useLayoutEffect(() => {
    const el = field.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight}px`;
  }, [h.text]);
  // Новую сразу называют; у готовой клавиатура не выскакивает.
  useEffect(() => {
    if (!given) field.current?.focus();
  }, [given]);

  const save = (next: NewHabit) => {
    if (given && next.text.trim()) void desk.run(() => api.habitSave(id, next, session));
  };
  const put = (p: Partial<NewHabit>) => {
    const next = { ...h, ...p };
    setH(next);
    save(next);
  };
  const close = () => {
    if (given) {
      if (h.text.trim() && h.text.trim() !== live?.text) save(h);
    } else if (h.text.trim()) void desk.act('Привычка добавлена', () => api.habitSave(id, h, session));
    desk.closeSheet();
  };
  const choose = (k: How) => {
    setHow(k);
    put({ often: k === 'every' ? { days: EVERY } : k === 'days' ? { days: [1, 3, 5] } : { times: 3 } });
  };
  const toggle = (n: number) => {
    if (!('days' in h.often)) return;
    const { days } = h.often;
    const next = days.includes(n) ? days.filter((x) => x !== n) : [...days, n].sort((a, b) => a - b);
    if (next.length) put({ often: { days: next } });
  };
  const times = 'times' in h.often ? h.often.times : 0;
  const act = (text: string, f: () => ReturnType<typeof api.habitRemove>) => {
    desk.closeSheet();
    void desk.act(text, f);
  };

  return (
    <Sheet title={given ? 'Привычка' : 'Новая привычка'} className="card" onClose={close}>
      <div className={`card-text habit-text ${h.ink}`}>
        <textarea
          ref={field}
          rows={1}
          className="hand"
          placeholder="Что делать"
          aria-label="Привычка"
          value={h.text}
          onChange={(e) => setH({ ...h, text: e.target.value.replace(/\n/g, ' ') })}
          onBlur={() => live && h.text.trim() !== live.text && save(h)}
          onKeyDown={(e) => {
            if (e.key !== 'Enter' || e.nativeEvent.isComposing) return;
            e.preventDefault();
            close();
          }}
        />
      </div>
      {live && <HabitMonth habit={live} />}
      <div className="field">
        <span>Когда</span>
        <div className="chips" role="group" aria-label="Когда">
          {HOW.map(([k, label]) => (
            <button key={k} type="button" className={`chip${how === k ? ' sel' : ''}`} aria-pressed={how === k} onClick={() => how !== k && choose(k)}>
              {label}
            </button>
          ))}
        </div>
        {how === 'days' && 'days' in h.often && (
          <div className="repeat bare">
            <div className="weekdays">
              {SHORT.map((label, i) => {
                const on = 'days' in h.often && h.often.days.includes(i + 1);
                return (
                  <button key={label} type="button" className={`chip${on ? ' sel' : ''}`} aria-pressed={on} aria-label={WEEKDAYS[i]} onClick={() => toggle(i + 1)}>
                    {label}
                  </button>
                );
              })}
            </div>
          </div>
        )}
        {how === 'times' && (
          <div className="every">
            <span className="stepper">
              <button type="button" aria-label="Реже" disabled={times < 2} onClick={() => put({ often: { times: times - 1 } })}>
                <Icon name="minus" size={20} stroke={2} />
              </button>
              <span className="num stepper-n">{times}</span>
              <button type="button" aria-label="Чаще" disabled={times > 5} onClick={() => put({ often: { times: times + 1 } })}>
                <Icon name="plus" size={20} stroke={2} />
              </button>
            </span>
            <span>{plural(times, 'раз', 'раза', 'раз')} в неделю</span>
          </div>
        )}
      </div>
      <GoalField goal={h.goal} onChange={(goal) => put({ goal })} />
      <div className="card-row habit-row">
        <label className="field">
          <span>Напомнить</span>
          <input type="time" value={h.remind ?? ''} onChange={(e) => put({ remind: e.target.value || null })} />
        </label>
        <div className="field">
          <span>Чем писать</span>
          <Seg
            small
            label="Личное или рабочее"
            value={h.ink}
            options={[
              ['own', 'Личное', 'own'],
              ['work', 'Рабочее', 'work'],
            ]}
            onChange={(ink) => put({ ink })}
          />
        </div>
      </div>
      <div className="sheet-actions sec-actions">
        <button type="button" className="btn primary" onClick={close}>
          Готово
        </button>
        {live && (
          <>
            {place >= 0 && list!.length > 1 && (
              <span className="updown">
                <button type="button" className="icon-btn" aria-label="Выше в списке" title="Выше в списке" disabled={place === 0} onClick={() => void desk.run(() => api.habitMove(id, -1))}>
                  <Icon name="up" size={22} stroke={2} />
                </button>
                <button type="button" className="icon-btn" aria-label="Ниже в списке" title="Ниже в списке" disabled={place === list!.length - 1} onClick={() => void desk.run(() => api.habitMove(id, 1))}>
                  <Icon name="down" size={22} stroke={2} />
                </button>
              </span>
            )}
            {live.until ? (
              <button type="button" className="link-btn" onClick={() => act('Привычка снова идёт', () => api.habitEnd(id, null))}>
                Возобновить
              </button>
            ) : (
              <button type="button" className="link-btn" title="Останется в прошлых месяцах" onClick={() => act('Привычка закончена, прошлые месяцы остались', () => api.habitEnd(id, isDone(live, today) ? today : add(today, -1)))}>
                Закончить
              </button>
            )}
            <button type="button" className="link-btn warn-text" onClick={() => act('Привычка удалена вместе с отметками', () => api.habitRemove(id))}>
              Удалить
            </button>
          </>
        )}
      </div>
    </Sheet>
  );
}

/** Сколько за день: просто сделать или столько-то стаканов, страниц, минут. */
function GoalField({ goal, onChange }: { goal: Goal | null; onChange: (g: Goal | null) => void }) {
  const [n, setN] = useState(goal ? String(goal.n) : '');
  const [unit, setUnit] = useState(goal?.unit ?? '');
  const field = useRef<HTMLInputElement>(null);
  const set = (p: Partial<Goal>) => {
    if (!goal) return;
    const next = { ...goal, ...p };
    // Шаг подбирается сам, пока его не поменяли руками.
    if (p.n && goal.step === stepFor(goal.n)) next.step = stepFor(p.n);
    onChange(next);
  };
  const number = (text: string) => {
    const digits = text.replace(/\D/g, '').slice(0, 6);
    setN(digits);
    if (Number(digits) > 0) set({ n: Number(digits) });
  };
  const at = goal ? STEPS.indexOf(goal.step) : 0;
  const steps = STEPS.filter((s) => !goal || s <= Math.max(1, goal.n));
  return (
    <div className="field">
      <span>Сколько за день</span>
      <div className="chips" role="group" aria-label="Сколько за день">
        <button type="button" className={`chip${goal ? '' : ' sel'}`} aria-pressed={!goal} onClick={() => goal && onChange(null)}>
          Просто сделать
        </button>
        <button
          type="button"
          className={`chip${goal ? ' sel' : ''}`}
          aria-pressed={!!goal}
          onClick={() => {
            if (goal) return;
            const many = Number(n) || 8;
            setN(String(many));
            onChange({ n: many, unit, step: stepFor(many) });
            window.setTimeout(() => field.current?.select());
          }}
        >
          Количество
        </button>
      </div>
      {goal && (
        <>
          <div className="goal-row">
            <input ref={field} className="num" inputMode="numeric" aria-label="Сколько" value={n} onChange={(e) => number(e.target.value)} onBlur={() => setN(String(goal.n))} />
            <input
              className="goal-unit"
              placeholder="стаканов, страниц, минут"
              aria-label="Чего"
              maxLength={24}
              value={unit}
              onChange={(e) => setUnit(e.target.value)}
              onBlur={() => unit.trim() !== goal.unit && set({ unit: unit.trim() })}
            />
          </div>
          {steps.length > 1 && (
            <div className="goal-step">
              <span className="stepper">
                <button type="button" aria-label="Меньше за нажатие" disabled={at < 1} onClick={() => set({ step: STEPS[at - 1] })}>
                  <Icon name="minus" size={20} stroke={2} />
                </button>
                <span className="num stepper-n">{goal.step}</span>
                <button type="button" aria-label="Больше за нажатие" disabled={at >= steps.length - 1} onClick={() => set({ step: STEPS[at + 1] })}>
                  <Icon name="plus" size={20} stroke={2} />
                </button>
              </span>
              <span>за одно нажатие</span>
            </div>
          )}
        </>
      )}
    </div>
  );
}

/** Месяц одной привычки: клетки в размер пальца. */
function HabitMonth({ habit }: { habit: Habit }) {
  const desk = useDeskContext();
  const { today } = desk;
  const [ym, setYm] = useState(() => (desk.tab === 'month' && desk.month.y ? desk.month : { y: parts(today).y, m: parts(today).m }));
  const { y, m } = ym;
  const [a, b] = [make(y, m, 1), make(y, m, daysIn(y, m))];
  const list = book.useHabits(a, b);
  const sums = book.useDays(a, b);
  // Привычка могла начаться позже этого месяца: тогда ядро о ней не говорит, а отметить день можно.
  const h: Habit = list?.find((x) => x.id === habit.id) ?? { ...habit, done: [], counts: [], plan: 0 };
  // Где считают, день сначала выбирают: число — под календарём.
  const [picked, setPicked] = useState(today);
  const there = parts(picked).y === y && parts(picked).m === m;
  const cell = (d: Day) => {
    if (parts(d).m !== m) return <span key={d} />;
    const on = isDone(h, d);
    const no = d > today || !!(h.until && d > h.until);
    const part = partOf(h, d);
    const cls = ['hm', on ? 'on' : part > 0 && 'some', h.goal && d === picked && 'sel', (sums.get(d)?.off ?? weekday(d) > 4) && 'off', d === today && 'today', !wanted(h, d) && 'free'].filter(Boolean).join(' ');
    return (
      <button
        key={d}
        type="button"
        className={cls}
        style={on || !part ? undefined : ({ '--p': `${Math.round(part * 100)}%` } as CSSProperties)}
        disabled={no}
        aria-pressed={h.goal ? d === picked : on}
        aria-label={[dayMonth(d), WEEKDAYS[weekday(d)], h.goal && amountText(...amountOf(h, d), h.goal.unit)].filter(Boolean).join(', ')}
        onClick={() => (h.goal ? setPicked(d) : void desk.tapHabit(h, d))}
      >
        <span className="num">{parts(d).d}</span>
      </button>
    );
  };
  return (
    <div className={`mini hmonth ${h.ink}`}>
      <div className="mini-head">
        <button type="button" className="icon-btn" aria-label="Предыдущий месяц" onClick={() => setYm(stepMonth(ym, -1))}>
          <Icon name="left" stroke={2} />
        </button>
        <span className="num" aria-live="polite">
          {MONTH_NAMES[m - 1]} {y}
          {list && a <= today && <span className="muted"> · {sumText(h)}</span>}
        </span>
        <button type="button" className="icon-btn" aria-label="Следующий месяц" disabled={b >= today} onClick={() => setYm(stepMonth(ym, 1))}>
          <Icon name="right" stroke={2} />
        </button>
      </div>
      <div className="mini-grid">
        {SHORT.map((w) => (
          <span key={w} className="small muted" aria-hidden="true">
            {w}
          </span>
        ))}
        {gridOf(y, m).map(cell)}
      </div>
      {h.goal && there && !(h.until && picked > h.until) && (
        <div className="hm-count">
          <span className="small">{picked === today ? 'Сегодня' : dayMonth(picked)}</span>
          <Counter key={picked} habit={h} day={picked} />
        </div>
      )}
      {runText(habit) && (
        <p className="habit-run">
          <Icon name="flame" size={18} />
          {runText(habit)}
        </p>
      )}
    </div>
  );
}
