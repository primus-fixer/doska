// «По часам»: шкала дня. Дело занимает своё время, без длительности — полчаса с пунктирным низом.
import { useEffect, useRef, type CSSProperties } from 'react';
import type { Line } from '../api';
import { linesOf, usePage } from '../book';
import { clock, span, toMin, toTime, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { HOUR, minText } from './gestures';

const HALF = 30;
/** На шкале — всё со временем, кроме следов и событий на несколько дней. */
export const timed = (list: Line[]) => list.filter((l) => l.time && !l.moved && !l.until);
/** Место времени на шкале, минут: ночные часы до начала дня (`start`) — после полуночи, в самом низу. */
export const at = (time: string, start: number) => toMin(time) + (toMin(time) < start * 60 ? 1440 : 0);

/** Занятое время, минут: пересечения считаются один раз, заметки — нет. */
export function busy(list: Line[], start: number): number {
  const spans = timed(list)
    .filter((l) => l.kind !== 'note')
    .map((l) => [at(l.time!, start), at(l.time!, start) + (l.dur ?? HALF)])
    .sort((a, b) => a[0] - b[0]);
  let sum = 0;
  let end = 0;
  for (const [a, b] of spans) {
    sum += Math.max(0, b - Math.max(a, end));
    end = Math.max(end, b);
  }
  return sum;
}
export const busyText = (list: Line[], start: number) => (busy(list, start) ? `Занято ${span(busy(list, start))}` : 'Время свободно');

/** С какого часа и по какой идёт шкала: часы выбраны в настройках, но раннее и позднее дело — и сам поздний час — её
 * раздвигает. */
export function hoursOf(list: Line[], chosen: [number, number] = [8, 22], start = 0, now: number | null = null): [number, number] {
  const spans = [...list.map((l) => [at(l.time!, start), at(l.time!, start) + (l.dur ?? HALF)]), ...(now === null ? [] : [[now, now + HALF]])];
  const from = Math.min(chosen[0], ...spans.map(([a]) => Math.floor(a / 60)));
  return [from, Math.max(chosen[1], ...spans.map(([, b]) => Math.min(24 + start, Math.ceil(b / 60))))];
}

type Placed = { line: Line; a: number; b: number; lane: number; of: number };
/** Пересекающиеся дела стоят рядом. */
export function lanes(list: Line[], start: number): Placed[] {
  const out: Placed[] = [];
  for (const line of [...list].sort((a, b) => at(a.time!, start) - at(b.time!, start))) {
    const a = at(line.time!, start);
    const b = Math.min(1440 + start * 60, a + Math.max(line.dur ?? HALF, HALF));
    let lane = 0;
    while (out.some((p) => p.lane === lane && p.a < b && a < p.b)) lane++;
    out.push({ line, a, b, lane, of: 1 });
  }
  for (const p of out) p.of = 1 + Math.max(...out.filter((q) => q.a < p.b && p.a < q.b).map((q) => q.lane));
  return out;
}

export function Hours({ day }: { day: Day }) {
  const desk = useDeskContext();
  const page = usePage(day);
  const box = useRef<HTMLDivElement>(null);
  const all = linesOf(page);
  const list = timed(all);
  const loose = all.filter((l) => !l.time && l.kind === 'task' && !l.state && !l.moved);
  const start = desk.now?.start ?? 0;
  const nowMin = desk.now && day === desk.today ? at(desk.now.time, start) : null;
  const [from, to] = hoursOf(list, desk.now?.hours, start, nowMin);
  const y = (min: number) => ((min - from * 60) / 60) * HOUR;
  const ready = !!page;

  useEffect(() => {
    const el = box.current;
    if (el && ready) el.scrollTop = nowMin === null ? 0 : Math.max(0, y(nowMin) - el.clientHeight * 0.4);
    // Подъезжаем к «сейчас», только когда страницу открыли.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [day, ready]);

  const over = desk.drag?.over;
  const card = (id: string) => desk.openSheet({ type: 'card', id });
  return (
    <>
      {!desk.wide && loose.length > 0 && (
        <div className="loose" data-area="hours">
          <span className="small">Без времени</span>
          {loose.map((l) => (
            <span key={l.id} className={`loose-item entry ${l.ink}${desk.drag?.line.id === l.id ? ' lifted' : ''}`} data-id={l.id}>
              <span className="t">{l.text}</span>
            </span>
          ))}
        </div>
      )}
      <div className="leaf-scroll hours-wrap" ref={box} data-area="hours">
        <div
          className="hours"
          data-hours={day}
          data-from={from}
          data-to={to}
          style={{ height: (to - from) * HOUR + 12 }}
          onClick={(e) => {
            if (e.target instanceof Element && e.target.closest('.blk')) return;
            const top = e.clientY - e.currentTarget.getBoundingClientRect().top;
            desk.addAt(day, Math.min((to - 0.5) * 60, Math.floor((from * 60 + (top / HOUR) * 60) / HALF) * HALF));
          }}
        >
          {Array.from({ length: to - from + 1 }, (_, i) => (
            <div key={i} className="hr" style={{ top: i * HOUR }}>
              <span className="num">{(from + i) % 24}:00</span>
            </div>
          ))}
          {lanes(list, start).map(({ line, a, b, lane, of }) => (
            <div
              key={line.id}
              data-id={line.id}
              role="button"
              tabIndex={0}
              aria-label={`${clock(line.time!)} ${line.text}. Подробнее`}
              className={['blk', line.ink, `t-${line.kind}`, line.state && `is-${line.state}`, !line.dur && 'open', desk.drag?.line.id === line.id && 'lifted'].filter(Boolean).join(' ')}
              style={{ top: y(a), height: y(b) - y(a) - 2, '--lane': lane, '--of': of } as CSSProperties}
              onClick={() => card(line.id)}
              onKeyDown={(e) => e.key === 'Enter' && card(line.id)}
            >
              <span className="t">{line.text}</span>
              {b - a >= 60 && (
                <span className="blk-time num">
                  {clock(line.time!)}–{clock(toTime(a + (line.dur ?? HALF)))}
                </span>
              )}
              <i className="blk-grip" aria-hidden="true" />
            </div>
          ))}
          {over?.min !== undefined && over.day === day && (
            <div className="aim" style={{ top: y(over.min) }}>
              <span className="num">{minText(over.min)}</span>
            </div>
          )}
          {nowMin !== null && <div className="now" style={{ top: y(nowMin) }} />}
        </div>
      </div>
    </>
  );
}
