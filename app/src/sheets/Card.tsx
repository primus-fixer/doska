// Карточка строки: всё о ней в одном окне. Подпункты, метки и ссылки — в Details.tsx. Правки записываются сразу; все правки одного
// открытия возвращает одно «Вернуть». У повтора сверху выбор: «Только это» или «Это и следующие».
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { api, message, type Done, type Line, type NewPhoto, type Patch, type SubEdit } from '../api';
import * as book from '../book';
import { ZONES, add, clock, dayMonth, shortDay, span, zoneCity } from '../dates';
import { asNew, useDeskContext } from '../desk';
import { MarkButton } from '../page/Line';
import { DayChoice, MiniMonth } from '../page/MiniMonth';
import { KINDS } from '../page/Tray';
import { notYet, shotsOf, type Shots } from '../photos';
import { leadsOf, remindText } from '../remind';
import { ruleText, type Rule } from '../repeat';
import { Icon, Seg } from '../ui';
import { Links, Subs, Tags, edited, settle } from './Details';
import { PhotosField } from './Photos';
import { RemindPane } from './Remind';
import { RepeatPane } from './Repeat';
import { Sheet } from './Sheet';

const DURS = [15, 30, 45, 60, 90, 120, 180, 240, 480];
/** Сколько ждать после последней буквы, чтобы сохранить. */
const PAUSE = 800;

export function CardSheet({ id: opened, fresh }: { id: string; fresh?: Line }) {
  const desk = useDeskContext();
  // У повтора номер строки меняется вместе с днём: карточка остаётся с ней.
  const [id, setId] = useState(opened);
  const [line, setLine] = book.useLine(id, fresh);
  const [session] = useState(() => `card-${id}-${Date.now()}`);
  const [scope, setScope] = useState<'one' | 'next'>('one');
  const [text, setText] = useState(line?.text ?? '');
  const [note, setNote] = useState(line?.note ?? '');
  const [pane, setPane] = useState<'day' | 'until' | 'repeat' | 'remind' | null>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  // Что напечатано, но ещё не записано.
  const typed = useRef<{ patch: Patch; timer?: number }>({ patch: {} });
  const loaded = useRef(!!line);
  // Снимки новой строки записываются вместе с ней.
  const shots = useRef<NewPhoto[]>([]);
  // Строка, какой она стала только что: карточку новой закрывают той же кнопкой, что дописывает подпункт.
  const live = useRef(line);
  live.current = line;

  // Правят отсюда — под фильтром строка остаётся на странице.
  useEffect(() => {
    desk.keep(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);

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

  const common = desk.now?.before ?? [0];
  const next = !!line.repeat && scope === 'next';
  const change = (f: (l: Line) => Line) => {
    live.current = live.current && f(live.current);
    setLine(live.current);
  };
  const put = (p: Partial<Line>, patch: Patch = p as Patch) => {
    change((l) => ({ ...l, ...p }));
    if (!fresh) void desk.run(() => api.lineChange(id, patch, next, session));
  };
  const flush = () => {
    const { patch, timer } = typed.current;
    window.clearTimeout(timer);
    typed.current = { patch: {} };
    if (!fresh && Object.keys(patch).length) void desk.run(() => api.lineChange(id, patch, next, session), () => patch.text && book.patch(id, { text: patch.text }));
  };
  /** Правка, после которой строка может встать на другой день. */
  const move = (f: () => Promise<Done>) =>
    void desk.run(async () => {
      const done = await f();
      if (done.line) setId(done.line);
      return done;
    });
  const setRule = (rule: Rule | null) => {
    flush();
    if (fresh) setLine({ ...line, repeat: rule && day ? { rule, label: ruleText(rule), day } : null });
    else move(() => api.lineRepeat(id, rule, session));
  };
  const type = (p: Patch) => {
    const t = typed.current;
    window.clearTimeout(t.timer);
    t.patch = { ...t.patch, ...p };
    t.timer = window.setTimeout(flush, PAUSE);
  };
  const close = () => {
    // Начатый подпункт или метка записываются, когда из поля ушли.
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    settle();
    flush();
    const line = live.current!;
    const words = text.trim();
    if (!fresh || words) desk.timed(line.time);
    const add = async () => {
      let done = await api.lineAdd(asNew(line, words, null), session);
      // У повтора заметка и подпункты — сразу у всех дней.
      const [made, all] = [done.line ?? id, !!line.repeat];
      if (note.trim()) done = await api.lineChange(made, { note }, all, session);
      for (const s of line.subs) {
        done = await api.lineSub(made, s.id, { text: s.text }, all, session);
        if (s.done) done = await api.lineSub(made, s.id, { done: true }, false, session);
      }
      for (const p of shots.current) done = await api.photoAdd(made, p, session);
      return done;
    };
    if (fresh && words) void desk.act(line.repeat ? `Записано: ${line.repeat.label}` : 'Записано', add);
    desk.closeSheet();
  };
  const star = async (on: boolean) => {
    if (fresh) return setLine({ ...line, top: on ? 1 : 0 });
    await desk.run(() => api.lineStar(id, on, session));
  };

  const sub = (n: string, edit: SubEdit) => {
    change((l) => ({ ...l, subs: edited(l.subs, n, edit) }));
    if (!fresh) void desk.run(() => api.lineSub(id, n, edit, next, session));
  };

  const addPhotos = async (got: Promise<Shots>) => {
    if (!fresh) return desk.addPhotos(id, got);
    try {
      const { photos, why } = await got;
      shots.current.push(...photos);
      change((l) => ({ ...l, photos: [...l.photos, ...photos.map(notYet)] }));
      if (why) desk.say(why);
    } catch (e) {
      desk.say(message(e));
    }
  };

  const { day, zoned, until } = line;
  const zone = zoned?.zone ?? '';
  const time = zoned?.time ?? line.time ?? '';
  const setTime = (t: string) => put({ time: t || null, zoned: t && zoned ? { ...zoned, time: t } : null }, { time: t || null });
  const setZone = (z: string) => put({ zoned: z && time ? { day, time, zone: z } : null }, { time: time || null, zone: z || null });
  const box = (key: 'day' | 'until' | 'repeat' | 'remind', words: string, icon = 'calendar') => (
    <button type="button" className="input datebox" aria-expanded={pane === key} onClick={() => setPane(pane === key ? null : key)}>
      <span>{words}</span>
      <Icon name={icon} size={18} />
    </button>
  );
  const zones: [string, string][] = zone && !ZONES.some(([z]) => z === zone) ? [...ZONES, [zone, zoneCity(zone)]] : ZONES;
  const durs = [...new Set([...DURS, ...(line.dur ? [line.dur] : [])])].sort((a, b) => a - b);
  const away = zoned && line.time && (line.time !== zoned.time || (zoned.day && zoned.day !== day));

  return (
    <Sheet title={KINDS.find(([k]) => k === line.kind)![1]} label="Карточка" className="card" onClose={close} onFiles={(files) => void addPhotos(shotsOf(files))}>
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
      {line.repeat && !fresh && (
        <Seg
          small
          cols
          label="Что менять"
          value={scope}
          options={[
            ['one', 'Только это'],
            ['next', 'Это и следующие'],
          ]}
          onChange={(s) => {
            flush();
            setScope(s);
          }}
        />
      )}
      <div className="card-row">
        <div className="kinds">
          <Seg small label="Вид" value={line.kind} options={KINDS} onChange={(kind) => put({ kind, ...(kind === 'task' ? {} : { top: 0, state: null }), ...(kind === 'event' ? {} : { until: null }) }, { kind })} />
        </div>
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
          {box('day', day ? shortDay(day) : 'без даты')}
        </div>
        {line.kind === 'event' && day && (
          <div className="field">
            <span>По какой</span>
            {box('until', until ? shortDay(until) : 'один день')}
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
        {day && (
          <div className="field">
            <span>Повтор</span>
            {box('repeat', line.repeat?.label ?? 'без повтора', 'repeat')}
          </div>
        )}
        {day && line.kind !== 'note' && (
          <div className="field">
            <span>Напомнить</span>
            {box('remind', remindText(leadsOf(line, common), !!line.time), 'bell')}
          </div>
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
          noDate={!next}
          onPick={(d) => {
            setPane(null);
            if (d === day) return;
            if (fresh) setLine({ ...line, day: d, ...(d ? {} : { time: null, zoned: null, until: null, top: 0, repeat: null }) });
            else move(() => (next && d ? api.lineSendNext(id, d, session) : api.lineSend([id], d, 'keep', session)));
          }}
        />
      )}
      {pane === 'repeat' && day && (
        <>
          <RepeatPane rule={line.repeat?.rule ?? null} day={day} of={line.kind} onPick={setRule} />
          {line.repeat && !fresh && <p className="small muted">Повтор меняется с этого дня. Прошлые страницы остаются, как были.</p>}
        </>
      )}
      {pane === 'remind' && day && line.kind !== 'note' && <RemindPane line={line} common={common} onPick={(remind) => put({ remind })} />}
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
      {line.kind === 'task' && <Subs line={line} onEdit={sub} />}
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
      <PhotosField photos={line.photos} onAdd={(got) => void addPhotos(got)} onOpen={(at) => !fresh && (flush(), desk.openSheet({ type: 'photos', line, at, back: true }))} />
      <Links text={`${text}\n${note}`} />
      <Tags tags={line.tags} onPick={(tags) => put({ tags })} />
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
              desk.remove(id, next);
            }}
          >
            {!line.repeat ? 'Удалить' : next ? 'Удалить это и следующие' : 'Удалить только это'}
          </button>
        )}
      </div>
    </Sheet>
  );
}
