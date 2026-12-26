// «Когда-нибудь»: дела без даты — у каждого выбор дня — и наборы: несколько дел одним нажатием.
import { api, type Pack, type SetLine } from '../api';
import { linesOf, usePage, useSets } from '../book';
import { plural } from '../dates';
import { useDeskContext } from '../desk';
import { FilterButton, FilterStrip } from '../page/Filter';
import { Rows } from '../page/Rows';
import { Icon, Seg } from '../ui';

export default function SomedayScreen() {
  const { wide, shelf, setShelf, show, hidden } = useDeskContext();
  const page = usePage(null);
  const n = linesOf(show(page)).length;
  return (
    <div className="page">
      <section className="leaf">
        <header className="datehead plainhead shelves">
          <h1 className="date range num">Когда-нибудь</h1>
          {wide && shelf === 'list' && n > 0 && (
            <p className="sum">
              {n} {plural(n, 'строка', 'строки', 'строк')}
            </p>
          )}
          <Seg
            small
            label="Что показать"
            value={shelf}
            options={[
              ['list', 'Без даты'],
              ['sets', 'Наборы'],
            ]}
            onChange={setShelf}
          />
          {!wide && shelf === 'list' && <FilterButton />}
        </header>
        {shelf === 'list' && <FilterStrip hidden={hidden([page])} />}
        <div className="leaf-scroll" key={shelf}>
          {shelf === 'list' ? <Rows day={null} area="list" /> : <Sets />}
        </div>
      </section>
    </div>
  );
}

/** Когда ставится дело набора: «за 3 дня», «в последний день». `long` — у набора есть и последний день. */
export function shiftText({ from, shift }: SetLine, long: boolean): string {
  const n = Math.abs(shift);
  const days = n === 1 ? 'день' : `${n} ${plural(n, 'день', 'дня', 'дней')}`;
  if (from === 'last') return shift < 0 ? `за ${days} до конца` : ['в последний день', 'на следующий день'][n] ?? `через ${days} после`;
  if (shift < 0) return `за ${days}`;
  if (long) return n ? `на ${n + 1}-й день` : 'в первый день';
  return ['в сам день', 'на следующий день'][n] ?? `через ${days}`;
}

function Sets() {
  const desk = useDeskContext();
  const sets = useSets();
  if (!sets) return null;
  return (
    <div className="sets">
      {sets.list.map((s) => (
        <SetCard key={s.id} set={s} />
      ))}
      <div className="sets-more">
        <button type="button" className="btn small" onClick={() => desk.openSheet({ type: 'pack', pack: null })}>
          <Icon name="plus" size={18} />
          Новый набор
        </button>
        {sets.trip_off && (
          <button type="button" className="link-btn small" onClick={() => void desk.act('«Командировка» вернулась', api.setRestore)}>
            Вернуть готовую «Командировку»
          </button>
        )}
      </div>
    </div>
  );
}

function SetCard({ set }: { set: Pack }) {
  const desk = useDeskContext();
  return (
    <article className={`set ${set.ink}`}>
      <div className="set-head">
        <h2 className="sec">{set.name}</h2>
        <button type="button" className="icon-btn" aria-label={`Изменить: ${set.name}`} title="Изменить набор" onClick={() => desk.openSheet({ type: 'pack', pack: set })}>
          <Icon name="pen" size={18} />
        </button>
        <button type="button" className="btn small" aria-label={`Поставить: ${set.name}`} onClick={() => desk.openSheet({ type: 'set', pack: set })}>
          Поставить…
        </button>
      </div>
      <ul>
        {set.event && (
          <li>
            <span className="when">на все дни</span>
            <span className="t">{set.event}</span>
          </li>
        )}
        {set.lines.map((l, i) => (
          <li key={i}>
            <span className="when">{shiftText(l, set.long)}</span>
            <span className="t">{l.text}</span>
          </li>
        ))}
      </ul>
    </article>
  );
}
