// Набор: поставить на дни — видно, что куда встанет, — и изменить.
import { useEffect, useRef, useState } from 'react';
import { api, type Ink, type Pack, type Planned, type SetLine } from '../api';
import * as book from '../book';
import { monday, plural, range, shortDay, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { MiniMonth } from '../page/MiniMonth';
import { shiftText } from '../screens/Someday';
import { Icon, Seg } from '../ui';
import { Sheet } from './Sheet';

/* ---------- Поставить ---------- */

export function SetSheet({ pack }: { pack: Pack }) {
  const desk = useDeskContext();
  const { id, long, event } = pack;
  const [first, setFirst] = useState<Day | null>(null);
  const [last, setLast] = useState<Day | null>(null);
  const [name, setName] = useState(event ?? '');
  /** План и дни, для которых он посчитан. */
  const [{ list: plan, of }, setPlan] = useState<{ list: Planned[]; of: string }>({ list: [], of: '' });
  /** Что решили сами: ставить строку или нет. */
  const [asked, setAsked] = useState<Record<number, boolean>>({});
  const end = last ?? first;
  const days = `${first} ${end}`;

  useEffect(() => {
    if (!first) return;
    let alive = true;
    api.setPlan(id, first, end!).then(
      (p) => {
        if (!alive) return;
        setPlan({ list: p, of: days });
        setAsked({});
      },
      (e) => alive && desk.say(String(e)),
    );
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id, first, end]);

  const pick = (d: Day) => {
    if (long && first && !last && d >= first) return setLast(d);
    setFirst(d);
    setLast(null);
  };
  const on = (p: Planned, i: number) => asked[i] ?? p.on;
  const n = plan.filter(on).length;
  const rows = `${n} ${plural(n, 'строку', 'строки', 'строк')}`;
  const put = async () => {
    const seen = of === days ? plan.map(on) : null;
    desk.closeSheet();
    const done = await desk.act(
      (d: { n: number }) => `Поставлено: ${pack.name.toLowerCase()}, ${d.n} ${plural(d.n, 'строка', 'строки', 'строк')}`,
      async () => {
        // День выбрали только что, и на экране ещё прежний план: снятое в нём к новому не относится.
        const put = seen ?? (await api.setPlan(id, first!, end!)).map((p) => p.on);
        return api.setPlace(id, first!, end!, event && name.trim() ? name : null, put.flatMap((yes, i) => (yes ? [] : [i])));
      },
    );
    if (!done) return;
    desk.setWeek(monday(first!));
    desk.go('week');
  };
  return (
    <Sheet title={pack.name} label={`Поставить набор «${pack.name}»`} className="setsheet" onClose={desk.closeSheet}>
      <p className="small muted">{!long ? 'Выберите день.' : first && !last ? 'Теперь последний день — или поставьте на один.' : 'Выберите первый день, потом последний.'}</p>
      <MiniMonth value={first} until={last} onPick={pick} />
      {plan.length > 0 && (
        <>
          {event && (
            <label className="field">
              <span>Как назвать событие</span>
              <input className="input" value={name} placeholder={event} onChange={(e) => setName(e.target.value)} />
            </label>
          )}
          <ul className="setplan">
            {plan.map((p, i) => (
              <li key={i}>
                <label className={on(p, i) ? '' : 'off'}>
                  <input type="checkbox" checked={on(p, i)} onChange={(e) => setAsked({ ...asked, [i]: e.target.checked })} />
                  <span className="when">{p.until ? range(p.day, p.until) : p.late && !on(p, i) ? 'уже прошло' : p.day === desk.today ? 'сегодня' : shortDay(p.day)}</span>
                  <span className={`hand ${p.ink}`}>
                    {p.time && <span className="num">{p.time.replace(/^0/, '')} </span>}
                    {p.kind === 'event' && name.trim() ? name.trim() : p.text}
                  </span>
                </label>
              </li>
            ))}
          </ul>
        </>
      )}
      <div className="sheet-actions sec-actions">
        <button type="button" className="btn primary" disabled={!first || !n} onClick={() => void put()}>
          {n ? `Поставить ${rows}` : 'Поставить'}
        </button>
      </div>
    </Sheet>
  );
}

/* ---------- Изменить ---------- */

/** На сколько дней раньше и позже можно поставить дело: от первого дня и от последнего. */
const FIRST = [-30, -21, -14, -10, -7, -6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 10, 14];
const LAST = [-3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 10, 14, 30];
/** Готовые сроки — и тот, что уже стоит. */
const shifts = (from: SetLine['from'], now: SetLine): number[] => {
  const list = from === 'first' ? FIRST : LAST;
  return now.from === from && !list.includes(now.shift) ? [...list, now.shift].sort((a, b) => a - b) : list;
};
/** Дела набора — по порядку дней. */
const sorted = (lines: SetLine[]) => [...lines].sort((a, b) => (a.from === b.from ? a.shift - b.shift : a.from === 'first' ? -1 : 1));

type Draft = SetLine & { key: number };

export function PackSheet({ pack }: { pack: Pack | null }) {
  const desk = useDeskContext();
  const count = useRef(0);
  const draft = (l: SetLine): Draft => ({ ...l, key: ++count.current });
  const [id] = useState(() => pack?.id ?? book.newId());
  const [name, setName] = useState(pack?.name ?? '');
  const [ink, setInk] = useState<Ink>(pack?.ink ?? desk.pen);
  const [event, setEvent] = useState(pack?.event ?? '');
  const [lines, setLines] = useState<Draft[]>(() => (pack?.lines ?? [{ text: '', from: 'first', shift: 0 } as SetLine]).map(draft));
  const [wrong, setWrong] = useState('');
  const list = useRef<HTMLDivElement>(null);
  const long = !!event.trim() || lines.some((l) => l.from === 'last');

  const patch = (key: number, p: Partial<SetLine>) => setLines((all) => all.map((l) => (l.key === key ? { ...l, ...p } : l)));
  const add = () => {
    setLines((all) => [...all, draft({ text: '', from: 'first', shift: 0 })]);
    // Поле появится — курсор в него.
    requestAnimationFrame(() => list.current?.querySelector<HTMLInputElement>('.setline:last-of-type input')?.focus());
  };
  const save = async () => {
    if (!name.trim()) return setWrong('Назовите набор');
    const full = sorted(lines.map(({ text, from, shift }) => ({ text, from, shift }))).filter((l) => l.text.trim());
    if (!full.length && !event.trim()) return setWrong('Добавьте хотя бы одно дело');
    desk.closeSheet();
    await desk.act(pack ? 'Набор изменён' : 'Набор готов', () => api.setSave(id, { name, ink, event: event.trim() || null, lines: full }));
  };
  const remove = () => {
    desk.closeSheet();
    void desk.act(`Набор «${pack!.name}» удалён`, () => api.setRemove(id));
  };
  return (
    <Sheet title={pack ? 'Набор' : 'Новый набор'} className="card" onClose={desk.closeSheet}>
      <label className="field">
        <span>Название</span>
        <input
          className="input"
          value={name}
          placeholder="Например: Гости"
          autoFocus={!pack}
          onChange={(e) => {
            setName(e.target.value);
            setWrong('');
          }}
        />
      </label>
      <Seg
        small
        label="Личное или рабочее"
        value={ink}
        options={[
          ['own', 'Личное', 'own'],
          ['work', 'Рабочее', 'work'],
        ]}
        onChange={setInk}
      />
      <label className="field">
        <span>Событие на все дни — если набор на несколько дней</span>
        <input className="input" value={event} placeholder="Например: Отпуск" onChange={(e) => setEvent(e.target.value)} />
      </label>
      <div className="field">
        <span>Дела</span>
        <div className="setlines" ref={list}>
          {lines.map((l) => (
            <div key={l.key} className="setline">
              <input
                className="input"
                aria-label="Дело набора"
                placeholder="Что сделать"
                value={l.text}
                onChange={(e) => {
                  patch(l.key, { text: e.target.value });
                  setWrong('');
                }}
                onKeyDown={(e) => {
                  if (e.key !== 'Enter' || e.nativeEvent.isComposing) return;
                  e.preventDefault();
                  if (l.text.trim()) add();
                }}
              />
              <select
                className="input"
                aria-label="Когда"
                value={`${l.from} ${l.shift}`}
                onChange={(e) => {
                  const [from, shift] = e.target.value.split(' ');
                  patch(l.key, { from: from as SetLine['from'], shift: Number(shift) });
                }}
              >
                {(['first', 'last'] as const).map((from) => (
                  <optgroup key={from} label={from === 'first' ? (long ? 'От первого дня' : 'От этого дня') : 'От последнего дня'}>
                    {shifts(from, l).map((shift) => (
                      <option key={shift} value={`${from} ${shift}`}>
                        {shiftText({ text: '', from, shift }, long || from === 'last')}
                      </option>
                    ))}
                  </optgroup>
                ))}
              </select>
              <button type="button" className="icon-btn" aria-label={`Убрать: ${l.text || 'пустое дело'}`} onClick={() => setLines((all) => all.filter((x) => x.key !== l.key))}>
                <Icon name="x" size={16} />
              </button>
            </div>
          ))}
          <button type="button" className="link-btn small" onClick={add}>
            Добавить дело
          </button>
        </div>
        <p className="small muted">Время, длительность и метки можно писать прямо в деле: «в 9 забрать билеты #вокзал».</p>
      </div>
      {wrong && (
        <p className="small warn-text" role="alert">
          {wrong}
        </p>
      )}
      <div className="sheet-actions sec-actions">
        <button type="button" className="btn primary" onClick={() => void save()}>
          Сохранить
        </button>
        {pack && (
          <button type="button" className="link-btn warn-text" onClick={remove}>
            Удалить набор
          </button>
        )}
      </div>
    </Sheet>
  );
}
