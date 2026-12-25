// Оформления «Доски» и что из них выбрано на этом устройстве. Экраны берут отсюда `look()` — знаки, черту, ручки;
// остальное делают стили по переменным и по меткам на корне страницы.
import { SCHEMES, applyTheme, store, stored, type ThemeMode, type Tokens } from '@primus-fixer/kit/ui';
import { textZoom } from '../fit';
import { board } from './board';
import { paper } from './paper';
import { plain } from './plain';
import type { Look, LookTheme } from './types';

export type { Look, Marks } from './types';
export const LOOKS: Record<string, Look> = { paper, board, plain };

/** Почерк: k — поправка размера (у шрифтов разная высота букв), asc и desc — из самого шрифта, по ним линейка встаёт под
 * буквы, mid — середина строчной буквы, по ней идёт черта. */
type Hand = { name: string; css: string; k: number; asc: number; desc: number; mid: number };
export const HANDS: Record<string, Hand> = {
  caveat: { name: 'Caveat', css: "'Caveat'", k: 1, asc: 0.96, desc: 0.3, mid: 0.15 },
  bad: { name: 'Bad Script', css: "'Bad Script', 'Caveat'", k: 0.79, asc: 1.324, desc: 0.648, mid: 0.13 },
  marck: { name: 'Marck Script', css: "'Marck Script', 'Caveat'", k: 0.92, asc: 0.864, desc: 0.385, mid: 0.09 },
};
export const PRINT: Hand = { name: 'Golos Text', css: "'Golos Text', 'Segoe UI', Roboto, Arial, sans-serif", k: 1, asc: 0.98, desc: 0.22, mid: 0.115 };
export const PRINT_SIZE = 15;
/** Крупнее буквы не помещаются на линейку в 44 пикселя (для Caveat; у других — с их поправкой). */
export const MAX_HAND = 33;
/** Во сколько раз крупный шрифт телефона увеличивает рамку страницы — дату, полосу дней, панели: места у неё в обрез… */
const MAX_FRAME = 1.25;
/** …и часы у поля и нижнюю панель: там его ещё меньше. */
const MAX_TIGHT = 1.12;
const round = (x: number) => String(Math.round(x * 1000) / 1000);

export const SIZES: [string, string][] = [
  ['0.88', 'Мельче'],
  ['1', 'Обычный'],
  ['1.14', 'Крупнее'],
];

/** Что выбрано в «Виде» — у каждого устройства своё. */
export type LookPrefs = { look: string; mode: ThemeMode; paper: string; hand: string; size: string; scheme: string };
const KEYS: [keyof LookPrefs, string][] = [
  ['look', 'paper'],
  ['mode', 'system'],
  ['paper', 'line'],
  ['hand', 'caveat'],
  ['size', '1'],
  ['scheme', 'shield'],
];

export function loadPrefs(): LookPrefs {
  const p = Object.fromEntries(KEYS.map(([k, or]) => [k, stored(`doska.${k}`, or)])) as LookPrefs;
  // Выбранного оформления или почерка в этой версии нет — обычные.
  if (!LOOKS[p.look]) p.look = 'paper';
  if (!HANDS[p.hand]) p.hand = 'caveat';
  if (!SIZES.some(([s]) => s === p.size)) p.size = '1';
  return p;
}

/** Цвета оформления: свои или из расцветки kit. */
export function lookColours(p: LookPrefs, theme: 'light' | 'dark'): LookTheme {
  const flat = (SCHEMES[p.scheme] ?? SCHEMES.shield)[theme];
  return (
    LOOKS[p.look][theme] ?? {
      ui: flat,
      page: { ...flat, rule: flat.line, margin: 'transparent', red: flat.work, glow: 'transparent', edge: flat.line, shade: 'transparent' },
    }
  );
}

/** Цвета и почерк оформления переменными стилей: рамка — под именами kit, страница — `page-…`. */
export function lookTokens(p: LookPrefs, theme: 'light' | 'dark'): Tokens {
  const look = LOOKS[p.look];
  const own = lookColours(p, theme);
  const hand = look.hand ? HANDS[p.hand] : PRINT;
  const zoom = textZoom();
  // Система телефона увеличивает текст сама; почерку оставляем столько, сколько помещается на линейку.
  const size = look.hand ? Math.min(look.hand.size * Number(p.size) * zoom.font, MAX_HAND) * hand.k : PRINT_SIZE * zoom.font;
  const frame = Math.min(zoom.font, MAX_FRAME);
  const tight = Math.min(zoom.font, MAX_TIGHT);
  return {
    ...own.ui,
    ...Object.fromEntries(Object.entries(own.page).map(([k, v]) => [`page-${k}`, v])),
    'page-font': hand.css,
    // Что написать в стилях и что из этого выйдет на экране: разница — увеличение текста системой.
    'page-size': `${(size / zoom.font).toFixed(1)}px`,
    'page-real': `${size.toFixed(1)}px`,
    'page-lz': String(zoom.line),
    'page-z': String(zoom.font),
    'page-f': round(frame / zoom.font),
    'page-ft': round(tight / zoom.font),
    'page-fl': round(frame / zoom.line),
    'page-k': round((hand.k * frame) / zoom.font),
    'page-kt': round((hand.k * tight) / zoom.font),
    'page-weight': String(look.hand?.weight ?? 400),
    'page-asc': String(hand.asc),
    'page-desc': String(hand.desc),
    'page-mid': String(hand.mid),
    'page-stroke': `${look.stroke.width}px`,
    'page-mark': String(look.mark),
  };
}

let current: Look = paper;
let version = 0;
/** Включённое оформление. */
export const look = () => current;
/** Меняется вместе с видом: по нему черта и линейка понимают, что буквы стали другими. */
export const lookVersion = () => version;

/** Применяет выбранное: сразу, без перезапуска. Возвращает, какая тема вышла. */
export function applyLook(p: LookPrefs): 'light' | 'dark' {
  for (const [k] of KEYS) store(`doska.${k}`, p[k]);
  current = LOOKS[p.look];
  version++;
  const root = document.documentElement;
  for (const id of Object.keys(LOOKS)) root.classList.toggle(`look-${id}`, id === p.look);
  root.dataset.paper = current.papers ? (current.papers[p.paper] ? p.paper : 'line') : 'none';
  root.toggleAttribute('data-byhand', !!current.byHand);
  root.toggleAttribute('data-large', textZoom().font > 1.15);
  return applyTheme({ light: lookTokens(p, 'light'), dark: lookTokens(p, 'dark') }, p.mode);
}
