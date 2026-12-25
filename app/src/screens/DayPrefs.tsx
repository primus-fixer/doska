// «День»: как разложена страница, когда начинается новый, часы шкалы, зачёркивать ли движением, подсказывать ли цвет по словам.
import { api } from '../api';
import { useNow } from '../book';
import { useDeskContext } from '../desk';
import { look } from '../looks';
import { Cut, Icon, Seg } from '../ui';

const STARTS = ['в полночь', 'в 1:00', 'в 2:00', 'в 3:00', 'в 4:00', 'в 5:00'];
/** Шкала короче четырёх часов ни к чему. */
const SHORT = 4;

/** Знаки слева от строки — словами. */
function Signs() {
  const m = look().marks;
  const rows: [string, string, string?][] = [
    ['Дело', 'отметить — нажать на кружок или провести по тексту', m.ring],
    ['Событие', 'совещание, поезд, командировка: его не отмечают', m.event],
    ['Заметка', 'просто запись на этот день', m.dash],
    ['Перенесено', 'справа написано, на какой день', m.arrow],
    ['Вычеркнуто', 'делать уже не нужно', m.cross],
    ['Главное', 'до трёх дел на день'],
  ];
  return (
    <div className="signs">
      <span className="small">Знаки слева от строки</span>
      <dl>
        {rows.map(([name, what, d]) => (
          <div key={name}>
            {d ? (
              <svg viewBox="0 0 28 28" aria-hidden="true">
                <path d={d} />
              </svg>
            ) : (
              <Icon name="star" size={17} stroke={2} />
            )}
            <dt>{name}</dt>
            <dd className="muted">{what}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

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
      <div className="field">
        <span>Страница дня</span>
        <Seg
          small
          label="Страница дня"
          value={desk.layout}
          options={[
            ['list', 'Одним списком'],
            ['parts', 'По разделам'],
          ]}
          onChange={desk.setLayout}
        />
      </div>
      <p className="small muted">По разделам — дела, события и заметки стоят отдельно. У каждого устройства своё.</p>
      <Signs />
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
