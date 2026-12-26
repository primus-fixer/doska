// Фильтр: на компьютере — в меню слева, на телефоне — окном снизу. Пока он включён, полоска вверху страницы говорит, что
// показано и сколько скрыто.
import { useEffect, useRef, useState } from 'react';
import { store, stored } from '@primus-fixer/kit/ui';
import type { Filter, Ink } from '../api';
import { useTags } from '../book';
import { useDeskContext } from '../desk';
import { HIDE, NO_FILTER, WHAT, filterText, forHabits, forStats, isOn } from '../filter';
import { Sheet } from '../sheets/Sheet';
import { Icon } from '../ui';
import { Key } from './Charts';

const INKS: [Ink, string][] = [
  ['own', 'Личное'],
  ['work', 'Рабочее'],
];
/** Сколько меток видно сразу: частые — первыми. */
const FEW = 8;

/** Какая часть фильтра действует на том экране, что открыт. */
export function useActing(): Filter {
  const { filter, tab, grid } = useDeskContext();
  if (tab === 'stats') return forStats(filter);
  if (tab === 'month' && grid === 'habits') return forHabits(filter) ? { ...NO_FILTER, ink: filter.ink } : NO_FILTER;
  return filter;
}

const flip = <T,>(list: T[], x: T): T[] => (list.includes(x) ? list.filter((y) => y !== x) : [...list, x]);

/** Что выбрать. В итогах своё сделанное и события — там остаётся то, что на них влияет. */
function Choices() {
  const desk = useDeskContext();
  const { filter: f, setFilter, tab, grid } = desk;
  const tags = useTags();
  const [all, setAll] = useState(false);
  const stats = tab === 'stats';
  const habits = tab === 'month' && grid === 'habits';
  // Выбранная метка видна, даже если она редкая.
  const names = [...tags.slice(0, all ? tags.length : FEW).map((t) => t.name), ...f.tags].filter((t, i, list) => list.indexOf(t) === i);
  const chip = (label: string, on: boolean, run: () => void, ink?: Ink) => (
    <button key={label} type="button" className={`chip${ink ? ` ${ink}` : ''}${on ? ' sel' : ''}`} aria-pressed={on} onClick={run}>
      {ink && <Key part={ink} />}
      {label}
    </button>
  );
  return (
    <div className="choices">
      <div className="chips" role="group" aria-label="Чьё">
        {INKS.map(([ink, label]) => chip(label, f.ink === ink, () => setFilter({ ink: f.ink === ink ? null : ink }), ink))}
      </div>
      {!habits && (
        <>
          <div className="chips" role="group" aria-label="Что">
            {WHAT.filter(([w]) => !stats || w === 'main').map(([w, label]) => chip(label, f.what.includes(w), () => setFilter({ what: flip(f.what, w) })))}
          </div>
          {names.length > 0 && (
            <div className="chips" role="group" aria-label="Метки">
              {names.map((t) => chip(`#${t}`, f.tags.includes(t), () => setFilter({ tags: flip(f.tags, t) })))}
              {!all && tags.length > FEW && (
                <button type="button" className="chip more" onClick={() => setAll(true)}>
                  ещё {tags.length - FEW}
                </button>
              )}
            </div>
          )}
          <div className="chips" role="group" aria-label="Что убрать">
            {HIDE.filter(([h]) => !stats || h === 'repeat').map(([h, label]) => chip(label, f.hide.includes(h), () => setFilter({ hide: flip(f.hide, h) })))}
          </div>
        </>
      )}
    </div>
  );
}

/** Компьютер: под разделами. Свёрнут — одна строка. `asked` — открыть клавишей. */
export function FilterSide({ asked }: { asked: number }) {
  const { filter, setFilter } = useDeskContext();
  // В высоком окне место под меню пустует — фильтр сразу на виду.
  const [open, setOpen] = useState(() => stored('doska.filter', window.innerHeight >= 780 ? '1' : '0') === '1');
  const box = useRef<HTMLDivElement>(null);
  const put = (on: boolean) => {
    store('doska.filter', on ? '1' : '0');
    setOpen(on);
  };
  useEffect(() => {
    if (asked) put(true);
  }, [asked]);
  // Открыли клавишей — сразу можно выбирать.
  const taken = useRef(asked);
  useEffect(() => {
    if (!open || taken.current === asked) return;
    taken.current = asked;
    box.current?.querySelector<HTMLElement>('.chip')?.focus();
  }, [open, asked]);
  const on = isOn(filter);
  return (
    <div className={`side-filter${open ? ' open' : ''}${on ? ' on' : ''}`} ref={box}>
      <div className="side-filter-head">
        <button type="button" className="navitem" aria-expanded={open} onClick={() => put(!open)}>
          <Icon name="filter" size={20} />
          <span>Фильтр</span>
          <Icon name="down" size={16} stroke={2} />
        </button>
        {on && (
          <button type="button" className="link-btn small" onClick={() => setFilter(NO_FILTER)}>
            Сбросить
          </button>
        )}
      </div>
      {open && <Choices />}
    </div>
  );
}

/** Телефон: значок вверху страницы. Включён — закрашен. */
export function FilterButton() {
  const desk = useDeskContext();
  const on = isOn(useActing());
  if (desk.wide) return null;
  return (
    <button type="button" className={`icon-btn filter-btn${on ? ' on' : ''}`} aria-label={on ? 'Фильтр включён' : 'Фильтр'} onClick={() => desk.openSheet({ type: 'filter' })}>
      <Icon name="filter" size={21} stroke={2} />
    </button>
  );
}
/** Окно на телефоне: страница над ним меняется сразу. */
export function FilterSheet() {
  const { filter, setFilter, closeSheet } = useDeskContext();
  return (
    <Sheet title="Фильтр" className="filter" onClose={closeSheet}>
      <Choices />
      <div className="sheet-actions sec-actions">
        <button type="button" className="btn primary" onClick={closeSheet}>
          Готово
        </button>
        {isOn(filter) && (
          <button type="button" className="btn line" onClick={() => setFilter(NO_FILTER)}>
            Сбросить
          </button>
        )}
      </div>
    </Sheet>
  );
}

/** «Только рабочее, #объект. Скрыто 3» — под датой, пока фильтр включён. */
export function FilterStrip({ hidden = 0 }: { hidden?: number }) {
  const { wide, setFilter, openSheet } = useDeskContext();
  const acting = useActing();
  if (!isOn(acting)) return null;
  const text = `${filterText(acting)}${hidden ? `. Скрыто ${hidden}` : ''}`;
  return (
    <div className="sift" role="status">
      <Icon name="filter" size={16} stroke={2} />
      {wide ? (
        <span>{text}</span>
      ) : (
        <button type="button" className="sift-text" onClick={() => openSheet({ type: 'filter' })}>
          {text}
        </button>
      )}
      <button type="button" className="link-btn small" onClick={() => setFilter(NO_FILTER)}>
        Сбросить
      </button>
    </div>
  );
}
