// Оформление для того, что рисуется без окна «Доски», — виджетов и строки ввода поверх главного экрана телефона. Рисует их
// Kotlin (plugins/day-bg, Style.kt), а настройки те же, что у страницы: новое оформление появляется и там само.
import { HANDS, LOOKS, MAX_HAND, PRINT, PRINT_SIZE, lookColours, type LookPrefs } from './index';

/** Цвет стилей — как его читает Android: «#AARRGGBB». */
export function argb(css: string): string {
  const hex = (n: number) => Math.round(n).toString(16).padStart(2, '0').toUpperCase();
  const long = /^#([0-9a-f]{6})$/i.exec(css);
  if (long) return `#FF${long[1].toUpperCase()}`;
  const parts = /^rgba?\(([^)]+)\)$/.exec(css)?.[1].split(',').map(Number);
  if (!parts || parts.some(Number.isNaN)) return '#00000000';
  const [r, g, b, a = 1] = parts;
  return `#${hex(a * 255)}${hex(r)}${hex(g)}${hex(b)}`;
}

/** `guess` — подсказывать ли личное и рабочее по словам. */
export function outsideStyle(p: LookPrefs, guess: boolean): string {
  const look = LOOKS[p.look];
  const hand = look.hand ? HANDS[p.hand] : PRINT;
  const theme = (t: 'light' | 'dark') => {
    const { ui, page } = lookColours(p, t);
    const all = { ownBg: ui.ownBg, workBg: ui.workBg, ...page, ...Object.fromEntries(Object.entries(ui).map(([k, v]) => [`ui-${k}`, v])) };
    return Object.fromEntries(Object.entries(all).map(([k, v]) => [k, argb(v)]));
  };
  return JSON.stringify({
    mode: p.mode,
    byHand: !!look.byHand,
    pens: look.pens ?? '',
    paper: look.papers ? (look.papers[p.paper] ? p.paper : 'line') : 'none',
    hand: {
      font: look.hand ? p.hand : 'golos',
      size: look.hand ? look.hand.size * Number(p.size) : PRINT_SIZE,
      // Крупнее не помещается: почерк — на линейку, печатный — рядом с часами.
      max: look.hand ? MAX_HAND : 22,
      weight: look.hand?.weight ?? 400,
      k: hand.k,
      asc: hand.asc,
      desc: hand.desc,
      mid: hand.mid,
    },
    marks: look.marks,
    mark: look.mark,
    stroke: look.stroke.width,
    guess,
    light: theme('light'),
    dark: theme('dark'),
  });
}
