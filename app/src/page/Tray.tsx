// Полочка под страницей: ручка в руке, а пока пишут — вид строки, время, главное, другой день, «Подробнее» и то, что
// понято из слов.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Ink, Kind, Part, Read } from '../api';
import * as book from '../book';
import { clock, toMin, toTime } from '../dates';
import { useDeskContext } from '../desk';
import { look } from '../looks';
import { Icon, Seg } from '../ui';
import { keepFocus } from './Line';
import { shown } from './Rows';

const INK: Record<Ink, string> = { own: 'личное', work: 'рабочее' };
export const KINDS: [Kind, string][] = [
  ['task', 'Дело'],
  ['event', 'Событие'],
  ['note', 'Заметка'],
];

const Pen = () => (
  <svg viewBox="0 0 88 16" aria-hidden="true">
    <path className="p-nib" d="M2 8 16 3.4v9.2z" />
    <rect className="p-grip" x="15" y="3" width="13" height="10" rx="2" />
    <rect className="p-body" x="27" y="2" width="58" height="12" rx="4" />
    <path className="p-clip" d="M52 4.6h25" />
  </svg>
);
const Chalk = () => (
  <svg viewBox="0 0 88 16" aria-hidden="true">
    <path className="p-body" d="M5.5 2.2h76a3 3 0 0 1 3 3v5.6a3 3 0 0 1-3 3h-74C3 13.8 2 11.6 2.6 9.4L4 4.2a2.6 2.6 0 0 1 1.5-2z" />
    <path className="p-clip" d="M12 5.2h64" />
  </svg>
);

/** Понятое из строки: нажали — слова остаются текстом, а подсказанный цвет не меняется. `reasons` — места хватает сказать и
 * почему. */
export function Got({ got, bare, reasons, onRefuse }: { got: Read; bare: boolean; reasons: boolean; onRefuse: (p: Part) => void }) {
  return (
    <div className="got" role="group" aria-label="Понято из строки">
      <span className="small">{bare ? 'А что сделать?' : 'Понято:'}</span>
      {got.parts.map((p) => {
        const why = p.why && `по слову «${p.why}»`;
        const undo = why ? 'не менять цвет' : 'оставить текстом';
        return (
          <button
            key={`${p.what} ${p.label}`}
            type="button"
            className={`tag ${p.what === 'ink' ? got.ink : 'own'}`}
            title={why ? `${why}. Нажмите, чтобы ${undo}` : `Нажмите, чтобы ${undo}`}
            aria-label={`${[p.label, why].filter(Boolean).join(', ')}: ${undo}`}
            onClick={() => onRefuse(p)}
          >
            <span>{p.label}</span>
            {why && reasons && <span className="why">{why}</span>}
            <Icon name="x" size={14} stroke={2} />
          </button>
        );
      })}
    </div>
  );
}

/** Ручка в руке: две ручки, два мелка или обычный переключатель kit. */
export function Pens({ ink, onPick }: { ink: Ink; onPick: (ink: Ink) => void }) {
  const { pens } = look();
  if (!pens)
    return (
      <Seg
        small
        label="Чем писать"
        value={ink}
        options={[
          ['own', 'Личное', 'own'],
          ['work', 'Рабочее', 'work'],
        ]}
        onChange={onPick}
      />
    );
  return (
    <div className="pens" role="group" aria-label="Чем писать">
      {(['own', 'work'] as Ink[]).map((k) => (
        <button key={k} type="button" className={`pen ${k}${ink === k ? ' on' : ''}`} aria-pressed={ink === k} onClick={() => onPick(k)}>
          {pens === 'pen' ? <Pen /> : <Chalk />}
          <span>{INK[k]}</span>
        </button>
      ))}
    </div>
  );
}

/** Времена на выбор: с 7:00 до 22:30 по полчаса. */
const TIMES = ['', ...Array.from({ length: 32 }, (_, i) => toTime(420 + i * 30))];

export function Tray() {
  const desk = useDeskContext();
  const { edit } = desk;
  const mine = edit ? (edit.draft ?? book.linesOf(book.pageOf(edit.day)).find((l) => l.id === edit.id && !l.moved)) : undefined;
  const line = mine && edit ? shown(mine, edit) : undefined;
  const ink = line ? line.ink : desk.pen;
  const [pane, setPane] = useState<'time' | 'kind' | null>(null);
  useEffect(() => setPane(null), [edit?.id]);
  // Выбор времени открывается там, где оно нужно: на времени дела, иначе — на ближайшем получасе.
  const times = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = times.current;
    if (pane !== 'time' || !el || !line) return;
    const near = toMin(line.time ?? (line.day === desk.today && desk.now ? desk.now.time : '09:00'));
    const chip = el.children[Math.min(TIMES.filter((t) => !t || toMin(t) < near).length, TIMES.length - 1)];
    const [a, b] = [el.getBoundingClientRect(), chip.getBoundingClientRect()];
    el.scrollLeft += b.left + b.width / 2 - a.left - a.width / 2;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pane]);
  // Дела без дня лежат рядом с неделей: отсюда их ставят на день, сюда же возвращают.
  const undated = desk.wide && desk.tab === 'week' && !line;

  const tool = (name: string, label: string, onClick: () => void, on?: boolean, off?: boolean) => (
    <button type="button" className={`tool${on ? ' on' : ''}`} aria-label={label} title={label} aria-pressed={on} disabled={off} onClick={onClick}>
      <Icon name={name} stroke={name === 'more' ? 3 : 1.75} style={name === 'star' && on ? { fill: 'currentColor' } : undefined} />
    </button>
  );
  const kind = (k: Kind) => {
    desk.change({ kind: k });
    setPane(null);
  };
  const time = (t: string) => {
    desk.change({ time: t || null, zoned: null });
    setPane(null);
  };

  return (
    <div className={`tray${line ? ' busy' : ''}`} onMouseDown={keepFocus}>
      {line && !!edit?.got?.parts.length && <Got got={edit.got} bare={edit.bare} reasons={desk.wide} onRefuse={desk.refuse} />}
      {line && pane === 'time' && (
        <div className="times" role="group" aria-label="Время" ref={times}>
          {TIMES.map((t) => (
            <button key={t} type="button" className={`chip num${(line.time ?? '') === t ? ' sel' : ''}`} aria-pressed={(line.time ?? '') === t} onClick={() => time(t)}>
              {t ? clock(t) : 'без времени'}
            </button>
          ))}
        </div>
      )}
      {line && pane === 'kind' && (
        <div className="times kinds" role="group" aria-label="Вид строки">
          {KINDS.map(([k, l]) => (
            <button key={k} type="button" className={`chip${line.kind === k ? ' sel' : ''}`} aria-pressed={line.kind === k} onClick={() => kind(k)}>
              {l}
            </button>
          ))}
        </div>
      )}
      <div className="tray-row">
        <Pens ink={ink} onPick={desk.setInk} />
        {line ? (
          <div className="tools">
            {desk.wide ? (
              <div className="kinds">
                <Seg small label="Вид строки" value={line.kind} options={KINDS} onChange={kind} />
              </div>
            ) : (
              tool(line.kind, `Вид строки: ${KINDS.find(([k]) => k === line.kind)![1].toLowerCase()}`, () => setPane(pane === 'kind' ? null : 'kind'))
            )}
            {tool('clock', 'Время', () => setPane(pane === 'time' ? null : 'time'), !!line.time, !line.day)}
            {tool('star', 'Главное', () => desk.star(line.id, !line.top), !!line.top, line.kind !== 'task' || !line.day)}
            {tool('calendar', 'На другой день', () => desk.pickDay(line.id), undefined, edit!.empty)}
            {tool('more', 'Подробнее', () => desk.openSheet({ type: 'card', id: line.id }), undefined, edit!.empty)}
          </div>
        ) : undated ? (
          <Undated />
        ) : (
          <>
            <span className="hint small">{desk.wide ? 'Нажмите на пустую строку и пишите. Можно сразу с датой: «завтра в 15 кино»' : 'Нажмите на строку и пишите'}</span>
            {!desk.wide && (
              <button type="button" className="tool add" aria-label="Новая строка" onClick={desk.addHere}>
                <Icon name="plus" size={24} stroke={2} />
              </button>
            )}
          </>
        )}
      </div>
    </div>
  );
}

function Undated() {
  const desk = useDeskContext();
  const list = book.linesOf(desk.show(book.usePage(null)));
  return (
    <div className="undated" data-area="week" data-drop="someday">
      <span className="small">Без дня</span>
      {list.slice(0, 3).map((l) => (
        <span key={l.id} className={`slip entry ${l.ink}${desk.drag?.line.id === l.id ? ' lifted' : ''}`} data-id={l.id} title={`${l.text} — перетащите на день`}>
          <span className="t">{l.text}</span>
        </span>
      ))}
      {list.length > 3 && (
        <button type="button" className="link-btn small" onClick={() => desk.go('someday')}>
          ещё {list.length - 3}
        </button>
      )}
    </div>
  );
}
