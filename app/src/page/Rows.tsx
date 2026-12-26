// Строки одной страницы и чистое место под ними: нажали — пишете.
import { useState, type ReactNode } from 'react';
import type { Kind, Line } from '../api';
import { linesOf, usePage } from '../book';
import type { Day } from '../dates';
import { useDeskContext, type Edit } from '../desk';
import { look } from '../looks';
import { Icon } from '../ui';
import { LineRow } from './Line';

/** Строка, которую пишут: цветом, который понятен из её слов. */
export const shown = (line: Line, edit: Edit): Line => (edit.got?.ink ? { ...line, ink: edit.got.ink } : line);

/** Строка, которую пишут, стоит там же, где её начали: под теми же строками, даже если время ставит её в другое место. */
function held(lines: Line[], edit: Edit): Line[] {
  const line = lines.find((l) => l.id === edit.id && !l.moved) ?? edit.draft;
  if (!line) return lines;
  const rest = lines.filter((l) => l !== line);
  const mine = shown(line, edit);
  for (let i = edit.hold.length - 1; i >= 0; i--) {
    const at = rest.findIndex((l) => l.id === edit.hold[i]);
    if (at >= 0) return [...rest.slice(0, at + 1), mine, ...rest.slice(at + 1)];
  }
  return [mine, ...rest];
}

/** Пустые разделы страницы подсказывают, что сюда пишут. */
const HINTS: Record<Kind, [string, string]> = {
  task: ['Чистая страница: нажмите и пишите', 'Новое дело'],
  event: ['Совещание, поезд, командировка…', 'Новое событие'],
  note: ['Просто записать на этот день', 'Новая заметка'],
};

/** `spans` — показывать ли события на несколько дней строками; `fold` — свернуть ли сделанное в одну строку; `part` — только
 * строки этого вида: страница разложена по разделам. */
export function Rows({ day, compact, area, spans = true, fold = false, part }: { day: Day | null; compact?: boolean; area: 'list' | 'week'; spans?: boolean; fold?: boolean; part?: Kind }) {
  const desk = useDeskContext();
  const full = usePage(day);
  const page = desk.show(full);
  const [open, setOpen] = useState(false);
  const edit = desk.edit && desk.edit.day === day ? desk.edit : null;
  // Пока строку пишут, она стоит в том разделе, где её начали, даже если вид уже другой.
  const mine = (l: Line) => !part || (edit?.id === l.id && !l.moved ? edit.part : l.kind) === part;
  const all = page ? [...page.top, ...page.rest].filter(mine) : [];
  const body = edit && page && (!part || edit.part === part) ? held(all, edit) : all;
  const done = fold && !open ? body.filter((l) => l.state === 'done') : [];
  const list = done.length > 1 ? body.filter((l) => l.state !== 'done') : body;
  const over = desk.drag?.over;
  const here = over && over.day === day && over.index !== undefined && over.part === part ? over.index : -1;

  const rows: ReactNode[] = [];
  let i = 0;
  for (const l of list) {
    if (l.id !== desk.drag?.line.id || l.moved) {
      if (i === here) rows.push(<i key="drop" className="drop" />);
      i++;
    }
    rows.push(<LineRow key={l.id} line={l} day={day} compact={compact} />);
  }
  if (here >= i) rows.push(<i key="drop" className="drop" />);
  const long = spans && (!part || part === 'event') ? (page?.spans ?? []) : [];
  const empty = !!page && !body.length && !long.length;
  // Пусто из-за фильтра — страница или раздел не чистые.
  const sifted = empty && linesOf(full).some(mine);
  const [hint, more] = part ? HINTS[part] : [day ? HINTS.task[0] : 'Здесь дела без даты', 'Новая строка'];

  return (
    <div className="rows" data-area={area} data-drop={day ?? 'someday'} data-part={part}>
      <div className="ink-layer">
        {long.map((l) => <LineRow key={l.id} line={l} day={day} compact={compact} />)}
        {rows}
        {done.length > 1 && (
          <button type="button" className="fold" onClick={() => setOpen(true)}>
            <span className="mark still">
              <svg viewBox="0 0 28 28" aria-hidden="true">
                <path d={look().marks.check} />
              </svg>
            </span>
            <span>Сделано {done.length}</span>
            <Icon name="down" size={16} />
          </button>
        )}
      </div>
      <button type="button" className="blank" aria-label={more} onClick={() => desk.add(day, null, part && { kind: part })}>
        <span>{sifted ? 'По этому фильтру здесь ничего нет' : empty ? hint : more}</span>
      </button>
    </div>
  );
}
