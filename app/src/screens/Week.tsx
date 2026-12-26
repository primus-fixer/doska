// «Неделя». На компьютере — разворот: слева понедельник — среда, справа четверг — воскресенье. Дата стоит на полях, ряды
// левого и правого листа вровень, суббота и воскресенье делят последний ряд, событие на несколько дней — лента по краю.
// На телефоне — полоса дней и список: событие подписано под датой, а по краю идёт цветная кромка.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import type { Line, Page } from '../api';
import { linesOf, usePages } from '../book';
import { SHORT, WEEKDAYS, add, dayMonth, monday, parts, plural, range, weekday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { FilterButton, FilterStrip } from '../page/Filter';
import { dayWords } from '../page/MiniMonth';
import { Rows } from '../page/Rows';
import { Icon } from '../ui';
import { PrintButton, StatsButton, doneOf } from './Day';

/** Высота строки на развороте: здесь работают мышью. */
const STEP = 28;

/** Сегодняшнее число обведено от руки; в «Минимализме» вместо этого плашка. */
export const Halo = () => (
  <svg className="halo" viewBox="0 0 44 36" aria-hidden="true" preserveAspectRatio="none">
    <path d="M24 3.5C12 2.2 3.4 8.6 3.6 18.4c.2 9 8.8 14.4 19.4 14.2 11.4-.2 18-7 17.4-15.8C39.8 8.4 31 2.9 19.6 4.4" />
  </svg>
);

/** Сколько строк нужно дню; события на несколько дней идут лентой и строк не занимают. */
const needs = (p: Page | undefined) => (p ? p.top.length + p.rest.length : 0);

/** Высота рядов в строках: каждому дню — его дела и чистая строка, лишнее место — самым низким рядам. Дел больше, чем
 * помещается, — разворот прокручивается. */
export function share(total: number, needs: number[]): number[] {
  const n = needs.map((x) => Math.max(x + 1, 2));
  const out = [Math.max(n[0], n[3], 3), Math.max(n[1], n[4], 3), Math.max(n[2], n[5] + n[6])];
  for (let extra = total - out[0] - out[1] - out[2]; extra > 0; extra--) out[out.indexOf(Math.min(...out))]++;
  let [sat, sun] = [n[5], n[6]];
  while (sat + sun < out[2]) {
    if (sat - n[5] <= sun - n[6]) sat++;
    else sun++;
  }
  return [out[0], out[1], out[2], out[0], out[1], sat, sun];
}

type Long = { line: Line; lane: number; from: Day; to: Day };
/** События на несколько дней: у каждого своя дорожка. */
export function ribbonsOf(pages: (Page | undefined)[]): Long[] {
  const all = new Map<string, Line>();
  for (const p of pages) for (const l of p?.spans ?? []) all.set(l.id, l);
  const lanes: Day[] = [];
  return [...all.values()]
    .sort((a, b) => (a.day! < b.day! ? -1 : a.day! > b.day! ? 1 : a.id < b.id ? -1 : 1))
    .map((line) => {
      let lane = lanes.findIndex((end) => end < line.day!);
      if (lane < 0) lane = lanes.length;
      lanes[lane] = line.until!;
      return { line, lane, from: line.day!, to: line.until! };
    });
}
export const covers = (r: Long, day: Day) => r.from <= day && day <= r.to;

/** Сколько дел недели сделано и сколько их всего. */
const doneIn = (week: Day, pages: (Page | undefined)[]) => pages.map((p, i) => doneOf(add(week, i), p)).reduce((a, b) => [a[0] + b[0], a[1] + b[1]], [0, 0]);

function WeekHead({ pages }: { pages: (Page | undefined)[] }) {
  const desk = useDeskContext();
  const { week, wide, today } = desk;
  const all = doneIn(week, pages);
  return (
    <header className="datehead plainhead">
      <h1 className="date range num">{range(week, add(week, 6), !wide)}</h1>
      <div className="datebtns">
        {/* На телефоне здесь фильтр, а итоги — строкой в конце недели и в «Ещё». */}
        {wide ? <StatsButton term="week" day={week} text={all[1] > 0 ? `Сделано ${all[0]} из ${all[1]}` : undefined} /> : <FilterButton />}
        {week !== monday(today) && (
          <button type="button" className="btn small" onClick={() => desk.setWeek(monday(today))}>
            {wide ? 'Эта неделя' : 'Сейчас'}
          </button>
        )}
        {wide && <PrintButton what="week" />}
        <button type="button" className="icon-btn" data-flip="-7" aria-label="Предыдущая неделя" onClick={() => desk.page(-1)}>
          <Icon name="left" size={24} stroke={2} />
        </button>
        <button type="button" className="icon-btn" data-flip="7" aria-label="Следующая неделя" onClick={() => desk.page(1)}>
          <Icon name="right" size={24} stroke={2} />
        </button>
        {!wide && <PrintButton what="week" />}
      </div>
    </header>
  );
}

type Props = { days: Day[]; pages: (Page | undefined)[]; hidden: number };

function WeekSpread({ days, pages, hidden }: Props) {
  const desk = useDeskContext();
  const { today } = desk;
  const box = useRef<HTMLDivElement>(null);
  const [fit, setFit] = useState(22);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const f = () => setFit(Math.floor(el.clientHeight / STEP));
    f();
    const ro = new ResizeObserver(f);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const n = share(fit, pages.map(needs));
  const ribbons = ribbonsOf(pages);
  // Длинное дело занимает вторую строку, если в его дне есть место: тогда текст виден целиком.
  useLayoutEffect(() => {
    box.current?.querySelectorAll('.wcell').forEach((el, i) => {
      let free = n[i] - needs(pages[i]) - 1;
      for (const row of el.querySelectorAll('.entry:not(.gone)')) {
        row.classList.remove('long');
        const t = row.querySelector('.t');
        if (free > 0 && t && t.scrollWidth > t.clientWidth + 1) {
          row.classList.add('long');
          free--;
        }
      }
    });
  });

  const cell = (i: number) => {
    const day = days[i];
    const page = pages[i];
    const mine = ribbons.filter((r) => covers(r, day));
    const [done, all] = doneOf(day, page);
    const cls = ['wcell', day === today && 'today', (page?.off ?? i > 4) && 'off'].filter(Boolean).join(' ');
    return (
      <section key={day} className={cls} style={{ height: n[i] * STEP, '--ribbons': mine.length ? 1 + Math.max(...mine.map((r) => r.lane)) : 0 } as CSSProperties}>
        <button type="button" className="wdate" aria-label={`Открыть ${dayMonth(day)}, ${WEEKDAYS[i]}`} title="Открыть страницу дня" onClick={() => desk.openDay(day)}>
          <span className="wn num">
            {parts(day).d}
            {day === today && <Halo />}
          </span>
          <span className="ww">{SHORT[i]}</span>
          {all > 0 && (
            <span className="wc num">
              {done}/{all}
            </span>
          )}
        </button>
        <Rows day={day} compact area="week" spans={false} />
      </section>
    );
  };
  // Лента одна на все дни листа, поэтому подпись помещается целиком.
  const leaf = (side: number[]) => (
    <div className="wcol">
      {side.map(cell)}
      {ribbons.map((r) => {
        const mine = side.filter((i) => covers(r, days[i]));
        if (!mine.length) return null;
        const top = side.filter((i) => i < mine[0]).reduce((s, i) => s + n[i], 0) * STEP;
        const tall = mine.reduce((s, i) => s + n[i], 0) * STEP;
        const a = r.from === days[mine[0]];
        const z = r.to === days[mine[mine.length - 1]];
        const { line } = r;
        return (
          <button
            key={line.id}
            type="button"
            data-id={line.id}
            className={`ribbon ${line.ink}${a ? ' a' : ''}${z ? ' z' : ''}`}
            style={{ '--lane': r.lane, top: top + (a ? 6 : 0), height: tall - (a ? 6 : 0) - (z ? 6 : 0) } as CSSProperties}
            aria-label={`${line.text}, по ${dayMonth(r.to)}`}
            title={`${line.text}, ${range(r.from, r.to)}`}
            onClick={() => desk.openSheet({ type: 'card', id: line.id })}
          >
            <span>{line.text}</span>
          </button>
        );
      })}
    </div>
  );
  return (
    <div className="page weekpage">
      <WeekHead pages={pages} />
      <FilterStrip hidden={hidden} />
      <div className="weekgrid" ref={box}>
        {leaf([0, 1, 2])}
        {leaf([3, 4, 5, 6])}
      </div>
    </div>
  );
}

function WeekList({ days, pages, hidden }: Props) {
  const desk = useDeskContext();
  const { today, week, here } = desk;
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<Day>(days.includes(today) ? today : days[0]);
  here.current = at;
  const ready = pages.every(Boolean);
  const show = (d: Day, smooth?: boolean) => {
    const el = box.current?.querySelector<HTMLElement>(`[data-day="${d}"]`);
    if (el) box.current?.scrollTo({ top: el.offsetTop, behavior: smooth && !window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'smooth' : 'auto' });
  };
  useEffect(() => {
    const d = days.includes(today) ? today : days[0];
    setAt(d);
    if (ready) show(d);
    // Подъезжаем к сегодняшнему дню, когда неделю открыли, а не при каждой правке.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [week, ready]);
  const ribbons = ribbonsOf(pages);
  const over = desk.drag?.over;
  const sum = doneIn(week, pages);
  return (
    <div className="page weekpage">
      <WeekHead pages={pages} />
      <FilterStrip hidden={hidden} />
      <div className="wstrip" data-pager role="group" aria-label="Дни недели">
        {days.map((d, i) => {
          const list = linesOf(pages[i]).filter((l) => !l.moved && l.kind !== 'note' && !l.until);
          const dots = [...list.filter((l) => !l.state), ...list.filter((l) => l.state)].slice(0, 5);
          const cls = ['wtab', d === at && 'on', (pages[i]?.off ?? i > 4) && 'off', over?.end && over.day === d && 'hit'].filter(Boolean).join(' ');
          return (
            <button
              key={d}
              type="button"
              data-drop={d}
              className={cls}
              aria-label={`${dayMonth(d)}, ${WEEKDAYS[i]}: ${list.length} ${plural(list.length, 'дело', 'дела', 'дел')}`}
              onClick={() => {
                setAt(d);
                show(d, true);
              }}
            >
              <span className="ww">{SHORT[i]}</span>
              <span className="wn num">
                {parts(d).d}
                {d === today && <Halo />}
              </span>
              <span className="dots">
                {dots.map((l) => (
                  <i key={l.id} className={`${l.ink}${l.state ? ' is-done' : ''}`} />
                ))}
              </span>
            </button>
          );
        })}
      </div>
      <div
        className="weekbody"
        ref={box}
        onScroll={(e) => {
          const top = e.currentTarget.scrollTop + 12;
          const now = [...e.currentTarget.querySelectorAll<HTMLElement>('[data-day]')].filter((x) => x.offsetTop <= top).pop()?.dataset.day;
          if (now && now !== at && now !== 'someday') setAt(now);
        }}
      >
        {days.map((day, i) => {
          const page = pages[i];
          const [done, all] = doneOf(day, page);
          const mine = ribbons.filter((r) => covers(r, day));
          const cls = ['wsec', day === today && 'today', (page?.off ?? weekday(day) > 4) && 'off'].filter(Boolean).join(' ');
          return (
            <section key={day} data-day={day} className={cls}>
              <button type="button" className="wdh" onClick={() => desk.openDay(day)}>
                <span className="wn num">{parts(day).d}</span>
                <span className="ww">{dayWords(day, today)}</span>
                <span className="wc num">{all ? `${done} из ${all}` : ''}</span>
                <Icon name="right" size={18} stroke={2} />
                {mine.map(({ line }) => (
                  <span key={line.id} className={`wev ${line.ink}`}>
                    {line.text}
                  </span>
                ))}
              </button>
              <Rows day={day} compact area="week" spans={false} fold={day < today} />
              {mine.map((r) => (
                <i key={r.line.id} aria-hidden="true" className={`edge ${r.line.ink}${r.from === day ? ' a' : ''}${r.to === day ? ' z' : ''}`} style={{ '--lane': r.lane } as CSSProperties} />
              ))}
            </section>
          );
        })}
        {/* Неделя кончилась — её итоги. */}
        {sum[1] > 0 && week <= today && (
          <button type="button" className="wsum" onClick={() => desk.openStats('week', week)}>
            <Icon name="stats" size={20} stroke={2} />
            <span className="ww">Итоги недели</span>
            <span className="wc num">
              {sum[0]} из {sum[1]}
            </span>
            <Icon name="right" size={18} stroke={2} />
          </button>
        )}
        <section className="wsec" data-day="someday">
          <div className="wdh">
            <span className="wn" />
            <span className="ww">без дня</span>
          </div>
          <Rows day={null} compact area="week" />
        </section>
      </div>
    </div>
  );
}

export default function WeekScreen() {
  const { week, wide, show, hidden } = useDeskContext();
  const days = week ? Array.from({ length: 7 }, (_, i) => add(week, i)) : [];
  const full = usePages(days);
  if (!week) return null;
  const props = { days, pages: full.map(show), hidden: hidden(full) };
  return wide ? <WeekSpread {...props} /> : <WeekList {...props} />;
}
