// Подпункты, метки и ссылки в карточке. Подпункт пишут, как строку: Enter — следующий; вставили список — каждая строчка отдельно.
import { useEffect, useLayoutEffect, useRef, useState, type ClipboardEvent } from 'react';
import { api, message, type Line, type Point, type SubEdit, type Tag } from '../api';
import * as book from '../book';
import { useDeskContext } from '../desk';
import { linksOf } from '../links';
import { MarkButton, keepFocus } from '../page/Line';
import { Icon } from '../ui';

type SubsProps = { line: Line; onEdit: (n: string, edit: SubEdit) => void };

/** Поле растёт вместе с текстом. */
function useGrow(value: string) {
  const el = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    if (!el.current) return;
    el.current.style.height = 'auto';
    el.current.style.height = `${el.current.scrollHeight}px`;
  }, [value]);
  return el;
}

/** Подпункты после правки — на экране они меняются сразу. */
export const edited = (subs: Point[], n: string, edit: SubEdit): Point[] => {
  if (edit === 'gone') return subs.filter((s) => s.id !== n);
  if (subs.some((s) => s.id === n)) return subs.map((s) => (s.id === n ? { ...s, ...edit } : s));
  return 'text' in edit ? [...subs, { id: n, text: edit.text, done: false }] : subs;
};

/** Правки, которые ждут, пока поднимут палец или кнопку мыши. */
const waiting = new Set<() => void>();
/** Дописывает их сейчас: карточку закрывают. */
export const settle = () => [...waiting].forEach((f) => f());
/** Из поля ушли нажатием: появись подпункт или метка сразу, кнопка под пальцем уехала бы и нажатие пропало. */
function afterPress(edit: () => void) {
  if (!document.querySelector(':active')) return edit();
  const go = () => {
    if (waiting.delete(go)) edit();
  };
  waiting.add(go);
  window.addEventListener('mouseup', () => window.setTimeout(go), { once: true, capture: true });
  window.setTimeout(go, 700);
}

/** Номер подпункта: короче, чем у строки, — их у одного дела немного. */
const newSub = () => book.newId().slice(0, 8);

export function Subs({ line, onEdit }: SubsProps) {
  const { subs } = line;
  const done = subs.filter((s) => s.done).length;
  return (
    <div className="field">
      <span>
        Подпункты
        {subs.length > 0 && (
          <span className="num">
            {' '}
            {done}/{subs.length}
          </span>
        )}
      </span>
      <div className="subs">
        {subs.map((s) => (
          <SubRow key={s.id} line={line} sub={s} onEdit={onEdit} />
        ))}
        <NewSub onAdd={(texts) => texts.forEach((text) => onEdit(newSub(), { text }))} />
      </div>
    </div>
  );
}

function SubRow({ line, sub, onEdit }: SubsProps & { line: Line; sub: Point }) {
  const [text, setText] = useState(sub.text);
  // Поменяли на другом устройстве, пока карточка открыта.
  useEffect(() => setText(sub.text), [sub.text]);
  const field = useGrow(text);
  const save = () => {
    const words = text.trim();
    if (words !== sub.text) onEdit(sub.id, words ? { text: words } : 'gone');
  };
  const next = () => field.current?.closest('.subs')?.querySelector<HTMLElement>('.sub-new')?.focus();
  return (
    <div className={`sub ${line.ink}${sub.done ? ' is-done' : ''}`}>
      <MarkButton line={{ ...line, kind: 'task', moved: null, text: sub.text, state: sub.done ? 'done' : null }} onToggle={() => onEdit(sub.id, { done: !sub.done })} />
      <textarea
        ref={field}
        rows={1}
        className="hand"
        aria-label="Текст подпункта"
        value={text}
        enterKeyHint="next"
        onChange={(e) => {
          const words = e.target.value;
          setText(words.replace(/\s*\n\s*/g, ' ').trimStart());
          // На телефоне Enter приходит не клавишей, а переводом строки.
          if (words.includes('\n') && (e.nativeEvent as InputEvent).inputType !== 'insertFromPaste') next();
        }}
        onBlur={() => afterPress(save)}
        onKeyDown={(e) => {
          if (e.key !== 'Enter' || e.nativeEvent.isComposing) return;
          e.preventDefault();
          next();
        }}
      />
      <button type="button" className="icon-btn" aria-label={`Убрать: ${sub.text}`} onClick={() => onEdit(sub.id, 'gone')}>
        <Icon name="x" size={16} />
      </button>
    </div>
  );
}

function NewSub({ onAdd }: { onAdd: (texts: string[]) => void }) {
  const [text, setText] = useState('');
  const add = (all = text) => {
    const list = all.split('\n').map((t) => t.replace(/^\s*(?:[-–—•*]|\d+[.)])\s+/, '').trim());
    setText('');
    onAdd(list.filter(Boolean));
  };
  const paste = (e: ClipboardEvent<HTMLInputElement>) => {
    const words = e.clipboardData.getData('text');
    if (!/\S\s*\n\s*\S/.test(words)) return;
    e.preventDefault();
    add(text + words);
  };
  return (
    <input
      className="input sub-new"
      enterKeyHint="next"
      placeholder="Добавить подпункт"
      aria-label="Новый подпункт"
      autoComplete="off"
      value={text}
      onChange={(e) => setText(e.target.value)}
      onPaste={paste}
      onBlur={() => text.trim() && afterPress(add)}
      onKeyDown={(e) => {
        if (e.key !== 'Enter' || e.nativeEvent.isComposing) return;
        e.preventDefault();
        add();
      }}
    />
  );
}

const key = (t: string) => t.replace(/^[#\s]+/, '').trim().toLowerCase().replace(/ё/g, 'е').replace(/\s+/g, '_');
/** Сколько готовых меток показать: остальные находятся, когда начали печатать. */
const FEW = 8;

export function Tags({ tags, onPick }: { tags: string[]; onPick: (tags: string[]) => void }) {
  const known = book.useTags();
  const [text, setText] = useState('');
  const typed = key(text);
  const mine = tags.map(key);
  const free = known.filter((t: Tag) => !mine.includes(key(t.name)) && key(t.name).startsWith(typed));
  const add = (name: string) => {
    setText('');
    if (key(name) && !mine.includes(key(name))) onPick([...tags, name]);
  };
  const chip = (name: string, on: boolean) => (
    // Нажали на подходящую, пока печатали начало, — само начало меткой не становится.
    <button key={name} type="button" className={`chip${on ? ' sel' : ''}`} aria-pressed={on} onMouseDown={keepFocus} onClick={() => (on ? onPick(tags.filter((t) => t !== name)) : add(name))}>
      #{name}
    </button>
  );
  return (
    <div className="field">
      <span>Метки</span>
      <div className="chips">
        {tags.map((t) => chip(t, true))}
        {free.slice(0, FEW).map((t) => chip(t.name, false))}
        <input
          className="input tag-new"
          enterKeyHint="done"
          placeholder="Новая метка"
          aria-label="Новая метка"
          autoComplete="off"
          autoCapitalize="off"
          value={text}
          onChange={(e) => setText(e.target.value)}
          onBlur={() => text.trim() && afterPress(() => add(text))}
          onKeyDown={(e) => {
            if (e.key !== 'Enter' || e.nativeEvent.isComposing) return;
            e.preventDefault();
            add(text);
          }}
        />
      </div>
    </div>
  );
}

const LINK = { link: 'external', phone: 'phone', mail: 'mail' };

/** Ссылка, телефон и почта из текста и заметки — кнопками. */
export function Links({ text }: { text: string }) {
  const desk = useDeskContext();
  const links = linksOf(text);
  if (!links.length) return null;
  return (
    <div className="chips" role="group" aria-label="Открыть">
      {links.map((l) => (
        <button key={l.url} type="button" className="chip linkchip" title={l.url} onClick={() => void api.openLink(l.url).catch((e) => desk.say(message(e)))}>
          <Icon name={LINK[l.kind]} size={16} />
          <span>{l.label}</span>
        </button>
      ))}
    </div>
  );
}
