// «День»: когда начинается новый, часы шкалы, зачёркивать ли движением, подсказывать ли цвет по словам.
import { api } from '../api';
import { useNow } from '../book';
import { useDeskContext } from '../desk';
import { Cut } from '../ui';

const STARTS = ['в полночь', 'в 1:00', 'в 2:00', 'в 3:00', 'в 4:00', 'в 5:00'];
/** Шкала короче четырёх часов ни к чему. */
const SHORT = 4;

type Props = { strike: boolean; setStrike: (on: boolean) => void; guess: boolean; setGuess: (on: boolean) => void };

export default function DaySection({ strike, setStrike, guess, setGuess }: Props) {
  const desk = useDeskContext();
  const now = useNow();
  const start = now?.start ?? 0;
  const [from, to] = now?.hours ?? [8, 22];
  const setStart = (hour: number) => void desk.run(() => api.dayStart(hour));
  const setHours = (a: number, b: number) => void desk.run(() => api.dayHours(a, b));
  const hours = (label: string, value: number, first: number, last: number, onPick: (h: number) => void) => (
    <label className="field">
      <span>{label}</span>
      <select className="input" value={value} onChange={(e) => onPick(Number(e.target.value))}>
        {Array.from({ length: last - first + 1 }, (_, i) => first + i).map((h) => (
          <option key={h} value={h}>
            {h}:00
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <Cut id="day" title="День" hint={`${start ? `новый день ${STARTS[start]}` : 'с полуночи'}, шкала ${from}–${to}`}>
      <label className="field">
        <span>Новый день начинается</span>
        <select className="input" value={start} onChange={(e) => setStart(Number(e.target.value))}>
          {STARTS.map((s, i) => (
            <option key={i} value={i}>
              {s}
            </option>
          ))}
        </select>
      </label>
      <p className="small muted">Дела со временем до этого часа стоят в конце страницы: час ночи — ещё вчерашний вечер.</p>
      <div className="card-grid">
        {hours('Шкала «По часам» — с', from, 0, 24 - SHORT, (a) => setHours(a, Math.max(to, a + SHORT)))}
        {hours('до', to, SHORT, 24, (b) => setHours(Math.min(from, b - SHORT), b))}
      </div>
      <p className="small muted">Ранние и поздние дела раздвигают шкалу сами. Начало дня и часы шкалы — общие для всех ваших устройств.</p>
      <label className="cloud-check">
        <input type="checkbox" role="switch" checked={strike} onChange={(e) => setStrike(e.target.checked)} />
        <span className="row-label">
          <span>Зачёркивать движением по тексту</span>
          <span className="small muted">Мешает прокрутке — выключите: отмечать можно значком слева. У каждого устройства своё</span>
        </span>
      </label>
      <label className="cloud-check">
        <input type="checkbox" role="switch" checked={guess} onChange={(e) => setGuess(e.target.checked)} />
        <span className="row-label">
          <span>Подсказывать личное или рабочее по словам</span>
          <span className="small muted">«Отправить смету» станет рабочим и под личной ручкой. Слова сравниваются с вашими прежними записями, на устройстве. У каждого устройства своё</span>
        </span>
      </label>
    </Cut>
  );
}
