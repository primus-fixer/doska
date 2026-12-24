// Карточка строки: всё о ней в одном окне. Правки записываются сразу; все правки одного открытия возвращает одно «Вернуть».
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { api, type Line, type Patch } from '../api';
import * as book from '../book';
import { ZONES, add, clock, dayMonth, shortDay, span, zoneCity } from '../dates';
import { asNew, useDeskContext } from '../desk';
import { MarkButton } from '../page/Line';
import { DayChoice, MiniMonth } from '../page/MiniMonth';
import { KINDS } from '../page/Tray';
import { Icon, Seg } from '../ui';
import { Sheet } from './Sheet';

const DURS = [15, 30, 45, 60, 90, 120, 180, 240, 480];
/** Сколько ждать после последней буквы, чтобы сохранить. */
const PAUSE = 800;

export function CardSheet({ id, fresh }: { id: string; fresh?: Line }) {
  const desk = useDeskContext();
  const [line, setLine] = book.useLine(id, fresh);
  const [session] = useState(() => `card-${id}-${Date.now()}`);
  const [text, setText] = useState(line?.text ?? '');
  const [note, setNote] = useState(line?.note ?? '');
  const [pane, setPane] = useState<'day' | 'until' | null>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  // Что напечатано, но ещё не записано.
  const typed = useRef<{ patch: Patch; timer?: number }>({ patch: {} });
  const loaded = useRef(!!line);

  // Карточку открыли раньше, чем прочиталась строка.
  useEffect(() => {
    if (!line || loaded.current) return;
    loaded.current = true;
    setText(line.text);
    setNote(line.note);
  }, [line]);
  useEffect(() => {
    if (fresh) field.current?.focus({ preventScroll: true });
  }, [fresh]);
  useLayoutEffect(() => {
    const el = field.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight}px`;
  }, [text, line]);

  if (!line) return null;

  const put = (p: Partial<Line>, patch: Patch = p as Patch) => {
    setLine({ ...line, ...p });
    if (!fresh) void desk.run(() => api.lineChange(id, patch, session));
  };
  const flush = () => {
    const { patch, timer } = typed.current;
    window.clearTimeout(timer);
    typed.current = { patch: {} };
    if (!fresh && Object.keys(patch).length) void desk.run(() => api.lineChange(id, patch, session), () => patch.text && book.patch(id, { text: patch.text }));
  };
  const type = (p: Patch) => {
    const t = typed.current;
    window.clearTimeout(t.timer);
    t.patch = { ...t.patch, ...p };
    t.timer = window.setTimeout(flush, PAUSE);
  };
  const close = () => {
    flush();
    const words = text.trim();
    if (fresh && words) void desk.act('Записано', () => api.lineAdd({ ...asNew({ ...line, text: words }, words, null) }, session).then(async (d) => (note.trim() ? api.lineChange(id, { note }, session) : d)));
    desk.closeSheet();
  };
  const star = async (on: boolean) => {
    if (fresh) return setLine({ ...line, top: on ? 1 : 0 });
    await desk.run(() => api.lineStar(id, on, session));
  };

  const { day, zoned, until } = line;
  const zone = zoned?.zone ?? '';
  const time = zoned?.time ?? line.time ?? '';
  const setTime = (t: string) => put({ time: t || null, zoned: t && zoned ? { ...zoned, time: t } : null }, { time: t || null });
  const setZone = (z: string) => put({ zoned: z && time ? { day, time, zone: z } : null }, { time: time || null, zone: z || null });
  const dateBox = (key: 'day' | 'until', value: string | null, none: string) => (
    <button type="button" className="input datebox" aria-expanded={pane === key} onClick={() => setPane(pane === key ? null : key)}>
      <span>{value ? shortDay(value) : none}</span>
      <Icon name="calendar" size={18} />
    </button>
  );
  const zones: [string, string][] = zone && !ZONES.some(([z]) => z === zone) ? [...ZONES, [zone, zoneCity(zone)]] : ZONES;
  const durs = [...new Set([...DURS, ...(line.dur ? [line.dur] : [])])].sort((a, b) => a - b);
  const away = zoned && line.time && (line.time !== zoned.time || (zoned.day && zoned.day !== day));

  return (
    <Sheet title={KINDS.find(([k]) => k === line.kind)![1]} label="Карточка" className="card" onClose={close}>
      <div className={`card-text ${line.ink}`}>
        <MarkButton line={line} onToggle={() => !fresh && void desk.run(() => api.lineMark(id, line.state ? null : 'done', session))} />
        <textarea
          ref={field}
          rows={1}
          className="hand"
          placeholder="Что сделать"
          aria-label="Текст"
          value={text}
          onChange={(e) => {
            const t = e.target.value.replace(/\n/g, ' ');
            setText(t);
            if (t.trim()) type({ text: t });
          }}
          onKeyDown={(e) => {
            if (e.key !== 'Enter' || e.nativeEvent.isComposing) return;
            e.preventDefault();
            close();
          }}
        />
      </div>
      <div className="card-row">
        <Seg small label="Вид" value={line.kind} options={KINDS} onChange={(kind) => put({ kind, ...(kind === 'task' ? {} : { top: 0, state: null }), ...(kind === 'event' ? {} : { until: null }) }, { kind })} />
        <Seg
          small
          label="Личное или рабочее"
          value={line.ink}
          options={[
            ['own', 'Личное', 'own'],
            ['work', 'Рабочее', 'work'],
          ]}
          onChange={(ink) => put({ ink })}
        />
        {line.kind === 'task' && day && (
          <button type="button" className={`chip${line.top ? ' sel' : ''}`} aria-pressed={!!line.top} onClick={() => void star(!line.top)}>
            Главное
          </button>
        )}
      </div>
      <div className="card-grid">
        <div className="field">
          <span>{line.kind === 'event' ? 'С какого дня' : 'День'}</span>
          {dateBox('day', day, 'без даты')}
        </div>
        {line.kind === 'event' && day && (
          <div className="field">
            <span>По какой</span>
            {dateBox('until', until, 'один день')}
          </div>
        )}
        {day && (
          <label className="field">
            <span>Время</span>
            <input type="time" value={time} onChange={(e) => setTime(e.target.value)} />
          </label>
        )}
        {day && (
          <label className="field">
            <span>Длительность</span>
            <select className="input" value={line.dur ?? ''} onChange={(e) => put({ dur: Number(e.target.value) || null })}>
              <option value="">не важна</option>
              {durs.map((m) => (
                <option key={m} value={m}>
                  {span(m)}
                </option>
              ))}
            </select>
          </label>
        )}
        {day && time && (
          <label className="field">
            <span>По часам</span>
            <select className="input" value={zone} onChange={(e) => setZone(e.target.value)}>
              <option value="">там, где я</option>
              {zones.map(([z, city]) => (
                <option key={z} value={z}>
                  {city}
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      {away && (
        <p className="small muted">
          Здесь это {clock(line.time!)}
          {zoned.day !== day && day ? `, ${dayMonth(day)}` : ''}.
        </p>
      )}
      {pane === 'day' && (
        <DayChoice
          value={day}
          onPick={(d) => {
            setPane(null);
            if (d === day) return;
            if (fresh) setLine({ ...line, day: d, ...(d ? {} : { time: null, zoned: null, until: null, top: 0 }) });
            else void desk.run(() => api.lineSend([id], d, 'keep', session));
          }}
        />
      )}
      {pane === 'until' && day && (
        <>
          <MiniMonth
            value={day}
            until={until}
            onPick={(d) => {
              setPane(null);
              put({ until: d > day ? d : null });
            }}
          />
          <div className="chips">
            {[1, 2, 4].map((n) => (
              <button
                key={n}
                type="button"
                className={`chip${until === add(day, n) ? ' sel' : ''}`}
                onClick={() => {
                  setPane(null);
                  put({ until: add(day, n) });
                }}
              >
                {n + 1} {n + 1 < 5 ? 'дня' : 'дней'}
              </button>
            ))}
            <button
              type="button"
              className={`chip${until ? '' : ' sel'}`}
              onClick={() => {
                setPane(null);
                put({ until: null });
              }}
            >
              Один день
            </button>
          </div>
        </>
      )}
      <label className="field">
        <span>Заметка</span>
        <textarea
          className="input"
          rows={2}
          value={note}
          onChange={(e) => {
            setNote(e.target.value);
            type({ note: e.target.value });
          }}
          onBlur={flush}
        />
      </label>
      <div className="sheet-actions sec-actions">
        <button type="button" className="btn primary" onClick={close}>
          Готово
        </button>
        {!fresh && (
          <button
            type="button"
            className="link-btn warn-text"
            onClick={() => {
              window.clearTimeout(typed.current.timer);
              typed.current = { patch: {} };
              desk.closeSheet();
              desk.remove(id);
            }}
          >
            Удалить
          </button>
        )}
      </div>
    </Sheet>
  );
}
