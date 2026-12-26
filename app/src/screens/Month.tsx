// «Месяц»: сетка с выходными и праздниками. На компьютере в клетке — столько строк, сколько помещается: события на
// несколько дней сплошной полосой, потом главное; нажали на день — открылась страница. На телефоне в клетке точки, дела
// дня — под сеткой.
import { useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { linesOf, usePages } from '../book';
import type { Line } from '../api';
import { MONTH_NAMES, SHORT, dayMonth, diff, make, parts, plural, weekday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { FilterButton, FilterStrip } from '../page/Filter';
import { dayWords, gridOf } from '../page/MiniMonth';
import { Rows } from '../page/Rows';
import { Icon, Seg } from '../ui';
import { StatsButton } from './Day';
import Habits from './Habits';
import { Halo, covers, ribbonsOf } from './Week';

/** Высота строки в клетке вместе с промежутком и место над строками: поля и число. */
const ROW = 26;
const HEAD = 38;

function MonthHead() {
  const desk = useDeskContext();
  const { month, today, wide } = desk;
  const { y, m } = month;
  const now = parts(today);
  const back = (y !== now.y || m !== now.m) && (
    <button type="button" className="btn small" onClick={() => desk.setMonth({ y: now.y, m: now.m })}>
      {wide ? 'Этот месяц' : 'Сейчас'}
    </button>
  );
  return (
    <header className="datehead plainhead months">
      <h1 className="date range num">
        {MONTH_NAMES[m - 1]} {y}
      </h1>
      <div className="datebtns">
        {wide && back}
        <StatsButton term="month" day={make(y, m, 1)} />
        <button type="button" className="icon-btn" aria-label="Предыдущий месяц" onClick={() => desk.page(-1)}>
          <Icon name="left" size={24} stroke={2} />
        </button>
        <button type="button" className="icon-btn" aria-label="Следующий месяц" onClick={() => desk.page(1)}>
          <Icon name="right" size={24} stroke={2} />
        </button>
      </div>
      <Seg
        small
        label="Что показать"
        value={desk.grid}
        options={[
          ['lines', 'Дела'],
          ['habits', 'Привычки'],
        ]}
        onChange={desk.setGrid}
      />
      {!wide && (
        <div className="monthtools">
          {back}
          <FilterButton />
        </div>
      )}
    </header>
  );
}

export default function MonthScreen() {
  const { month, grid } = useDeskContext();
  if (!month.y) return null;
  return (
    <div className="page monthpage">
      <MonthHead />
      {grid === 'habits' ? <Habits y={month.y} m={month.m} key={`${month.y}-${month.m}`} /> : <MonthLines />}
    </div>
  );
}

function MonthLines() {
  const desk = useDeskContext();
  const { month, today, wide } = desk;
  const { y, m } = month;
  const grid = gridOf(y, m);
  const full = usePages(grid);
  const pages = full.map(desk.show);
  const box = useRef<HTMLDivElement>(null);
  const [fit, setFit] = useState(3);
  useLayoutEffect(() => {
    const day = box.current?.querySelector('.mday');
    if (!wide || !day) return;
    const f = () => setFit(Math.max(1, Math.floor((day.clientHeight - HEAD) / ROW)));
    f();
    const ro = new ResizeObserver(f);
    ro.observe(day);
    return () => ro.disconnect();
  }, [wide, grid.length]);
  // У события на несколько дней в каждой неделе своя дорожка: полоса не прыгает между клетками.
  const weeks = Array.from({ length: grid.length / 7 }, (_, i) => ribbonsOf(pages.slice(i * 7, i * 7 + 7)));
  const first = make(y, m, 1);
  const picked = desk.picked.startsWith(first.slice(0, 8)) ? desk.picked : first;

  const cell = (d: Day, i: number) => {
    const page = pages[i];
    const list = linesOf(page).filter((l) => !l.moved && l.kind !== 'note');
    const plain = list.filter((l) => !l.until).sort((a, b) => Number(!a.top) - Number(!b.top));
    const mine = weeks[Math.floor(i / 7)].filter((r) => covers(r, d));
    const lanes = mine.length ? 1 + Math.max(...mine.map((r) => r.lane)) : 0;
    // Дорожка пуста, а ниже есть полоса — место остаётся.
    const rows: (Line | null)[] = [...Array.from({ length: lanes }, (_, n) => mine.find((r) => r.lane === n)?.line ?? null), ...plain];
    const shown = rows.length > fit ? rows.slice(0, fit - 1) : rows;
    const more = rows.length > fit ? rows.slice(fit - 1).filter(Boolean).length : 0;
    // Сделанное — после несделанного: по точкам видно, сколько осталось.
    const dots = [...list.filter((l) => !l.state), ...list.filter((l) => l.state)].slice(0, 4);
    const cls = ['mday', parts(d).m !== m && 'other', (page?.off ?? weekday(d) > 4) && 'off', d === today && 'today', !wide && d === picked && 'on'].filter(Boolean).join(' ');
    const bar = (l: Line) => (l.until ? ` bar${l.day === d ? ' a' : ''}${l.until === d ? ' z' : ''}` : '');
    const words = `${dayMonth(d)}: ${list.length} ${plural(list.length, 'строка', 'строки', 'строк')}${page?.short ? ', рабочий день короче на час' : ''}`;
    return (
      <button key={d} type="button" className={cls} aria-label={words} aria-pressed={wide ? undefined : d === picked} onClick={() => (wide ? desk.openDay(d) : desk.setPicked(d))}>
        <span className="num">
          {parts(d).d}
          {d === today && <Halo />}
        </span>
        {wide ? (
          <>
            {shown.map((l, n) =>
              l ? (
                <span key={l.id} className={`mt ${l.ink}${l.state ? ' is-done' : ''}${bar(l)}`}>
                  {!l.until ? (
                    l.text
                  ) : l.day === d || weekday(d) === 0 ? (
                    <span className="lbl" style={{ '--n': Math.min(diff(d, l.until), 6 - weekday(d)) + 1 } as CSSProperties}>
                      {l.text}
                    </span>
                  ) : (
                    ''
                  )}
                </span>
              ) : (
                <span key={n} className="mt gap" />
              ),
            )}
            {more > 0 && <span className="more">ещё {more}</span>}
          </>
        ) : (
          <span className="dots">
            {dots.map((l) => (
              <i key={l.id} className={`${l.ink}${l.state ? ' is-done' : ''}`} />
            ))}
          </span>
        )}
      </button>
    );
  };

  return (
    <>
      <FilterStrip hidden={desk.hidden(full.filter((_, i) => parts(grid[i]).m === m))} />
      <div className="mgrid" data-pager ref={box}>
        {SHORT.map((w) => (
          <span key={w} className="mw" aria-hidden="true">
            {w}
          </span>
        ))}
        {grid.map(cell)}
      </div>
      {!wide && (
        <div className="weekbody below" key={picked}>
          <section className="wsec">
            <button type="button" className="wdh" onClick={() => desk.openDay(picked)}>
              <span className="wn num">{parts(picked).d}</span>
              <span className="ww">{dayWords(picked, today)}</span>
              <span className="wc" />
              <Icon name="right" size={18} stroke={2} />
            </button>
            <Rows day={picked} compact area="week" />
          </section>
        </div>
      )}
    </>
  );
}
