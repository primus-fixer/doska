// Привычки и снимки, с которыми открывается демо в браузере. Снимки рисуются на месте, когда их попросили.
import type { Count, NewHabit, Often, Photo } from './api';
import { add, diff, weekday, type Day } from './dates';

/* ---------- Привычки ---------- */

export type HabitRow = NewHabit & { id: string; from: Day; until: Day | null; marks: Count[]; gone?: number };

const EVERY = [1, 2, 3, 4, 5, 6, 7];
/** Отметки «как в жизни»: с этой долей, одни и те же при каждом открытии. Где считают — не вышло, так сколько-то сделано. */
function lived(from: Day, to: Day, often: Often, share: number, seed: number, of: number): Count[] {
  let h = seed;
  const next = () => {
    h = Math.imul(h ^ (h >>> 15), 2246822507) + 0x6d2b79f5;
    const t = Math.imul(h ^ (h >>> 13), 3266489909);
    return ((t ^ (t >>> 16)) >>> 0) / 4294967296;
  };
  return Array.from({ length: diff(from, to) + 1 }, (_, i) => add(from, i)).flatMap((day) => {
    const [ok, some] = [next() < share, next()];
    if ('days' in often && !often.days.includes(weekday(day) + 1)) return [];
    const n = ok ? of : Math.floor(some * of);
    return n ? [{ day, n, of }] : [];
  });
}

export function sampleHabits(now: Day): HabitRow[] {
  const from = add(now, -80);
  const row = (n: number, text: string, often: Often, share: number, more: Partial<HabitRow> = {}): HabitRow => ({
    id: `00000000000001${n.toString(16).padStart(2, '0')}`,
    text,
    ink: 'own',
    often,
    remind: null,
    goal: null,
    from,
    until: null,
    marks: lived(from, add(now, -1), often, share, n * 7919, more.goal?.n ?? 1),
    ...more,
  });
  const list = [
    row(1, 'Зарядка', { days: EVERY }, 0.74),
    row(2, 'Вода', { days: EVERY }, 0.86, { remind: '16:00', goal: { n: 8, unit: 'стаканов', step: 1 } }),
    row(3, 'Читать', { days: EVERY }, 0.62, { goal: { n: 20, unit: 'страниц', step: 5 } }),
    row(4, 'Английский', { days: [1, 3, 5] }, 0.8),
    row(5, 'Прогулка', { times: 4 }, 0.5),
    row(6, 'Разобрать почту', { days: [1, 2, 3, 4, 5] }, 0.9, { ink: 'work' }),
  ];
  // Сегодня уже что-то сделано.
  list[1].marks.push({ day: now, n: 3, of: 8 });
  list[5].marks.push({ day: now, n: 1, of: 1 });
  return list;
}

/* ---------- Снимки ---------- */

const W = 1200;
const H = 900;
type Draw = (c: CanvasRenderingContext2D) => void;

const fill = (c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, color: string | CanvasGradient, r = 0) => {
  c.fillStyle = color;
  c.beginPath();
  c.roundRect(x, y, w, h, r);
  c.fill();
};
const shade = (c: CanvasRenderingContext2D, x0: number, y0: number, x1: number, y1: number, ...stops: string[]) => {
  const g = c.createLinearGradient(x0, y0, x1, y1);
  stops.forEach((s, i) => g.addColorStop(i / (stops.length - 1), s));
  return g;
};
const soft = (c: CanvasRenderingContext2D, blur: number, y: number, a = 0.35) => Object.assign(c, { shadowColor: `rgba(0,0,0,${a})`, shadowBlur: blur, shadowOffsetY: y });
const plain = (c: CanvasRenderingContext2D) => Object.assign(c, { shadowColor: 'transparent', shadowBlur: 0, shadowOffsetY: 0 });

/** Шкаф: дверь открыта, рейки с клеммами и провода. */
const cabinet: Draw = (c) => {
  fill(c, 0, 0, W, H, shade(c, 0, 0, W, H, '#aeb4b4', '#8d9494', '#6c7373'));
  soft(c, 60, 24, 0.5);
  fill(c, 190, 40, 760, 900, shade(c, 190, 0, 950, 0, '#dcdcd4', '#c9c9c0', '#b3b3aa'), 8);
  plain(c);
  fill(c, 232, 84, 676, 860, shade(c, 0, 84, 0, 900, '#e9e8df', '#d5d4ca'), 4);
  for (const [y, n, h] of [
    [120, 7, 190],
    [380, 24, 120],
    [590, 24, 120],
    [780, 24, 120],
  ]) {
    fill(c, 250, y + h / 2 - 11, 640, 22, shade(c, 0, y, 0, y + h, '#c7cbcc', '#8f9596'));
    const w = 620 / n;
    for (let i = 0; i < n; i++) {
      const x = 262 + i * w;
      soft(c, 8, 4);
      if (n < 10) {
        fill(c, x, y, w - 10, h, shade(c, x, y, x + w, y + h, '#4a5257', '#2f363a'), 6);
        plain(c);
        fill(c, x + 10, y + 16, w - 30, 46, i % 3 ? '#9fb7a4' : '#b9cf9a', 3);
        fill(c, x + 14, y + 80, 9, 9, i % 2 ? '#6fd08a' : '#e2b54e', 5);
        fill(c, x + 14, y + 104, w - 38, 6, '#6b757a');
        fill(c, x + 14, y + 122, w - 52, 6, '#6b757a');
      } else {
        fill(c, x, y, w - 3, h, i % 8 === 7 ? '#7fa650' : i % 8 === 6 ? '#5c7ea3' : '#a9aca6', 2);
        plain(c);
        fill(c, x + 4, y + 12, w - 11, 12, '#54585a', 6);
        fill(c, x + 4, y + h - 24, w - 11, 12, '#54585a', 6);
        fill(c, x + 5, y + h / 2 - 9, w - 13, 18, '#f3f2ea', 1);
      }
    }
  }
  plain(c);
  c.lineWidth = 5;
  c.lineCap = 'round';
  ['#1f2224', '#b33a2f', '#2f5f9e', '#1f2224', '#c9a227', '#1f2224', '#2f5f9e', '#b33a2f', '#1f2224', '#4c8a3e'].forEach((color, i) => {
    const x = 300 + i * 62;
    c.strokeStyle = color;
    c.beginPath();
    c.moveTo(x, 308);
    c.bezierCurveTo(x + 8, 350, x + (i % 2 ? 40 : -34), 344, x + (i % 2 ? 22 : -14), 386);
    c.moveTo(x + 14, 500);
    c.bezierCurveTo(x + 40, 560, x - 40, 540, x - 6, 592);
    c.stroke();
  });
};

/** Клеммник крупно: номера и провода. */
const strip: Draw = (c) => {
  fill(c, 0, 0, W, H, shade(c, 0, 0, 0, H, '#c9c7bb', '#a6a498'));
  fill(c, 0, 400, W, 70, shade(c, 0, 400, 0, 470, '#dfe3e4', '#8a9193'));
  for (let i = 0; i < 9; i++) {
    const x = 40 + i * 126;
    soft(c, 18, 10, 0.45);
    fill(c, x, 210, 116, 450, shade(c, x, 0, x + 116, 0, '#b9bcb6', '#9a9d97', '#83867f'), 8);
    plain(c);
    fill(c, x + 24, 250, 68, 68, shade(c, 0, 250, 0, 318, '#33383a', '#5b6265'), 34);
    fill(c, x + 30, 280, 56, 8, '#c3c8c9', 4);
    fill(c, x + 24, 552, 68, 68, shade(c, 0, 552, 0, 620, '#33383a', '#5b6265'), 34);
    fill(c, x + 30, 582, 56, 8, '#c3c8c9', 4);
    fill(c, x + 14, 392, 88, 86, '#f4f3ea', 4);
    c.fillStyle = '#26292b';
    c.font = '600 54px "Golos Text", sans-serif';
    c.textAlign = 'center';
    c.fillText(String(i + 12), x + 58, 454);
    c.strokeStyle = ['#23272a', '#a83429', '#2c5a96', '#23272a', '#c49c22', '#23272a', '#3f7d35', '#23272a', '#a83429'][i];
    c.lineWidth = 30;
    c.beginPath();
    c.moveTo(x + 58, 214);
    c.bezierCurveTo(x + 58, 120, x + 40 + (i % 3) * 14, 90, x + 60, -20);
    c.stroke();
    if (i % 3 === 1) continue;
    c.beginPath();
    c.moveTo(x + 58, 656);
    c.bezierCurveTo(x + 60, 760, x + 30, 800, x + 52, 930);
    c.stroke();
  }
};

/** Коробка на столе с наклейкой. */
const parcel: Draw = (c) => {
  fill(c, 0, 0, W, H, shade(c, 0, 0, W, H, '#8a5a35', '#6f4527', '#553318'));
  c.globalAlpha = 0.16;
  for (let i = 0; i < 46; i++) fill(c, 0, i * 20, W, 2 + (i % 4), i % 3 ? '#3a2110' : '#c79a6a');
  c.globalAlpha = 1;
  c.save();
  c.translate(600, 460);
  c.rotate(-0.07);
  soft(c, 70, 34, 0.6);
  fill(c, -400, -290, 800, 580, shade(c, -400, -290, 400, 290, '#cda36c', '#bd905a', '#a67a46'), 6);
  plain(c);
  fill(c, -60, -290, 120, 580, 'rgba(236,214,170,.55)');
  soft(c, 10, 4, 0.3);
  fill(c, -330, -200, 470, 330, '#f7f6f1', 4);
  plain(c);
  c.fillStyle = '#22262a';
  c.font = '700 64px "Golos Text", sans-serif';
  c.textAlign = 'left';
  c.fillText('№ 4417', -300, -126);
  c.font = '400 30px "Golos Text", sans-serif';
  c.fillText('Пункт выдачи, до 20:00', -300, -76);
  c.fillText('Хранение до 28 декабря', -300, -34);
  let x = -300;
  for (let i = 0; x < 100; i++) {
    const w = 3 + ((i * 7) % 5) * 2;
    if (i % 2 === 0) c.fillRect(x, 0, w, 100);
    x += w;
  }
  c.restore();
};

const DRAW: Record<string, Draw> = { cabinet, strip, parcel };

const made = new Map<string, string>();

/** Как снято телефоном: свет сбоку, по краям темнее, зерно. */
function shoot(draw: Draw): HTMLCanvasElement {
  const el = document.createElement('canvas');
  el.width = W;
  el.height = H;
  const c = el.getContext('2d')!;
  draw(c);
  const light = c.createRadialGradient(420, 300, 120, 600, 450, 860);
  light.addColorStop(0, 'rgba(255,248,230,.20)');
  light.addColorStop(0.55, 'rgba(0,0,0,0)');
  light.addColorStop(1, 'rgba(0,0,0,.42)');
  c.fillStyle = light;
  c.fillRect(0, 0, W, H);
  const px = c.getImageData(0, 0, W, H);
  let s = 7;
  for (let i = 0; i < px.data.length; i += 4) {
    s = (Math.imul(s, 1103515245) + 12345) & 0x7fffffff;
    const n = ((s >> 16) % 15) - 7;
    px.data[i] += n;
    px.data[i + 1] += n;
    px.data[i + 2] += n;
  }
  c.putImageData(px, 0, 0);
  return el;
}

/** Снимок по номеру: `cabinet` — целиком, `cabinet-s` — уменьшенный. */
export function samplePhoto(id: string): string | null {
  const [name, small] = id.split('-');
  if (!DRAW[name]) return null;
  if (!made.has(id)) {
    const full = shoot(DRAW[name]);
    const mini = document.createElement('canvas');
    mini.width = 320;
    mini.height = 240;
    mini.getContext('2d')!.drawImage(full, 0, 0, 320, 240);
    made.set(name, full.toDataURL('image/jpeg', 0.8));
    made.set(`${name}-s`, mini.toDataURL('image/jpeg', 0.8));
  }
  return made.get(small ? `${name}-s` : name)!;
}

/** Фото к строкам демо. */
export const sample = (...names: string[]): Photo[] => names.map((name) => ({ id: name, photo: name, small: `${name}-s`, w: W, h: H, size: 240_000 }));
