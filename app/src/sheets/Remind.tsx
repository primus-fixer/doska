// «Напомнить»: за сколько — можно несколько раз. Пока ничего не выбрали, действует общая настройка.
import type { Line } from '../api';
import { DAY_LEADS, LEADS, flip, leadsOf, remindText } from '../remind';

export function RemindPane({ line, common, onPick }: { line: Line; common: number[]; onPick: (before: number[] | null) => void }) {
  const timed = !!line.time;
  const chosen = leadsOf(line, common);
  const known = timed ? LEADS : DAY_LEADS;
  // «За 10 минут» у дела, которое осталось без времени: видно, что выбрано, и можно убрать.
  const odd = chosen.filter((m) => !known.some(([k]) => k === m)).map((m): [number, string] => [m, remindText([m], timed)]);
  return (
    <div className="stack-s">
      <div className="chips" role="group" aria-label="Напомнить">
        {[...known, ...odd].map(([m, label]) => (
          <button key={m} type="button" className={`chip${chosen.includes(m) ? ' sel' : ''}`} aria-pressed={chosen.includes(m)} onClick={() => onPick(flip(chosen, m))}>
            {label}
          </button>
        ))}
        <button type="button" className={`chip${chosen.length ? '' : ' sel'}`} aria-pressed={!chosen.length} onClick={() => onPick([])}>
          Не напоминать
        </button>
      </div>
      {line.remind && (
        <button type="button" className="link-btn small" onClick={() => onPick(null)}>
          Как в настройках: {remindText(timed ? common : [], timed)}
        </button>
      )}
    </div>
  );
}
