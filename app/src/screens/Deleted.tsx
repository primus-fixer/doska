// «Недавно удалённые»: 30 дней строку можно вернуть на её страницу.
import { useEffect, useState } from 'react';
import { api, type Deleted } from '../api';
import { useNow } from '../book';
import { dayMonth } from '../dates';
import { useDeskContext } from '../desk';
import { Cut } from '../ui';

export default function DeletedSection() {
  const desk = useDeskContext();
  const now = useNow();
  const [list, setList] = useState<Deleted[]>([]);
  useEffect(() => {
    let alive = true;
    api.deleted().then(
      (l) => alive && setList(l),
      () => undefined,
    );
    return () => {
      alive = false;
    };
  }, [now]);
  return (
    <Cut id="deleted" title="Недавно удалённые" hint={list.length ? String(list.length) : 'пусто'}>
      <p className="small muted">Удалённое хранится 30 дней и возвращается на свою страницу.</p>
      {list.map((d) => (
        <div key={d.id} className="row">
          <span className="row-label">
            <span className={`hand ${d.ink}`}>{d.text}</span>
            <span className="small muted">
              {d.repeat ? `${d.repeat}, с ` : ''}
              {d.habit ? 'привычка' : d.day ? dayMonth(d.day, desk.today) : 'без даты'}
            </span>
          </span>
          <button
            type="button"
            className="btn line small"
            onClick={() => {
              setList((l) => l.filter((x) => x.id !== d.id));
              const open = d.habit ? () => desk.openHabits(desk.today) : d.day ? () => desk.openDay(d.day!) : () => desk.go('someday');
              void desk.act(d.habit ? 'Привычка возвращена' : 'Возвращено на страницу', () => api.lineRestore(d.id), open);
            }}
          >
            Вернуть
          </button>
        </div>
      ))}
    </Cut>
  );
}
