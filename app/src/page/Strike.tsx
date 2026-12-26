// Черта по сделанному: рисуется слева направо по каждой строке текста. Форма зависит от номера дела, поэтому у одного
// дела она всегда одна и та же. Её может вести и палец (gestures.ts) — через `StrikeApi`.
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';
import type { Line } from '../api';
import { useDeskContext } from '../desk';
import { look, lookVersion } from '../looks';

/** Одна строка текста на экране: где начинается, где кончается и на какой высоте вести черту. */
export type TextLine = { a: number; b: number; y: number };
export type StrikeApi = {
  /** Черту ведут: p — какая часть строки пройдена, back — справа налево, y — которая из строк текста. */
  live: (p: number, back: boolean, y: number) => void;
  /** Отпустили: ok — отметка ставится, черта дорисуется с того места, где остановился палец. */
  end: (ok: boolean) => void;
};

export const calm = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

/** Случайные числа, одни и те же для одного номера. */
export function seeded(text: string): () => number {
  let h = 2166136261;
  for (const c of text) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  return () => {
    h = Math.imul(h ^ (h >>> 15), 2246822507) + 0x6d2b79f5;
    const t = Math.imul(h ^ (h >>> 13), 3266489909);
    return ((t ^ (t >>> 16)) >>> 0) / 4294967296;
  };
}

/** Чуть неровная линия от начала до конца строки; `wave` 0 — прямая. */
export function strokePath({ a, b, y }: TextLine, seed: string, wave: number): string {
  const r = seeded(seed);
  const from = a - (wave ? 3 + r() * 4 : 0);
  const to = b + (wave ? 3 + r() * 6 : 0);
  const n = Math.max(2, Math.round((to - from) / 44));
  const tilt = (r() - 0.5) * wave * 2.6;
  const at = (i: number): [number, number] => [from + ((to - from) * i) / n, y + tilt * (i / n - 0.5) + (r() - 0.5) * wave * 1.8];
  let [px, py] = at(0);
  let d = `M${px.toFixed(1)} ${py.toFixed(1)}`;
  for (let i = 1; i <= n; i++) {
    const [x, y1] = at(i);
    d += ` Q${((px + x) / 2).toFixed(1)} ${((py + y1) / 2 + (r() - 0.5) * wave * 1.6).toFixed(1)} ${x.toFixed(1)} ${y1.toFixed(1)}`;
    [px, py] = [x, y1];
  }
  return d;
}

/** Строки текста внутри `el` — в координатах его родителя. */
export function textLines(el: HTMLElement): TextLine[] {
  const host = el.parentElement;
  if (!host || !el.firstChild) return [];
  const range = document.createRange();
  range.selectNodeContents(el);
  const box = host.getBoundingClientRect();
  // Лист для печати на экране уменьшен, а координаты нужны его собственные.
  const small = box.width / host.offsetWidth;
  const k = small > 0 && Math.abs(small - 1) > 0.02 ? small : 1;
  const mid = parseFloat(getComputedStyle(host).getPropertyValue('--page-mid') || '0');
  const shift = mid * parseFloat(getComputedStyle(el).fontSize);
  const out: TextLine[] = [];
  for (const q of range.getClientRects()) {
    if (q.width < 1) continue;
    const a = (q.left - box.left) / k;
    const b = Math.min((q.right - box.left) / k, host.offsetWidth);
    const y = ((q.top + q.bottom) / 2 - box.top) / k + shift;
    const last = out[out.length - 1];
    if (last && Math.abs(last.y - y) < 8) {
      last.a = Math.min(last.a, a);
      last.b = Math.max(last.b, b);
    } else out.push({ a, b, y });
  }
  return out;
}

export function Strike({ line, text }: { line: Line; text: RefObject<HTMLElement | null> }) {
  const { strikes } = useDeskContext();
  const svg = useRef<SVGSVGElement>(null);
  const [lines, setLines] = useState<TextLine[]>([]);
  const on = !!line.state;
  const first = useRef(true);
  const from = useRef<{ n: number; offset: number } | null>(null);
  const style = look();

  const measure = () => {
    if (!text.current) return;
    const next = textLines(text.current);
    setLines((old) => (JSON.stringify(old) === JSON.stringify(next) ? old : next));
  };
  // Текст, почерк или ширина поменялись — черта ложится заново.
  const shape = lookVersion();
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useLayoutEffect(measure, [line.text, on, shape]);
  useEffect(() => {
    const host = text.current?.parentElement;
    if (!host) return;
    const ro = new ResizeObserver(measure);
    ro.observe(host);
    document.fonts.addEventListener('loadingdone', measure);
    return () => {
      ro.disconnect();
      document.fonts.removeEventListener('loadingdone', measure);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (line.moved) return;
    const mine: StrikeApi = {
      live(p, back, y) {
        const el = svg.current;
        if (!el) return;
        const n = Math.max(0, lines.findIndex((l) => Math.abs(l.y - y) < 24));
        el.style.visibility = 'visible';
        el.querySelectorAll('path').forEach((path, i) => {
          path.style.strokeDashoffset = String(on ? (i === n ? (back ? p : -p) : 0) : i === n ? (back ? p - 1 : 1 - p) : 1);
          path.style.opacity = !on && i !== n ? '0' : '1';
        });
        from.current = { n, offset: back ? p - 1 : 1 - p };
      },
      end(ok) {
        if (!ok) from.current = null;
        if (!svg.current) return;
        svg.current.style.visibility = '';
        svg.current.querySelectorAll('path').forEach((path) => (path.style.cssText = ''));
      },
    };
    strikes.set(line.id, mine);
    return () => {
      if (strikes.get(line.id) === mine) strikes.delete(line.id);
    };
  }, [on, lines, line.id, line.moved, strikes]);

  useLayoutEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    if (!on || calm()) return;
    const start = from.current;
    from.current = null;
    svg.current?.querySelectorAll('path').forEach((path, i) => {
      const offset = start && start.n === i ? start.offset : 1;
      path.animate([{ strokeDashoffset: offset }, { strokeDashoffset: 0 }], { duration: 60 + 160 * Math.abs(offset), delay: start ? 0 : i * 150, fill: 'backwards', easing: 'ease-out' });
    });
  }, [on]);

  return (
    <svg ref={svg} className={`strike${on ? ' on' : ''}`} aria-hidden="true">
      {lines.map((l, i) => (
        <path key={i} pathLength="1" d={strokePath(l, `${line.id}/${i}`, style.stroke.wave)} />
      ))}
    </svg>
  );
}
