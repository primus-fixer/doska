// Нарисованные числа «Итогов»: одно дело — одна клетка. На бумаге и на доске клетки заштрихованы, как у привычек, в
// «Минимализме» залиты. Личное и рабочее штрихуют в разные стороны: их видно и без цвета.
import { useMemo, type ReactNode } from 'react';
import type { Ink, Tally } from '../api';
import { look } from '../looks';
import { Bar } from '../ui';
import { seeded } from './seeded';

type Box = { x: number; y: number; w: number; h: number };

/** Штриховка одной линией, туда и обратно; `gap` — как часто, `back` — в другую сторону. */
export function hatch({ x, y, w, h }: Box, gap: number, seed: string, back = false): string {
  const r = seeded(seed);
  const shake = () => (r() - 0.5) * 1.2;
  let d = '';
  let up = false;
  for (let c = gap * (0.55 + r() * 0.35); c < w + h; c += gap) {
    const low = [Math.max(0, c - h), Math.min(h, c)];
    const high = [Math.min(w, c), Math.max(0, c - w)];
    for (const [a, b] of up ? [high, low] : [low, high]) d += `${d ? 'L' : 'M'}${(x + (back ? w - a : a) + shake()).toFixed(1)} ${(y + b + shake()).toFixed(1)}`;
    up = !up;
  }
  return d;
}

/** Рамка клетки; `wave` — от руки, чуть неровно. */
export function frame({ x, y, w, h }: Box, seed: string, wave: boolean): string {
  if (!wave) {
    const r = Math.min(3, w / 3, h / 3);
    return `M${x + r} ${y}h${w - 2 * r}q${r} 0 ${r} ${r}v${h - 2 * r}q0 ${r} ${-r} ${r}h${2 * r - w}q${-r} 0 ${-r} ${-r}v${2 * r - h}q0 ${-r} ${r} ${-r}z`;
  }
  const r = seeded(`${seed}/r`);
  const p = (a: number, b: number) => `${(a + (r() - 0.5) * 1.1).toFixed(1)} ${(b + (r() - 0.5) * 1.1).toFixed(1)}`;
  return `M${p(x, y)}Q${p(x + w / 2, y)} ${p(x + w, y)}Q${p(x + w, y + h / 2)} ${p(x + w, y + h)}Q${p(x + w / 2, y + h)} ${p(x, y + h)}Q${p(x, y + h / 2)} ${p(x, y)}`;
}

/** Как часто штриховать: мелок толще ручки. */
const gapOf = () => 2.7 * look().mark;
const byHand = () => look().stroke.wave > 0;

export type Part = Ink | 'dropped' | 'left' | 'ahead';
const PARTS: Part[] = ['own', 'work', 'dropped', 'left', 'ahead'];
/** Вычеркнутое — перечёркнутая клетка: тот же знак, что у строки. */
const cross = ({ x, y, w, h }: Box) => {
  const r = Math.min(w, h) / 2 - 2.5;
  return r < 1.5 ? '' : `M${x + w / 2 - r} ${y + h / 2 - r}l${2 * r} ${2 * r}m0 ${-2 * r}l${-2 * r} ${2 * r}`;
};

/** Клетки одной части столбика: рамки и заливка — по одной линии на всё. */
function Cells({ part, list, seed }: { part: Part; list: Box[]; seed: string }) {
  const hand = byHand();
  const solid = part === 'own' || part === 'work';
  const rims = list.map((b, i) => frame(b, `${seed}${i}`, hand)).join('');
  return (
    <g className={`st-${part}`}>
      <path className={solid && !hand ? 'fill' : 'rim'} d={rims + (part === 'dropped' ? list.map(cross).join('') : '')} />
      {solid && hand && <path className="hatch" pathLength="1" d={list.map((b, i) => hatch(b, gapOf(), `${seed}${i}`, part === 'work')).join('')} />}
    </g>
  );
}

/** Столбик дня: снизу сделанное, над ним вычеркнутое и несделанное — пустые клетки, впереди — пунктиром. Дел так много,
 * что клетки слились бы, — каждая часть одним куском. */
export function Stack({ of, most, width, tall, seed }: { of: Record<Part, number>; most: number; width: number; tall: number; seed: string }) {
  const style = look();
  const step = Math.min(20, tall / Math.max(1, most));
  const height = step * PARTS.reduce((n, p) => n + of[p], 0);
  const groups = useMemo(() => {
    let y = height;
    return PARTS.flatMap((part) => {
      const n = of[part];
      if (!n) return [];
      const [count, one] = step >= 8 ? [n, step] : [1, n * step];
      const list = Array.from({ length: count }, (): Box => {
        y -= one;
        return { x: 1.5, y: y + 1.5, w: width - 3, h: Math.max(2, one - 3) };
      });
      return [{ part, list }];
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...PARTS.map((p) => of[p]), step, width, style]);
  if (!height) return null;
  return (
    <svg className="st-stack" width={width} height={height} viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
      {groups.map((g) => (
        <Cells key={g.part} {...g} seed={`${seed}/${g.part}`} />
      ))}
    </svg>
  );
}

/** Образец клетки в подписи. */
export const Key = ({ part }: { part: Part }) => (
  <svg className="st-key" width="18" height="18" viewBox="0 0 18 18" aria-hidden="true">
    <Cells part={part} list={[{ x: 2, y: 2, w: 14, h: 14 }]} seed={`key/${part}`} />
  </svg>
);

/** Сколько оттенков у клетки календаря. */
export const LEVELS = 4;
/** Насколько густо закрасить день, 0–4: самый полный день — гуще всех. */
export const levelOf = (n: number, most: number) => (n && most ? Math.max(1, Math.round((n / most) * LEVELS)) : 0);

/** День в календаре: чем больше сделано, тем гуще штрихи. Клетка — `size` на `size`. */
export function shade(box: Box, level: number, seed: string): string {
  const gaps = [0, 0.62, 0.36, 0.24, 0.155];
  return level ? hatch(box, Math.max(box.w * gaps[level], look().mark * 0.86), seed) : '';
}

/** Месяц календаря одной картинкой: пустые клетки, потом дни каждого оттенка. */
export function Shades({ cells, cols, size, gap, seed }: { cells: (number | null)[]; cols: number; size: number; gap: number; seed: string }) {
  const hand = byHand();
  const pitch = size + gap;
  const rows = Math.ceil(cells.length / cols);
  const at = (i: number): Box => ({ x: (i % cols) * pitch + gap / 2, y: Math.floor(i / cols) * pitch + gap / 2, w: size, h: size });
  const pick = (f: (n: number) => boolean) => cells.flatMap((n, i) => (n !== null && f(n) ? [i] : []));
  return (
    <svg className="st-shades" viewBox={`0 0 ${cols * pitch} ${rows * pitch}`} aria-hidden="true">
      <path className="rim" d={pick(() => true).map((i) => frame(at(i), `${seed}${i}`, hand)).join('')} />
      {[1, 2, 3, 4].map((level) => {
        const list = pick((n) => n === level);
        if (!list.length) return null;
        return <path key={level} className={`${hand ? 'hatch' : 'fill'} l${level}`} d={list.map((i) => (hand ? shade(at(i), level, `${seed}${i}`) : frame(at(i), '', false))).join('')} />;
      })}
    </svg>
  );
}

/** Клетка дня в календаре месяца. */
export const Shade = ({ level, seed }: { level: number; seed: string }) => <Shades cells={[level]} cols={1} size={24} gap={3} seed={seed} />;

/** Сплошной столбик — для средних: дел там не целое число. */
export function Pole({ part, tall, seed }: { part: number; tall: number; seed: string }) {
  const hand = byHand();
  if (!part) return null;
  const height = Math.max(6, part * tall);
  const box = { x: 1.5, y: 1.5, w: 23, h: height - 3 };
  return (
    <svg className="st-stack" width="26" height={height} aria-hidden="true">
      <path className={hand ? 'rim' : 'fill'} d={frame(box, seed, hand)} />
      {hand && <path className="hatch" pathLength="1" d={hatch(box, gapOf(), seed)} />}
    </svg>
  );
}

/** Полоска: какая часть сделана (`track` — видно и целое) или сколько набралось рядом с другими. */
export function Meter({ part, ink, seed, track }: { part: number; ink: Ink; seed: string; track?: boolean }) {
  const width = `${Math.min(1, part) * 100}%`;
  if (!byHand()) return <Bar pct={part * 100} color={`var(--${ink})`} thick />;
  const long = { x: 0, y: 1.5, w: 900, h: 11 };
  return (
    <span className={`st-meter ${ink}${track ? ' track' : ''}`} aria-hidden="true">
      <svg style={{ width }} height="14">
        <path className="hatch" d={hatch(long, gapOf() * 1.06, seed, ink === 'work')} />
      </svg>
    </span>
  );
}

/** Столбики с общим низом: число сверху, подпись снизу. */
export function Columns({ children, label, n = 7 }: { children: ReactNode; label: string; n?: number }) {
  return (
    <div className="st-cols" role="group" aria-label={label} style={{ gridTemplateColumns: `repeat(${n}, minmax(0, 1fr))` }}>
      {children}
    </div>
  );
}

/** Из чего сложен столбик дня. */
export const partsOf = (own: Tally, work: Tally, only: Ink | null): Record<Part, number> => {
  const list = only === 'own' ? [own] : only === 'work' ? [work] : [own, work];
  const sum = (k: keyof Tally) => list.reduce((n, t) => n + t[k], 0);
  return { own: only === 'work' ? 0 : own.done, work: only === 'own' ? 0 : work.done, dropped: sum('dropped'), left: sum('left'), ahead: sum('ahead') };
};
