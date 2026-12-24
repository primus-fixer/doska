// «День»: когда начинается новый, зачёркивать ли движением, подсказывать ли цвет по словам.
import { api } from '../api';
import { useNow } from '../book';
import { useDeskContext } from '../desk';
import { Cut } from '../ui';

const STARTS = ['в полночь', 'в 1:00', 'в 2:00', 'в 3:00', 'в 4:00', 'в 5:00'];

type Props = { strike: boolean; setStrike: (on: boolean) => void; guess: boolean; setGuess: (on: boolean) => void };

export default function DaySection({ strike, setStrike, guess, setGuess }: Props) {
  const desk = useDeskContext();
  const start = useNow()?.start ?? 0;
  const setStart = (hour: number) => void desk.run(() => api.dayStart(hour));
  return (
    <Cut id="day" title="День" hint={start ? `новый день ${STARTS[start]}` : 'с полуночи'}>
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
      <p className="small muted">Дела со временем до этого часа стоят в конце страницы: час ночи — ещё вчерашний вечер. Настройка общая для всех ваших устройств.</p>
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
