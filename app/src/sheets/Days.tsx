// Выбор дня: перенести дело и открыть страницу.
import * as book from '../book';
import { useDeskContext } from '../desk';
import { DayChoice, MiniMonth } from '../page/MiniMonth';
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
