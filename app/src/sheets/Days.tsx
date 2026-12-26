// Выбор дня: перенести дело, открыть страницу; первый и последний день — для итогов.
import { useState } from 'react';
import * as book from '../book';
import { add, range, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { NO_FILTER } from '../filter';
import { DayChoice, MiniMonth } from '../page/MiniMonth';
import { longOf } from '../stats';
import { Sheet } from './Sheet';

export function PickSheet({ id }: { id: string }) {
  const desk = useDeskContext();
  const [line] = book.useLine(id);
  if (!line) return null;
  return (
    <Sheet title="На какой день" onClose={desk.closeSheet}>
      <p className="sheet-text">
        <span className={`hand ${line.ink}`}>{line.text}</span>
      </p>
      <DayChoice
        value={line.day}
        onPick={(d) => {
          desk.closeSheet();
          if (d !== line.day) void desk.put(line, d);
        }}
      />
    </Sheet>
  );
}

export function JumpSheet() {
  const desk = useDeskContext();
  return (
    <Sheet title="Открыть день" onClose={desk.closeSheet}>
      <MiniMonth
        value={desk.day}
        onPick={(d) => {
          desk.closeSheet();
          desk.openDay(d);
        }}
      />
      {desk.day !== desk.today && (
        <div className="key-actions">
          <button
            type="button"
            className="btn line small"
            onClick={() => {
              desk.closeSheet();
              desk.openDay(desk.today);
            }}
          >
            Сегодня
          </button>
        </div>
      )}
    </Sheet>
  );
}

/** За сколько дней искать недавние командировки и дежурства и сколько их показать. */
const RECENT = 120;
const FEW = 3;
/** Дольше года за раз не считается. */
const YEAR = 366;

/** Свои дни для итогов: последние недели и недавняя командировка — одним нажатием, остальное — в календаре. */
export function SpanSheet() {
  const desk = useDeskContext();
  const { today, span } = desk;
  const s = book.useStats({ term: 'days', from: add(today, -RECENT), to: today, before: [today, today], filter: NO_FILTER });
  const [[first, last], set] = useState<[Day | null, Day | null]>(() => span ?? [null, null]);
  const pick = (d: Day) => set(first && !last && d >= first ? [first, d] : [d, null]);
  if (!s) return null;
  const events = s.events.slice(-FEW).reverse();
  const long = !!first && !!last && longOf([first, last]) > YEAR;
  return (
    <Sheet title="Итоги за свои дни" onClose={desk.closeSheet}>
      <div className="chips">
        {[7, 30, 90].map((n) => (
          <button key={n} type="button" className="chip" onClick={() => desk.openSpan([add(today, 1 - n), today])}>
            {n} дней
          </button>
        ))}
        {events.map((e) => (
          <button key={e.id} type="button" className="chip event" onClick={() => desk.openSpan([e.day, e.until])}>
            <span>{e.text}</span> <small className="num">{range(e.day, e.until, true)}</small>
          </button>
        ))}
      </div>
      <p className="small muted">{long ? 'Больше года сразу не показать.' : first && !last ? 'Теперь последний день — или покажите один.' : 'Или выберите в календаре первый день, потом последний.'}</p>
      <MiniMonth value={first} until={last} onPick={pick} />
      <div className="sheet-actions sec-actions">
        <button type="button" className="btn primary" disabled={!first || long} onClick={() => first && desk.openSpan([first, last ?? first])}>
          Показать
        </button>
      </div>
    </Sheet>
  );
}
