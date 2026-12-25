// Строка страницы: поле с часами, знак, текст с чертой, справа — остальное. Пишут прямо в ней.
import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent } from 'react';
import type { Line as Data } from '../api';
import * as book from '../book';
import { brief, clock, dayMonth, diff, toMin, zoneTime, type Day } from '../dates';
import { useDeskContext, type Desk } from '../desk';
import { look } from '../looks';
import { remindText } from '../remind';
import { Icon } from '../ui';
import { Thumb } from './Photos';
import { Strike } from './Strike';

/** Кнопка не забирает фокус у строки, в которой пишут. */
export const keepFocus = (e: MouseEvent) => e.preventDefault();

/** Что значит знак: событие и заметку не отмечают, поэтому по нажатию «Доска» говорит, что это. */
const SIGNS = {
  event: 'Событие — его не отмечают',
  note: 'Заметка — просто запись на этот день',
  moved: 'Дело перенесли: справа — куда',
};

/** Знак слева: у дела — кнопка, у события, заметки и следа — просто рисунок. */
export function MarkButton({ line, onToggle }: { line: Data; onToggle: () => void }) {
  const desk = useDeskContext();
  const m = look().marks;
  const on = line.state === 'done';
  if (line.kind !== 'task' || line.moved) {
    const [d, cls] = line.moved ? [m.arrow, 'arrow'] : line.kind === 'note' ? [m.dash, 'note'] : [m.event, 'event'];
    const said = SIGNS[line.moved ? 'moved' : line.kind === 'note' ? 'note' : 'event'];
    return (
      <span className="mark still" title={said} onMouseDown={keepFocus} onClick={() => desk.say(said)}>
        <svg viewBox="0 0 28 28" aria-hidden="true">
          <path className={cls} d={d} />
        </svg>
      </span>
    );
  }
  return (
    <button type="button" className={`mark${on ? ' on' : ''}`} aria-pressed={on} aria-label={`${line.state ? 'Снять отметку' : 'Отметить'}: ${line.text || 'новое дело'}`} onMouseDown={keepFocus} onClick={onToggle}>
      <svg viewBox="0 0 28 28" aria-hidden="true">
        <path className="ring" d={m.ring} />
        {on && <path className="tick" d={m.check} />}
        {line.state === 'dropped' && <path className="tick" d={m.cross} />}
      </svg>
    </button>
  );
}

/** Время прошло, а дело не отмечено. */
function isLate(l: Data, desk: Desk): boolean {
  if (l.kind !== 'task' || l.state || l.moved || !l.time || l.day !== desk.today || !desk.now) return false;
  const start = desk.now.start * 60;
  const rank = (min: number) => (min - start + 1440) % 1440;
  return rank(toMin(l.time)) + (l.dur ?? 0) < rank(toMin(desk.now.time));
}

/** Ставит курсор: в место нажатия или в конец. */
export function focusText(el: HTMLElement, x?: number, y?: number) {
  el.setAttribute('contenteditable', 'plaintext-only');
  if (!el.isContentEditable) el.setAttribute('contenteditable', 'true');
  el.focus({ preventScroll: true });
  let range: Range | null = null;
  if (x !== undefined && y !== undefined) {
    const p = document.caretPositionFromPoint?.(x, y);
    if (p) {
      range = document.createRange();
      range.setStart(p.offsetNode, p.offset);
    } else range = document.caretRangeFromPoint?.(x, y) ?? null;
    if (range && !el.contains(range.startContainer)) range = null;
  }
  if (!range) {
    range = document.createRange();
    range.selectNodeContents(el);
    range.collapse(false);
  }
  const sel = getSelection();
  sel?.removeAllRanges();
  sel?.addRange(range);
}

/** Список, который прокручивается вместе со строкой. */
function listOf(el: HTMLElement): HTMLElement | null {
  let p = el.parentElement;
  while (p && !/auto|scroll/.test(getComputedStyle(p).overflowY)) p = p.parentElement;
  return p;
}

/** Найденная строка встаёт посередине списка. */
function center(el: HTMLElement) {
  const list = listOf(el);
  if (!list) return;
  const a = el.getBoundingClientRect();
  const b = list.getBoundingClientRect();
  list.scrollTop += a.top + a.height / 2 - b.top - b.height / 2;
}

/** Строка, в которой пишут, не прячется под панелью: список подвигается сам, страница вокруг — нет. */
function reveal(el: HTMLElement) {
  const list = listOf(el);
  if (!list) return;
  const a = el.getBoundingClientRect();
  const b = list.getBoundingClientRect();
  if (a.bottom > b.bottom - 6) list.scrollTop += a.bottom - b.bottom + 10;
  else if (a.top < b.top) list.scrollTop -= b.top - a.top + 6;
}

export function LineRow({ line, day, compact }: { line: Data; day: Day | null; compact?: boolean }) {
  const desk = useDeskContext();
  const text = useRef<HTMLSpanElement>(null);
  const editing = desk.edit?.id === line.id && desk.edit.day === day && !line.moved;
  const small = compact && desk.wide;
  const found = desk.flash === line.id && !line.moved;
  useEffect(() => {
    if (found && text.current) center(text.current);
  }, [found]);

  // Текст ставится руками: пока в строке пишут, экран его не трогает. Дописали — курсор уходит чуть позже, а понятые
  // слова исчезают сразу.
  useLayoutEffect(() => {
    const el = text.current;
    if (!el) return;
    const here = editing && document.activeElement === el;
    if (!here && el.textContent !== line.text) el.textContent = line.text;
    if (editing && !here) focusText(el);
  }, [line.text, editing]);
  useEffect(() => {
    const el = text.current;
    if (!el) return;
    // Прежняя строка перестаёт быть полем только после того, как курсор ушёл в новую: клавиатура телефона не прячется.
    if (!editing && el.isContentEditable) el.removeAttribute('contenteditable');
    if (editing) reveal(el);
  }, [editing]);
  // Выехала клавиатура телефона или «Понято» — страница стала ниже; текст перешёл на вторую линейку — строка выше.
  useEffect(() => {
    const el = text.current;
    const list = editing && el && listOf(el);
    if (!list) return;
    const ro = new ResizeObserver(() => reveal(el));
    ro.observe(list);
    ro.observe(el);
    return () => ro.disconnect();
  }, [editing]);

  const step = (n: number, from: HTMLElement): boolean => {
    const list = [...document.querySelectorAll<HTMLElement>('.rows .entry[data-id]:not(.gone) .t')];
    const next = list[list.indexOf(from) + n]?.closest<HTMLElement>('[data-id]')?.dataset.id;
    const other = next && book.find(next);
    if (!other) return false;
    desk.open(other, day);
    return true;
  };
  const keys = (e: KeyboardEvent<HTMLElement>) => {
    if (e.nativeEvent.isComposing) return;
    const el = e.currentTarget;
    if (e.key === 'Enter') {
      e.preventDefault();
      desk.enter(line.id);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      el.blur();
    } else if (e.key === 'Backspace' && !el.textContent) {
      e.preventDefault();
      if (!step(-1, el)) el.blur();
    } else if ((e.key === 'ArrowUp' && step(-1, el)) || (e.key === 'ArrowDown' && step(1, el))) e.preventDefault();
  };
  // На телефоне Enter приходит не клавишей, а вставкой перевода строки.
  useEffect(() => {
    const el = text.current;
    if (!el || !editing) return;
    const f = (e: InputEvent) => {
      if (!/insertParagraph|insertLineBreak/.test(e.inputType)) return;
      e.preventDefault();
      desk.enter(line.id);
    };
    el.addEventListener('beforeinput', f);
    return () => el.removeEventListener('beforeinput', f);
  });

  const starts = !line.until || line.day === day;
  const span = line.until && line.day && day ? [diff(line.day, day) + 1, diff(line.day, line.until) + 1] : null;
  const cls = [
    'entry',
    `t-${line.kind}`,
    line.ink,
    line.state && `is-${line.state}`,
    line.top > 0 && !line.moved && 'top',
    line.moved && 'gone',
    line.until && 'span',
    isLate(line, desk) && 'late',
    editing && 'editing',
    found && 'flash',
    desk.drag?.line.id === line.id && !line.moved && 'lifted',
  ]
    .filter(Boolean)
    .join(' ');
  const card = () => desk.openSheet({ type: 'card', id: line.id });
  const to = line.moved?.to ?? null;
  // Свои напоминания видно значком; общая настройка у каждого дела со временем — без него.
  const common = desk.now?.before ?? [];
  const bell = line.remind?.length ? 'bell' : line.remind && line.time && common.length ? 'hush' : null;
  const rings = bell && (line.remind!.length ? `напомнить ${remindText(line.remind!, !!line.time)}` : 'без напоминания');
  const done = line.subs.filter((s) => s.done).length;
  const steps = line.subs.length > 0 && `подпункты: ${done} из ${line.subs.length}`;
  const extras = [steps, line.repeat?.label, rings, line.note && 'заметка', line.tags.map((t) => `#${t}`).join(' ')].filter(Boolean);

  return (
    <div className={cls} data-id={line.id} data-moved={line.moved ? '' : undefined}>
      <span className="time num">{line.time && starts ? clock(line.time) : line.top > 0 && !line.moved ? <Icon name="star" size={small ? 13 : 15} style={{ fill: 'currentColor' }} /> : ''}</span>
      <MarkButton line={line} onToggle={() => (editing ? (desk.commit(line.id), desk.toggle(line.id)) : desk.toggle(line.id))} />
      <div className="txt">
        <span
          className="t"
          ref={text}
          role={editing ? 'textbox' : undefined}
          aria-label={editing ? 'Текст строки' : undefined}
          spellCheck={false}
          enterKeyHint="next"
          onInput={(e) => desk.write(line.id, (e.currentTarget.textContent ?? '').replace(/\n/g, ' '))}
          onKeyDown={keys}
          onBlur={() => desk.commit(line.id)}
        />
        {editing && desk.fresh && desk.edit!.draft && desk.edit!.empty && <span className="example">Например: завтра в 15 кино</span>}
        <Strike line={line} text={text} />
      </div>
      <span className="tail">
        {span && (
          <span>
            {span[0]}-й день из {span[1]}
          </span>
        )}
        {line.moved && (
          <button type="button" className="to" onClick={() => (to ? desk.openDay(to) : desk.go('someday'))}>
            {!to ? 'когда-нибудь' : compact ? brief(to) : dayMonth(to, desk.today)}
          </button>
        )}
        {line.zoned && starts && !small && <span className="num">{zoneTime(line.zoned.time, line.zoned.zone)}</span>}
        {extras.length > 0 && !line.moved && !small && (
          <button type="button" className="extras" aria-label={`${extras.join('; ')}. Подробнее`} title={extras.join('; ')} onMouseDown={keepFocus} onClick={card}>
            {steps && (
              <span className="num">
                {done}/{line.subs.length}
              </span>
            )}
            {line.repeat && <Icon name="repeat" size={15} />}
            {bell && <Icon name={bell} size={15} />}
            {line.note && <Icon name="lines" size={15} />}
            {line.tags.length > 0 && <Icon name="hash" size={14} />}
          </button>
        )}
        {!line.moved && !small && <Thumb line={line} />}
        {day === null && !editing && <ToDay line={line} />}
        {desk.wide && !line.moved && !desk.edit?.draft && (
          <button type="button" className="dots-btn" aria-label={`Подробнее: ${line.text}`} title={['Подробнее', ...extras].join(' · ')} onMouseDown={keepFocus} onClick={card}>
            <Icon name="more" size={18} />
          </button>
        )}
      </span>
    </div>
  );
}

/** У дела без даты — выбор дня. */
function ToDay({ line }: { line: Data }) {
  const desk = useDeskContext();
  const pick = () => desk.pickDay(line.id);
  return desk.wide ? (
    <button type="button" className="link-btn small" onClick={pick}>
      На день…
    </button>
  ) : (
    <button type="button" className="dayto" aria-label={`На день: ${line.text}`} onClick={pick}>
      <Icon name="calendar" size={20} />
    </button>
  );
}
