// Листы для печати: день и неделя. Размеры — в миллиметрах, всё стоит на линейках: сколько строк займёт текст, сначала
// меряется в стороне, и только потом раскладывается по листам. На бумаге ничего не открыть, поэтому текст виден целиком.
import { createContext, useContext, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import type { Habit, Ink, Line, Page } from '../api';
import { linesOf } from '../book';
import { MONTHS, SHORT, WEEKDAYS, add, brief, clock, diff, parts, range, toTime, weekday, zoneTime, type Day } from '../dates';
import { amountOf, due, isDone, partOf } from '../habits';
import { at, timed } from '../hours';
import { HANDS, LOOKS, PRINT, loadPrefs, lookColours, type Marks } from '../looks';
import { Box } from '../page/Habits';
import { hoursOf, lanes } from '../page/Hours';
import { Picture } from '../page/Photos';
import { strokePath, textLines, type TextLine } from '../page/Strike';
import { covers, ribbonsOf, share } from '../screens/Week';
import { Icon } from '../ui';

export type Size = 'A4' | 'A5';
/** Что показать на листе и каким он будет: `parts` — день по разделам, `plain` — «Минимализм», `mono` — чёрно-белый. */
export type Show = { parts: boolean; hours: boolean; more: boolean; habits: boolean; done: boolean; photos: boolean; plain: boolean; mono: boolean };
/** Оформление листа своё, а не то, что включено на экране. Доска печатается, как бумага. */
const PaperLook = createContext(LOOKS.paper);
export const lookOf = (show: Show) => LOOKS[show.plain ? 'plain' : 'paper'];

/** Короткая и длинная сторона листа. */
export const SHEET: Record<Size, [number, number]> = { A4: [210, 297], A5: [148, 210] };
const PX = 96 / 25.4;
/** Пока идёт сама печать, ничего не меряем: разметка уже бумажная. */
const printing = () => window.matchMedia('print').matches;
const mm = (n: number) => `${Math.round(n * 100) / 100}mm`;

/** Слева место под дырокол. */
type Metrics = { pad: [number, number, number, number]; head: number };
const DAY: Record<Size, Metrics & { step: number; gut: number; mark: number; hours: number; gap: number }> = {
  A4: { pad: [11, 11, 10, 18], head: 21, step: 8, gut: 13.5, mark: 8, hours: 64, gap: 5 },
  A5: { pad: [8, 8, 7, 14], head: 17, step: 7, gut: 11.5, mark: 7, hours: 44, gap: 4 },
};
/** Шаг строки «Недели» — от крупного к мелкому: берётся первый, при котором всё помещается. */
const WEEK: Record<Size, Metrics & { steps: number[]; date: number; habit: number }> = {
  A4: { pad: [9, 9, 8, 15], head: 12, steps: [7, 6.5, 6, 5.5, 5, 4.6], date: 17, habit: 5.8 },
  A5: { pad: [7, 7, 6, 12], head: 9.5, steps: [6, 5.5, 5, 4.6, 4.2], date: 14.6, habit: 4.8 },
};

/** Чёрно-белый лист. Цвет обычный принтер печатает серыми точками: буквы рыхлые и бледные. Поэтому всё чёрное, а линейки
 * легче не цветом, а толщиной. */
const MONO = { ...Object.fromEntries(['ink', 'ink2', 'ink3', 'own', 'work', 'red', 'rule', 'margin', 'edge', 'cell'].map((k) => [`--pp-${k}`, '#000'])), '--pp-hair': 0.32 };

/** Цвета и почерк листа: всегда тёмным по белому. */
function inkOf(step: number, show: Show): CSSProperties {
  const { plain } = show;
  const p = loadPrefs();
  const { page } = lookColours({ ...p, look: plain ? 'plain' : 'paper' }, 'light');
  const hand = plain ? PRINT : HANDS[p.hand];
  const size = Math.min(plain ? step * 0.46 : step * 0.74 * hand.k * Number(p.size), step * 0.86);
  return {
    ...Object.fromEntries(Object.entries(page).map(([k, v]) => [`--pp-${k}`, v])),
    '--ps': mm(step),
    '--pp-size': mm(size),
    '--pp-font': hand.css,
    '--pp-weight': plain ? 400 : (LOOKS.paper.hand?.weight ?? 500),
    // Печатные буквы крупнее рукописных того же размера.
    '--pp-k': plain ? 0.66 : hand.k,
    // Черта между днями: на бумаге — как поле, в «Минимализме» полей нет.
    '--pp-cell': plain ? `color-mix(in srgb, ${page.ink3} 50%, #fff)` : page.margin,
    '--page-mid': hand.mid,
    // Линейка — под буквами, а не через них.
    '--pp-base': mm(step / 2 + (size * (hand.asc - hand.desc)) / 2 + 0.5),
    ...(show.mono ? MONO : {}),
  } as CSSProperties;
}

/** Без цвета рабочее от личного отличает жирная черта слева — если на листе есть и то и другое. */
const twoInks = (show: Show, inks: Ink[]) => show.mono && inks.includes('own') && inks.includes('work');
/** Что значит черта. */
const Key = () => <span className="pp-key">рабочее</span>;
const classOf = (show: Show, both = false) => `pp${show.plain ? ' plain' : ''}${show.mono ? ' mono' : ''}${both ? ' both' : ''}`;

function PageBox({ size, wide, pad, step, show, both, children }: { size: Size; wide: boolean; pad: Metrics['pad']; step: number; show: Show; both: boolean; children: ReactNode }) {
  const [a, b] = SHEET[size];
  return (
    <div className={classOf(show, both)} style={{ ...inkOf(step, show), width: mm(wide ? b : a), '--tall': mm(wide ? a : b), padding: pad.map(mm).join(' ') } as CSSProperties}>
      {children}
    </div>
  );
}

/** Линейки: `n` штук через шаг. В «Минимализме» их нет. */
const Rules = ({ n, from = 0 }: { n: number; from?: number }) =>
  useContext(PaperLook).hand && (
    <div className="pp-rules" aria-hidden="true" style={{ left: mm(from) }}>
      {Array.from({ length: Math.max(0, n) }, (_, i) => (
        <i key={i} style={{ top: `calc(var(--pp-base) + var(--ps) * ${i})` }} />
      ))}
    </div>
  );
/** Поле — вертикальная черта на бумаге. */
const Margin = ({ at }: { at: number }) => useContext(PaperLook).hand && <i className="pp-margin" style={{ left: mm(at) }} />;
/** Сколько шагов занимает строка: на линейках — целое число. */
const stepsOf = (el: HTMLElement, step: number, show: Show) => (show.plain ? Math.ceil((el.offsetHeight / step) * 100 - 1) / 100 : Math.round(el.offsetHeight / step));

const sum = (list: number[]) => list.reduce((a, b) => a + b, 0);
/** Сколько целых шагов займут строки. */
const whole = (n: number) => Math.ceil(n - 0.01);

/** Черта по сделанному — та же, что на экране. */
function Struck({ id, text }: { id: string; text: string }) {
  const { stroke } = useContext(PaperLook);
  const el = useRef<HTMLSpanElement>(null);
  const [lines, setLines] = useState<TextLine[]>([]);
  useLayoutEffect(() => {
    if (!el.current || printing()) return;
    const next = textLines(el.current);
    setLines((old) => (JSON.stringify(old) === JSON.stringify(next) ? old : next));
  });
  return (
    <>
      <span className="pt" ref={el}>
        {text}
      </span>
      <svg className="pp-strike" aria-hidden="true">
        {lines.map((l, i) => (
          <path key={i} d={strokePath(l, `${id}/${i}`, stroke.wave)} />
        ))}
      </svg>
    </>
  );
}

function Mark({ line }: { line: Pick<Line, 'kind' | 'state' | 'moved'> }) {
  const { marks: m } = useContext(PaperLook);
  const still = line.moved ? m.arrow : line.kind === 'note' ? m.dash : line.kind === 'event' ? m.event : null;
  return (
    <svg className={`pp-mark${still ? ' still' : ''}`} viewBox="0 0 28 28" aria-hidden="true">
      <path d={still ?? m.ring} />
      {!still && line.state === 'done' && <path className="tick" d={m.check} />}
      {!still && line.state === 'dropped' && <path className="tick" d={m.cross} />}
    </svg>
  );
}

function Row({ line, day, show }: { line: Line; day: Day; show: Show }) {
  const struck = !!line.state;
  const span = line.until && line.day ? `${diff(line.day, day) + 1}-й день из ${diff(line.day, line.until) + 1}` : '';
  const { moved, zoned } = line;
  const starts = !line.until || line.day === day;
  // Время по часам другого города на бумаге само не пересчитается — печатаем оба.
  const tail = moved ? (moved.to ? brief(moved.to) : 'когда-нибудь') : [span, zoned && starts && zoneTime(zoned.time, zoned.zone), show.more && line.tags.map((t) => `#${t}`).join(' ')].filter(Boolean).join(' · ');
  const cls = ['pl', line.ink, line.state && 'pl-done', moved && 'pl-gone', line.kind === 'note' && 'pl-n', line.top > 0 && !moved && 'pl-top'].filter(Boolean).join(' ');
  return (
    <div className={cls}>
      <span className="pl-time num">{line.time && starts ? clock(line.time) : line.top > 0 && !moved ? <Icon name="star" size={12} style={{ fill: 'currentColor' }} /> : ''}</span>
      <Mark line={line} />
      <div className="pl-txt">
        {struck ? (
          <Struck id={line.id} text={line.text} />
        ) : (
          <span className="pt">
            <span>{line.text}</span>
          </span>
        )}
      </div>
      <span className="pl-tail num">{tail}</span>
      {show.more && !moved && (
        <>
          {line.subs.map((s) => (
            <div key={s.id} className={`pl-sub${s.done ? ' pl-done' : ''}`}>
              <Mark line={{ kind: 'task', moved: null, state: s.done ? 'done' : null }} />
              <div className="pl-txt">{s.done ? <Struck id={`${line.id}/${s.id}`} text={s.text} /> : <span className="pt">{s.text}</span>}</div>
            </div>
          ))}
          {line.note && <p className="pl-note">{line.note}</p>}
        </>
      )}
      {show.photos && line.photos.length > 0 && (
        <div className="pl-photos">
          {/* Место под снимок известно до того, как он прочитался. */}
          {line.photos.map((p) => (
            <span key={p.id} style={{ aspectRatio: `${p.w} / ${p.h}` }}>
              <Picture photo={p} full />
            </span>
          ))}
        </div>
      )}
    </div>
  );
}

/** Чем день отличается от обычного: праздник среди недели или рабочая суббота. */
const unusual = (day: Day, off: boolean) => (off === weekday(day) > 4 ? '' : off ? 'выходной' : 'рабочий день');

/** Строки, которые печатаются: без сделанного — и без следов уехавшего. */
const listed = (page: Page | undefined, show: Show) => linesOf(page).filter((l) => show.done || (!l.state && !l.moved));

/* ---------- День ---------- */

/** Клетки привычки за день. Где считают — по одной на нажатие: дальше отмечают ручкой; слишком много — одна. */
function Ticks({ h, day, marks }: { h: Habit; day: Day; marks: Marks }) {
  const [n, of] = amountOf(h, day);
  const step = h.goal?.step ?? of;
  const many = Math.ceil(of / step);
  if (many < 2 || many > 12) return <Box on={isDone(h, day)} part={partOf(h, day)} seed={`${h.id}@${day}`} marks={marks} />;
  return (
    <span className="pp-ticks">
      {Array.from({ length: many }, (_, i) => (
        <Box key={i} on={n >= Math.min(of, (i + 1) * step)} seed={`${h.id}@${day}/${i}`} marks={marks} />
      ))}
    </span>
  );
}

/** Раздел внизу листа: заголовок и `n` шагов под ним — строки и чистые линейки. */
function PaperPart({ title, n, gut, line, grid, children }: { title: string; n: number; gut: number; line: boolean; grid: CSSProperties; children: ReactNode }) {
  return (
    <section style={{ width: grid.width }}>
      <span className="pp-title">{title}</span>
      <div className="pp-list" style={{ ...grid, height: `calc(var(--ps) * ${n})` }}>
        <Rules n={n} />
        {line && <Margin at={gut - 1.5} />}
        {children}
      </div>
    </section>
  );
}

/** `note` — что на листе не всё: «только рабочее». */
export function DayPaper({ day, page, habits, size, show, hours, start, note }: { day: Day; page: Page | undefined; habits: Habit[]; size: Size; show: Show; hours?: [number, number]; start: number; note?: string }) {
  const M = DAY[size];
  const [short, long] = SHEET[size];
  const { marks } = lookOf(show);
  const list = listed(page, show);
  const mine = show.habits ? habits.filter((h) => due(h, day)) : [];
  const inner = short - M.pad[1] - M.pad[3];
  // По разделам правая колонка шире: под шкалой в ней ещё и заметки.
  const side = show.parts ? Math.max(M.hours, inner * 0.4) : M.hours;
  const width = show.hours ? inner - side - M.gap : inner;
  const body = long - M.pad[0] - M.pad[2] - M.head;
  const lined = Math.floor(body / M.step);
  const of = (kind: Line['kind']) => list.filter((l) => l.kind === kind);
  const box = useRef<HTMLDivElement>(null);
  /** Где на листы делится список, сколько линеек занимают привычки и сколько — разделы внизу; 0 — всё одним списком. */
  const [plan, setPlan] = useState<{ cuts: number[]; foot: number; low: number }>({ cuts: [0], foot: 1, low: 0 });
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || printing()) return;
    const step = M.step * PX;
    const sizes = (name: string) => [...el.querySelectorAll<HTMLElement>(`[data-m="${name}"] > .pl`)].map((row) => stepsOf(row, step, show));
    const foot = Math.round((el.querySelector<HTMLElement>('.pp-habits')?.offsetHeight ?? 0) / step);
    // Заголовок, строки и одна чистая. Событий и заметок на пол-листа и больше — печатаем всё одним списком.
    const need = show.parts ? Math.max(5, ...['event', 'note'].map((k) => 2 + whole(sum(sizes(k))))) : 0;
    const low = need > (lined - foot) * 0.55 ? 0 : need;
    const cuts = [0];
    let used = 0;
    sizes(low ? 'task' : 'list').forEach((n, i) => {
      // Привычки и разделы — на первом листе, дальше — только строки.
      if (used && used + n > lined - (cuts.length > 1 ? 0 : foot + low)) {
        cuts.push(i);
        used = 0;
      }
      used += n;
    });
    setPlan((old) => (JSON.stringify(old) === JSON.stringify({ cuts, foot, low }) ? old : { cuts, foot, low }));
  });
  const { y, m, d } = parts(day);
  const tasks = linesOf(page).filter((l) => l.kind === 'task' && !l.moved && l.day === day);
  const done = tasks.filter((l) => l.state === 'done').length;
  const rows = (lines: Line[]) => lines.map((l) => <Row key={`${l.id}${l.moved ? '>' : ''}`} line={l} day={day} show={show} />);
  const gridOf = (w: number, gut = M.gut) => ({ '--gut': mm(gut), '--mark': mm(M.mark), '--bar': mm(gut - 1.5), width: mm(w) }) as CSSProperties;
  const grid = gridOf(width);
  // Заметки почти всегда без времени: поле под него им ни к чему.
  const right = show.hours ? side : (inner - M.gap) / 2;
  const left = show.hours ? width : right;
  const slim = of('note').some((l) => l.time) ? M.gut : 3;
  const off = page?.off ?? weekday(day) > 4;
  const both = twoInks(
    show,
    [...list, ...mine].map((x) => x.ink),
  );
  const foot = mine.length > 0 && (
    <div className="pp-habits" style={{ paddingLeft: mm(M.gut) }}>
      {mine.map((h) => (
        <span key={h.id} className={h.ink}>
          <Ticks h={h} day={day} marks={marks} />
          <span className="pt">{h.text}</span>
          {h.goal && <small>{[h.goal.n, h.goal.unit].filter(Boolean).join(' ')}</small>}
        </span>
      ))}
    </div>
  );
  const flat = plan.low ? of('task') : list;
  return (
    <PaperLook.Provider value={lookOf(show)}>
      <div className={`${classOf(show)} pp-measure`} aria-hidden="true" style={inkOf(M.step, show)} ref={box}>
        <div className="pp-list" data-m="list" style={grid}>
          {rows(list)}
        </div>
        {show.parts && (
          <>
            <div className="pp-list" data-m="task" style={grid}>
              {rows(of('task'))}
            </div>
            <div className="pp-list" data-m="event" style={gridOf(left)}>
              {rows(of('event'))}
            </div>
            <div className="pp-list" data-m="note" style={gridOf(right, slim)}>
              {rows(of('note'))}
            </div>
          </>
        )}
        <div style={{ width: mm(inner) }}>{foot}</div>
      </div>
      {plan.cuts.map((from, i) => {
        const taken = i ? 0 : plan.low + (foot ? plan.foot : 0);
        return (
          <PageBox key={i} size={size} wide={false} pad={M.pad} step={M.step} show={show} both={both}>
            <header className={`pp-head${off ? ' off' : ''}`} style={{ height: mm(M.head) }}>
              <span className="pp-n num">{d}</span>
              <span className="pp-m num">
                {MONTHS[m - 1]} {y}
              </span>
              <span className="pp-w">{[WEEKDAYS[weekday(day)], unusual(day, off), note].filter(Boolean).join(', ')}</span>
              {both && <Key />}
              <span className="pp-sum num">{i ? `лист ${i + 1}` : done ? `Сделано ${done} из ${tasks.length}` : ''}</span>
            </header>
            <div className="pp-body" style={{ height: mm(lined * M.step) }}>
              <div className="pp-list" style={{ ...(i ? gridOf(inner) : grid), height: mm((lined - taken) * M.step) }}>
                <Rules n={lined - taken} />
                <Margin at={M.gut - 1.5} />
                {rows(flat.slice(from, plan.cuts[i + 1]))}
              </div>
              {show.hours && i === 0 && <Hours list={list} width={side} height={(lined - taken) * M.step} chosen={hours} start={start} />}
              {i === 0 && plan.low > 0 && (
                <div className="pp-low" style={{ bottom: mm((foot ? plan.foot : 0) * M.step) }}>
                  <PaperPart title="События" n={plan.low - 1} gut={M.gut} line grid={gridOf(left)}>
                    {rows(of('event'))}
                  </PaperPart>
                  <PaperPart title="Заметки" n={plan.low - 1} gut={slim} line={slim > 3} grid={gridOf(right, slim)}>
                    {rows(of('note'))}
                  </PaperPart>
                </div>
              )}
              {i === 0 && foot}
            </div>
          </PageBox>
        );
      })}
    </PaperLook.Provider>
  );
}

function Hours({ list, width, height, chosen, start }: { list: Line[]; width: number; height: number; chosen?: [number, number]; start: number }) {
  const all = timed(list);
  const [from, to] = hoursOf(all, chosen, start);
  const hour = (height - 5) / (to - from);
  const y = (min: number) => 2.5 + ((min - from * 60) / 60) * hour;
  return (
    <aside className="pp-hours" style={{ width: mm(width), height: mm(height) }}>
      {Array.from({ length: to - from + 1 }, (_, i) => (
        <i key={i} className="pp-hr" style={{ top: mm(y((from + i) * 60)) }}>
          <span className="num">{(from + i) % 24}:00</span>
        </i>
      ))}
      {lanes(all, start).map(({ line, a, b, lane, of }) => (
        <div key={line.id} className={`pp-blk ${line.ink}${line.state ? ' pl-done' : ''}${line.dur ? '' : ' pp-open'}`} style={{ top: mm(y(a)), height: mm(y(b) - y(a) - 0.4), '--h': mm(y(b) - y(a) - 0.4), '--lane': lane, '--of': of } as CSSProperties}>
          <span className="pt">{line.text}</span>
          {b - a >= 60 && (
            <span className="num">
              {clock(line.time!)}–{clock(toTime(at(line.time!, start) + (line.dur ?? 30)))}
            </span>
          )}
        </div>
      ))}
    </aside>
  );
}

/* ---------- Неделя ---------- */

/** День на листе: какие его строки здесь стоят и сколько линеек ему досталось. */
type Cell = { i: number; from: number; to: number; rows: number };
type Spread = [Cell[], Cell[]];

/** Обычная неделя — разворот: понедельник — среда слева, остальное справа; `null` — на лист не помещается. */
function spread(steps: number[][], room: number): Spread[] | null {
  const rows = share(
    room,
    steps.map((list) => whole(sum(list))),
  );
  if (rows[0] + rows[1] + rows[2] > room) return null;
  const cell = (i: number): Cell => ({ i, from: 0, to: steps[i].length, rows: rows[i] });
  return [[[0, 1, 2].map(cell), [3, 4, 5, 6].map(cell)]];
}

/** Дел столько, что одного листа мало: дни идут по колонкам подряд, а день длиннее колонки продолжается в следующей. */
function flow(steps: number[][], room: number): Spread[] {
  const cols: Cell[][] = [[]];
  let left = room;
  const next = () => {
    cols.push([]);
    left = room;
  };
  steps.forEach((list, i) => {
    const all = sum(list) + 1;
    if (all > left && (all <= room || left < 4)) next();
    let [from, used] = [0, 0];
    list.forEach((n, j) => {
      if (used && used + n > left) {
        cols[cols.length - 1].push({ i, from, to: j, rows: left });
        next();
        [from, used] = [j, 0];
      }
      used += n;
    });
    const rows = Math.min(left, whole(used) + 1);
    cols[cols.length - 1].push({ i, from, to: list.length, rows });
    left -= rows;
  });
  // Последнему дню колонки — всё, что осталось до низа листа.
  for (const c of cols) c[c.length - 1].rows += room - sum(c.map((x) => x.rows));
  return Array.from({ length: Math.ceil(cols.length / 2) }, (_, k) => [cols[k * 2], cols[k * 2 + 1] ?? []]);
}

export function WeekPaper({ week, pages, habits, size, show, note }: { week: Day; pages: (Page | undefined)[]; habits: Habit[]; size: Size; show: Show; note?: string }) {
  const M = WEEK[size];
  const [short, long] = SHEET[size];
  const days = Array.from({ length: 7 }, (_, i) => add(week, i));
  const lists = pages.map((p) => listed(p, show).filter((l) => !l.until));
  const ribbons = ribbonsOf(pages);
  const col = (long - M.pad[1] - M.pad[3]) / 2;
  const mine = show.habits ? habits : [];
  const band = mine.length ? (mine.length + 1) * M.habit + 3 : 0;
  const body = short - M.pad[0] - M.pad[2] - M.head;
  const [k, setK] = useState(0);
  const [plan, setPlan] = useState<Spread[]>([]);
  // Сначала строки мельчают; не хватило — привычки уходят на второй лист; не хватило и этого — туда же уходят и дни.
  const tries = M.steps.length * (band ? 2 : 1);
  const apart = k >= M.steps.length;
  const step = M.steps[k % M.steps.length];
  const room = Math.floor((body - (apart ? 0 : band)) / step);
  const box = useRef<HTMLDivElement>(null);
  // Дела, лист или набор привычек поменялись — подбираем шаг заново.
  const shape = JSON.stringify([size, show, band, lists.map((l) => l.map((x) => [x.text, x.note, x.subs.length]))]);
  const [fitted, setFitted] = useState(shape);
  if (fitted !== shape) {
    setFitted(shape);
    setK(0);
  }
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || printing()) return;
    const steps = [...el.querySelectorAll('.pw-lines')].map((x) => [...x.querySelectorAll<HTMLElement>('.pl')].map((l) => stepsOf(l, step * PX, show)));
    const one = spread(steps, room);
    if (!one && k < tries - 1) return setK(k + 1);
    const next = one ?? flow(steps, room);
    setPlan((old) => (JSON.stringify(old) === JSON.stringify(next) ? old : next));
  });
  const wide = (i: number) => {
    const n = ribbons.filter((r) => covers(r, days[i]));
    return n.length ? (1 + Math.max(...n.map((r) => r.lane))) * 5.4 + 1 : 1.5;
  };
  const grid = (i: number) => ({ '--gut': mm(size === 'A4' ? 11.5 : 9.5), '--mark': mm(step), paddingRight: mm(wide(i)) }) as CSSProperties;
  const lines = (i: number, from = 0, to?: number) => (
    <div className="pw-lines pp-list" style={grid(i)}>
      {lists[i].slice(from, to).map((l) => (
        <Row key={`${l.id}${l.moved ? '>' : ''}`} line={l} day={days[i]} show={show} />
      ))}
    </div>
  );
  const off = (i: number) => pages[i]?.off ?? i > 4;
  const both = twoInks(
    show,
    [...lists.flat(), ...ribbons.map((r) => r.line), ...mine].map((x) => x.ink),
  );
  const cell = ({ i, from, to, rows }: Cell) => (
    <section key={i} className={`pw-cell${off(i) ? ' off' : ''}`} style={{ height: mm(rows * step), gridTemplateColumns: `${mm(M.date)} minmax(0, 1fr)` }}>
      <Rules n={rows - 1} from={M.date} />
      <span className="pw-date">
        <b className="num">{parts(days[i]).d}</b> {SHORT[i]}
        <small>{unusual(days[i], off(i)).split(' ')[0]}</small>
      </span>
      {lines(i, from, to)}
    </section>
  );
  const leaf = (cells: Cell[]) => (
    <div className="pw-col" style={{ width: mm(col) }}>
      {cells.map(cell)}
      <Margin at={M.date} />
      {ribbons.map((r) => {
        const own = cells.filter((c) => covers(r, days[c.i]));
        if (!own.length) return null;
        const top = sum(cells.slice(0, cells.indexOf(own[0])).map((c) => c.rows)) * step;
        const tall = sum(own.map((c) => c.rows)) * step;
        return (
          <span key={r.line.id} className={`pw-ribbon ${r.line.ink}`} style={{ top: mm(top + 1), height: mm(tall - 2), right: mm(1 + r.lane * 5.4) }}>
            <span className="pt">{r.line.text}</span>
          </span>
        );
      })}
    </div>
  );
  const head = (n: number) => (
    <header className="pw-head num" style={{ height: mm(M.head) }}>
      <span>
        {range(week, add(week, 6))} {parts(add(week, 6)).y}
        {note && <span className="pp-sum pw-only">{note}</span>}
      </span>
      <span className="pw-right">
        {both && <Key />}
        {n > 0 && <span className="pp-sum">лист {n + 1}</span>}
      </span>
    </header>
  );
  /** Привычки и чистые линейки рядом с ними. */
  const under = (hs: number, lines: number) => (
    <div className="pw-band" style={{ '--hs': mm(hs) } as CSSProperties}>
      <WeekHabits habits={mine} days={days} width={col} marks={lookOf(show).marks} />
      <div className="pw-notes" style={{ width: mm(col) }}>
        <span className="pw-title">Заметки</span>
        {Array.from({ length: show.plain ? 0 : lines }, (_, i) => (
          <i key={i} />
        ))}
      </div>
    </div>
  );
  return (
    <PaperLook.Provider value={lookOf(show)}>
      <div className={`${classOf(show)} pp-measure`} aria-hidden="true" style={inkOf(step, show)} ref={box}>
        {days.map((d, i) => (
          <div key={d} style={{ width: mm(col - M.date) }}>
            {lines(i)}
          </div>
        ))}
      </div>
      {plan.map((cols, n) => (
        <PageBox key={n} size={size} wide pad={M.pad} step={step} show={show} both={both}>
          {head(n)}
          <div className="pw-body" style={{ height: mm(room * step) }}>
            {cols.map((c, i) => (
              <div key={i}>{leaf(c)}</div>
            ))}
          </div>
          {band > 0 && !apart && under(M.habit, mine.length + 1)}
        </PageBox>
      ))}
      {apart && (
        <PageBox size={size} wide pad={M.pad} step={step} show={show} both={both}>
          {head(plan.length)}
          {under(M.habit * 1.3, Math.floor((body - 3) / (M.habit * 1.3)))}
        </PageBox>
      )}
    </PaperLook.Provider>
  );
}

/** Привычки на неделю: отметить можно и ручкой. */
function WeekHabits({ habits, days, width, marks }: { habits: Habit[]; days: Day[]; width: number; marks: Marks }) {
  return (
    <div className="pw-habits" style={{ width: mm(width) }}>
      <div>
        <span className="pw-title">Привычки</span>
        {days.map((d, i) => (
          <span key={d} className="pw-wd">
            {SHORT[i]}
          </span>
        ))}
      </div>
      {habits.map((h) => (
        <div key={h.id} className={h.ink}>
          <span className="pt">
            {h.text}
            {h.goal && <small>{[h.goal.n, h.goal.unit].filter(Boolean).join(' ')}</small>}
          </span>
          {days.map((d) => (
            <span key={d} className="pw-wd">
              {due(h, d) && <Box on={isDone(h, d)} part={partOf(h, d)} seed={`${h.id}@${d}`} marks={marks} />}
            </span>
          ))}
        </div>
      ))}
    </div>
  );
}
