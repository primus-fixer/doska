// «Вчера осталось 3»: у каждого дела — сделано, на сегодня, на другой день, вычеркнуть; для всех — на сегодня или
// оставить на старых страницах. То же для недели или месяца, итоги которых открыты.
import { useEffect, useState } from 'react';
import { api, type Line, type Term } from '../api';
import * as book from '../book';
import { add, dayMonth, whenText, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { MarkButton } from '../page/Line';
import { DayChoice } from '../page/MiniMonth';
import { termFor } from '../stats';
import { Sheet } from './Sheet';

const leftTitle = (list: { day: Day | null }[], today: Day) => (list.every((l) => l.day === add(today, -1)) ? 'Вчера осталось' : 'С прошлых дней осталось');

export const LeftSheet = ({ term }: { term?: Term }) => (term ? <TermLeft term={term} /> : <PastLeft />);

function PastLeft() {
  const { today } = useDeskContext();
  const list = book.useLeftovers();
  return <Left list={list} title={list?.length ? leftTitle(list, today) : ''} settle />;
}

/** Повторы остаются на своих страницах: переносить пропущенную планёрку незачем. */
function TermLeft({ term }: { term: Term }) {
  const { statDay } = useDeskContext();
  const s = book.useStats(term, statDay);
  const left = s?.left.filter((l) => !l.repeat) ?? [];
  const pages = book.usePages([...new Set(left.map((l) => l.day))]);
  const lines = pages.every(Boolean) ? pages.flatMap((p) => book.linesOf(p)).filter((l) => left.some((x) => x.id === l.id) && !l.moved && !l.state) : null;
  return <Left list={s && lines} title={`За ${termFor(term, statDay)} осталось`} />;
}

/** `settle` — предложить оставить всё, где стоит: утром об этом больше не спросят. */
function Left({ list, title, settle }: { list: Line[] | null; title: string; settle?: boolean }) {
  const desk = useDeskContext();
  const [pick, setPick] = useState<string | null>(null);
  const { closeSheet, today } = desk;
  useEffect(() => {
    if (list && !list.length) closeSheet();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [list]);
  if (!list?.length) return null;
  const send = (l: Line, day: Day | null) => {
    void desk.act(`Перенесено: ${whenText(day, today)}`, () => api.lineSend([l.id], day, 'end', null));
    setPick(null);
  };
  const single = list.every((l) => l.day === list[0].day);
  return (
    <Sheet title={`${title} ${list.length}`} onClose={closeSheet}>
      <div className="lefts">
        {list.map((l) => (
          <div key={l.id} className={`left ${l.ink}`}>
            <div className="left-top">
              <MarkButton line={l} onToggle={() => desk.mark(l.id, 'done', 'Сделано')} />
              <span className="left-text">
                <span className="t">{l.text}</span>
                {!single && <span className="small muted">{dayMonth(l.day!, today)}</span>}
              </span>
            </div>
            <div className="left-act">
              <button type="button" className="btn small" onClick={() => send(l, today)}>
                Сегодня
              </button>
              <button type="button" className={`btn small${pick === l.id ? ' line' : ''}`} aria-expanded={pick === l.id} onClick={() => setPick(pick === l.id ? null : l.id)}>
                Другой день
              </button>
              <button type="button" className="btn small" onClick={() => desk.mark(l.id, 'dropped', 'Вычеркнуто')}>
                Вычеркнуть
              </button>
            </div>
            {pick === l.id && <DayChoice value={undefined} onPick={(d) => send(l, d)} />}
          </div>
        ))}
      </div>
      <div className="sheet-actions sec-actions">
        <button
          type="button"
          className="btn primary"
          onClick={() => {
            const ids = list.map((l) => l.id);
            void desk.act(`На сегодня перенесено: ${ids.length}`, () => api.lineSend(ids, today, 'end', null));
            closeSheet();
          }}
        >
          Все на сегодня
        </button>
        {settle && (
          <button
            type="button"
            className="btn line"
            onClick={() => {
              void desk.act('Осталось на старых страницах', api.settle);
              closeSheet();
            }}
          >
            Оставить на старых страницах
          </button>
        )}
      </div>
    </Sheet>
  );
}
