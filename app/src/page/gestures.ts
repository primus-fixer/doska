// Движения на странице: провести по строке — зачеркнуть, по пустому месту — перелистнуть день, подержать и потянуть —
// перенести дело, потянуть за нижний край на шкале — длительность.
//
// Три движения одним пальцем не путаются так: черта начинается на тексте или значке, перелистывание — на пустом месте,
// вертикальное движение — всегда прокрутка (её ведёт сам браузер: `touch-action: pan-y`).
import { useEffect, type RefObject } from 'react';
import type { Kind, Line } from '../api';
import * as book from '../book';
import { add, toTime, type Day } from '../dates';
import type { Desk, Over } from '../desk';
import { focusText } from './Line';
import { textLines, type StrikeApi, type TextLine } from './Strike';

/** Высота часа на шкале. */
export const HOUR = 56;

type Mode = 'strike' | 'flip' | 'page' | 'drag' | 'resize' | null;
type G = {
  pointer: number;
  touch: boolean;
  x: number;
  y: number;
  lx: number;
  ly: number;
  mode: Mode;
  area: string;
  row: HTMLElement | null;
  line?: Line;
  /** Началось на тексте или значке дела — это черта. */
  text?: boolean;
  timer?: number;
  /** Подержали палец: дело поднято; отпустят не двигая — меню. */
  held?: boolean;
  shift?: boolean;
  block?: boolean;
  grab: [number, number];
  wait: number;
  api?: StrikeApi;
  line1?: TextLine;
  left?: number;
  far?: boolean;
  dur?: number;
  was?: number;
};

export type GestureOptions = { strike: boolean; menu: (line: Line, day: Day | null, x: number, y: number) => void };

export function useGestures(ref: RefObject<HTMLElement | null>, live: RefObject<Desk>, options: RefObject<GestureOptions>) {
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    let g: G | null = null;
    let mute = false;

    const dayOf = (n: Element | null | undefined): Day | null => {
      const d = n?.closest<HTMLElement>('[data-drop]')?.dataset.drop;
      return !d || d === 'someday' ? null : d;
    };
    /** Строка под указателем: на странице, на шкале, лентой недели. След — не она. */
    const lineOf = (row: HTMLElement | null): Line | undefined => (row && row.dataset.moved === undefined ? book.find(row.dataset.id!) : undefined);
    const onText = (row: HTMLElement, x: number) => {
      const t = row.querySelector('.t');
      if (!t) return false;
      const r = document.createRange();
      r.selectNodeContents(t);
      const b = r.getBoundingClientRect();
      return x > b.left - 10 && x < b.right + 14;
    };
    const ghost = (x: number, y: number) => {
      const node = el.querySelector<HTMLElement>('.ghost');
      if (!node || !g) return;
      const b = el.getBoundingClientRect();
      node.style.transform = `translate(${x - b.left - g.grab[0]}px, ${y - b.top - g.grab[1]}px) rotate(-.6deg)`;
    };

    /** Место в списке: перед какой строкой. */
    const spot = (rows: HTMLElement, line: Line, y: number): Over => {
      const list = [...rows.querySelectorAll<HTMLElement>('.entry[data-id]:not(.span)')].filter((r) => r.dataset.id !== line.id || r.dataset.moved !== undefined);
      const index = list.filter((r) => {
        const b = r.getBoundingClientRect();
        return b.top + b.height / 2 < y;
      }).length;
      return { day: dayOf(rows), index, before: list[index]?.dataset.id ?? null, part: rows.dataset.part as Kind | undefined };
    };
    /** Куда попадёт дело: час на шкале, место в списке или просто день (полоса дней, «Без дня», меню). */
    const aim = (x: number, y: number): Over | null => {
      if (!g?.line) return null;
      for (const n of document.elementsFromPoint(x, y)) {
        if (!el.contains(n)) continue;
        const hours = n.closest<HTMLElement>('[data-hours]');
        if (hours && g.line.kind !== 'note') {
          const b = hours.getBoundingClientRect();
          const from = Number(hours.dataset.from) * 60;
          const to = (Number(hours.dataset.to) - 0.5) * 60;
          const top = y - b.top - (g.block ? g.grab[1] : 0);
          return { day: hours.dataset.hours!, min: Math.max(from, Math.min(to, Math.round((from + (top / HOUR) * 60) / 15) * 15)) };
        }
        const drop = n.closest<HTMLElement>('[data-drop]');
        if (!drop) continue;
        return drop.classList.contains('rows') ? spot(drop, g.line, y) : { day: dayOf(drop), end: true };
      }
      // Чуть выше списка или на имя раздела — значит, на первое место.
      const at = document.elementFromPoint(x, y);
      const rows = (at?.closest('.part-head')?.nextElementSibling as HTMLElement | null | undefined) ?? at?.closest('.part, .leaf')?.querySelector<HTMLElement>('.rows');
      const above = rows ? rows.getBoundingClientRect().top - y : 0;
      return rows && above > 0 && above < 60 ? spot(rows, g.line, y) : null;
    };
    const place = () => {
      if (!g) return;
      const over = aim(g.lx, g.ly);
      if (JSON.stringify(over) !== JSON.stringify(live.current.drag?.over)) live.current.setDrag((d) => d && { ...d, over });
    };
    /** Дело держат у края списка — список едет дальше; держат на стрелке недели — открывается соседняя. */
    const edge = () => {
      if (g?.mode !== 'drag') return;
      if (g.shift) {
        for (const n of el.querySelectorAll('.leaf-scroll, .weekbody, .weekgrid')) {
          const b = n.getBoundingClientRect();
          if (g.lx < b.left || g.lx > b.right || g.ly < b.top - 6 || g.ly > b.bottom + 40) continue;
          const by = g.ly < b.top + 34 ? -7 : g.ly > b.bottom - 34 ? 7 : 0;
          if (!by) continue;
          const was = n.scrollTop;
          n.scrollTop += by;
          if (n.scrollTop !== was) place();
        }
        const flip = document.elementFromPoint(g.lx, g.ly)?.closest<HTMLElement>('[data-flip]');
        if (!flip) g.wait = 0;
        else if (++g.wait > 38) {
          g.wait = -30;
          live.current.setWeek(add(live.current.week, Number(flip.dataset.flip)));
        }
      }
      requestAnimationFrame(edge);
    };
    /** Захватить указатель: дальше все движения приходят сюда, даже если строка под пальцем перерисуется. */
    const capture = () => {
      try {
        if (g) el.setPointerCapture(g.pointer);
      } catch {
        /* указателя уже нет */
      }
    };
    const lift = () => {
      if (!g?.row || !g.line) return;
      const b = g.row.getBoundingClientRect();
      g.mode = 'drag';
      g.wait = 0;
      g.block = g.row.classList.contains('blk');
      g.grab = g.row.classList.contains('ribbon') ? [20, 14] : [Math.min(g.x - b.left, 330), g.y - b.top];
      capture();
      live.current.commit();
      live.current.setDrag({ line: g.line, w: Math.max(150, Math.min(b.width, 340)), over: null });
      requestAnimationFrame(() => g && ghost(g.lx, g.ly));
      if (g.touch) navigator.vibrate?.(12);
      requestAnimationFrame(edge);
    };

    const down = (e: PointerEvent) => {
      if (e.button || g || !e.isPrimary || !(e.target instanceof Element)) return;
      const desk = live.current;
      const base = { pointer: e.pointerId, touch: e.pointerType !== 'mouse', x: e.clientX, y: e.clientY, lx: e.clientX, ly: e.clientY, grab: [0, 0] as [number, number], wait: 0 };
      const grip = e.target.closest('.blk-grip');
      if (grip) {
        const row = grip.closest<HTMLElement>('[data-id]');
        const line = lineOf(row);
        if (!line) return;
        g = { ...base, row, line, area: 'hours', mode: 'resize', was: line.dur ?? 30, dur: line.dur ?? 30 };
        capture();
        return;
      }
      // Полосу дней и сетку месяца листают пальцем целиком.
      if (e.pointerType !== 'mouse' && e.target.closest('[data-pager]')) {
        g = { ...base, area: 'pager', mode: null, row: null };
        return;
      }
      const row = e.target.closest<HTMLElement>('[data-id]');
      const area = e.target.closest<HTMLElement>('[data-area]') ?? (row?.classList.contains('ribbon') ? row : null);
      // Палец у начала строки браузер относит к значку, поэтому черту можно начать и с него.
      const mark = e.target.closest('.mark');
      if (!area || (!mark && e.target.closest('button, input') && !e.target.closest('.blank, .ribbon'))) return;
      if (row && desk.edit?.id === row.dataset.id) return;
      const line = lineOf(row);
      g = { ...base, row, line, area: area.dataset.area ?? 'week', mode: null };
      g.text = !!row && !!line && g.area === 'list' && line.kind === 'task' && line.state !== 'dropped' && options.current.strike && (!!mark || onText(row, e.clientX));
      if (g.touch && line)
        g.timer = window.setTimeout(() => {
          if (!g || g.mode) return;
          g.held = true;
          lift();
        }, 380);
    };

    const move = (e: PointerEvent) => {
      if (!g || e.pointerId !== g.pointer) return;
      const dx = e.clientX - g.x;
      const dy = e.clientY - g.y;
      g.lx = e.clientX;
      g.ly = e.clientY;
      if (!g.mode) {
        if (Math.hypot(dx, dy) < 7) return;
        window.clearTimeout(g.timer);
        const flat = Math.abs(dx) > Math.abs(dy);
        if (g.area === 'pager') {
          if (!flat) return void (g = null);
          g.mode = 'page';
          capture();
        } else if (g.area === 'list' && flat) {
          g.mode = g.text ? 'strike' : el.querySelector('.datehead .dn') ? 'flip' : null;
          if (!g.mode) return void (g = null);
          if (g.mode === 'strike' && g.row) {
            const box = g.row.querySelector<HTMLElement>('.txt')!;
            const lines = textLines(box.querySelector<HTMLElement>('.t')!);
            const at = box.getBoundingClientRect();
            const y = g.y - at.top;
            g.left = at.left;
            g.api = live.current.strikes.get(g.line!.id);
            g.line1 = lines.reduce<TextLine | undefined>((best, l) => (!best || Math.abs(l.y - y) < Math.abs(best.y - y) ? l : best), undefined);
          }
          capture();
        } else if (!g.touch && g.line) lift();
        else return void (g = null);
      }
      // Повели мышью с листа на шкалу — это уже перенос на час, а не черта.
      if ((g.mode === 'strike' || g.mode === 'flip') && !g.touch && g.line && !g.line.until && document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-hours]')) {
        g.api?.end(false);
        slide(0);
        lift();
      }
      if (g.mode === 'strike' && g.line1) {
        const x = e.clientX - (g.left ?? 0);
        const wide = g.line1.b - g.line1.a;
        const back = dx < 0;
        const p = Math.max(0, Math.min(1, back ? (g.line1.b - x) / wide : (x - g.line1.a) / wide));
        g.api?.live(p, back, g.line1.y);
        g.far = Math.abs(dx) > Math.min(70, wide * 0.45);
      } else if (g.mode === 'flip') slide(dx * 0.45);
      else if (g.mode === 'resize' && g.line) {
        const dur = Math.max(15, Math.round((g.was! + (dy / HOUR) * 60) / 15) * 15);
        if (dur !== g.dur) {
          g.dur = dur;
          stretch(g.line.id, dur);
        }
      } else if (g.mode === 'drag') {
        // Палец чуть дрогнул — это ещё не перенос, а меню.
        if (!g.shift && Math.hypot(dx, dy) < 9) return;
        g.shift = true;
        ghost(e.clientX, e.clientY);
        place();
      }
    };
    /** Дело на шкале тянется за указателем. */
    const stretch = (id: string, dur: number) =>
      el.querySelector<HTMLElement>(`.blk[data-id="${id}"]`)?.style.setProperty('height', `${(Math.max(dur, 30) / 60) * HOUR - 2}px`);
    /** Страница едет за пальцем, пока её перелистывают. */
    const slide = (x: number) => {
      const list = el.querySelector<HTMLElement>('.leaf-scroll');
      if (list) list.style.transform = x ? `translateX(${x}px)` : '';
    };

    const up = (e: PointerEvent) => {
      if (g && e.pointerId === g.pointer) finish(e.clientX, e.type === 'pointercancel');
    };
    const finish = (x: number, cancel: boolean) => {
      if (!g) return;
      window.clearTimeout(g.timer);
      const desk = live.current;
      const was = g;
      g = null;
      if (was.mode) {
        // Отпустили после движения — это не нажатие.
        mute = true;
        window.setTimeout(() => (mute = false), 60);
      }
      const dx = x - was.x;
      if (was.mode === 'strike') {
        const ok = !cancel && !!was.far;
        was.api?.end(ok);
        if (ok && was.line) desk.toggle(was.line.id);
      } else if (was.mode === 'flip') {
        slide(0);
        if (!cancel && Math.abs(dx) > 56) desk.flip(dx < 0 ? 1 : -1);
      } else if (was.mode === 'page') {
        if (!cancel && Math.abs(dx) > 56) desk.page(dx < 0 ? 1 : -1);
      } else if (was.mode === 'resize' && was.line) {
        const dur = was.dur!;
        if (cancel) stretch(was.line.id, was.was!);
        else if (dur !== was.was) void desk.alter(was.line, { dur }, { dur });
      } else if (was.mode === 'drag' && was.line) {
        const over = desk.drag?.over;
        // Дело остаётся бледным на старом месте, пока не встанет на новое: ничего не прыгает.
        if (!cancel && was.shift && over) void desk.drop(was.line, over).finally(() => desk.setDrag(null));
        else desk.setDrag(null);
        el.querySelector('.ghost')?.classList.add('done');
        if (!cancel && was.held && !was.shift) options.current.menu(was.line, dayOf(was.row), was.x, was.y);
      }
    };
    /** Esc — передумали: дело остаётся, где было. */
    const escape = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || !g?.mode) return;
      e.preventDefault();
      e.stopPropagation();
      finish(g.lx, true);
    };

    const click = (e: MouseEvent) => {
      if (mute) {
        e.stopPropagation();
        e.preventDefault();
        mute = false;
        return;
      }
      if (!(e.target instanceof Element)) return;
      // Нажали на текст — пишем с этого места.
      const row = e.target.closest<HTMLElement>('.rows .entry[data-id]');
      if (!row || e.target.closest('button') || !e.target.closest('.txt')) return;
      const desk = live.current;
      const line = lineOf(row);
      const t = row.querySelector<HTMLElement>('.t');
      if (!line || !t || desk.edit?.id === line.id) return;
      focusText(t, e.clientX, e.clientY);
      desk.open(line, dayOf(row));
    };
    const context = (e: MouseEvent) => {
      const row = e.target instanceof Element ? e.target.closest<HTMLElement>('[data-id]') : null;
      if (!row || live.current.edit?.id === row.dataset.id) return;
      e.preventDefault();
      // На телефоне меню открывает долгое нажатие — см. up().
      if (g?.touch || (e as PointerEvent).pointerType === 'touch') return;
      const moved = row.dataset.moved !== undefined;
      const day = dayOf(row);
      const line = moved ? book.linesOf(book.pageOf(day)).find((l) => l.id === row.dataset.id && l.moved) : lineOf(row);
      if (line) options.current.menu(line, day, e.clientX, e.clientY);
    };
    const hold = (e: TouchEvent) => {
      if (g?.mode === 'drag' && e.cancelable) e.preventDefault();
    };

    el.addEventListener('pointerdown', down);
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', up);
    el.addEventListener('pointercancel', up);
    el.addEventListener('click', click, true);
    el.addEventListener('contextmenu', context);
    el.addEventListener('touchmove', hold, { passive: false });
    window.addEventListener('keydown', escape, true);
    return () => {
      el.removeEventListener('pointerdown', down);
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', up);
      el.removeEventListener('pointercancel', up);
      el.removeEventListener('click', click, true);
      el.removeEventListener('contextmenu', context);
      el.removeEventListener('touchmove', hold);
      window.removeEventListener('keydown', escape, true);
    };
  }, [ref, live, options]);
}

/** Время на шкале словами: «16:30». */
export const minText = (min: number) => toTime(min).replace(/^0/, '');
