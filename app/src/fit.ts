// Как страница помещается на телефоне: крупный шрифт системы, клавиатура, значки строки состояния.
import { isMobileApp } from './api';

/** Во сколько раз система увеличила текст. WebView на Android умножает и размер букв, и междустрочие — даже заданное в
 * пикселях, поэтому строка на линейке без поправки занимала бы больше шага. На компьютере — 1. */
export type TextZoom = { font: number; line: number };

export function textZoom(): TextZoom {
  // На компьютере текст отдельно от окна не увеличивают; `?probe` — измерить и там (для проверок).
  if (!isMobileApp && !new URLSearchParams(location.search).has('probe')) return { font: 1, line: 1 };
  const probe = document.createElement('span');
  probe.textContent = 'оооооооооо';
  probe.style.cssText = 'position:absolute;display:inline-block;visibility:hidden;white-space:nowrap;font:100px/100px serif';
  document.body.append(probe);
  const { width, height } = probe.getBoundingClientRect();
  probe.remove();
  const ctx = document.createElement('canvas').getContext('2d');
  if (!ctx) return { font: 1, line: 1 };
  ctx.font = '100px serif';
  const real = ctx.measureText('оооооооооо').width;
  const near = (x: number) => (Number.isFinite(x) && x > 0.5 && x < 4 ? Math.round(x * 100) / 100 : 1);
  return { font: near(width / real), line: near(height / 100) };
}

/** Клавиатура телефона: страница становится ниже на её высоту (`--kb`), пока пишут, нижняя панель прячется
 * (`.keyboard`). Окно Android уменьшается само (scripts/android-patch.sh), новые WebView — только видимую часть. */
export function watchKeyboard(): () => void {
  const root = document.documentElement;
  const view = window.visualViewport;
  let tall = window.innerHeight;
  let width = window.innerWidth;
  const fit = () => {
    if (window.innerWidth !== width) {
      width = window.innerWidth;
      tall = window.innerHeight;
    }
    tall = Math.max(tall, window.innerHeight);
    const covered = view && Math.abs(view.scale - 1) < 0.01 ? Math.max(0, Math.round(window.innerHeight - view.height - view.offsetTop)) : 0;
    root.style.setProperty('--kb', `${covered}px`);
    const field = document.activeElement instanceof HTMLElement && (document.activeElement.isContentEditable || /^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName));
    const touch = window.matchMedia('(pointer: coarse)').matches;
    root.classList.toggle('keyboard', touch && field && tall - window.innerHeight + covered > 120);
  };
  fit();
  window.addEventListener('resize', fit);
  view?.addEventListener('resize', fit);
  view?.addEventListener('scroll', fit);
  document.addEventListener('focusin', fit);
  document.addEventListener('focusout', fit);
  return () => {
    window.removeEventListener('resize', fit);
    view?.removeEventListener('resize', fit);
    view?.removeEventListener('scroll', fit);
    document.removeEventListener('focusin', fit);
    document.removeEventListener('focusout', fit);
  };
}

/** Значки строки состояния и полосы навигации — тёмные на светлом и наоборот. Android знает только тему телефона, а у
 * «Доски» она своя. `top`, `bottom` — переменные с цветом под ними; мост — scripts/android-patch.sh. */
export function tintBars(top: string, bottom: string): void {
  const bars = (window as { DoskaBars?: { set(darkOnTop: boolean, darkBelow: boolean): void } }).DoskaBars;
  if (!bars) return;
  const style = getComputedStyle(document.documentElement);
  const light = (name: string) => {
    const hex = style.getPropertyValue(name).trim();
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
    return r * 0.3 + g * 0.59 + b * 0.11 > 140;
  };
  bars.set(light(top), light(bottom));
}
