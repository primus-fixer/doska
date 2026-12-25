// Страница дня: дата, полоска недоделанного, список и шкала «По часам» — рядом на широком окне, по очереди на телефоне.
import { linesOf, usePage } from '../book';
import { MONTHS, WEEKDAYS, dayMonth, near, parts, weekday, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { Hours, busyText } from '../page/Hours';
import { Rows } from '../page/Rows';
import { Icon, Seg } from '../ui';

/** Сколько дел сделано и сколько всего: следы, события и заметки не считаются. */
export function doneOf(day: Day | null, page: ReturnType<typeof usePage>): [number, number] {
  const tasks = linesOf(page).filter((l) => l.kind === 'task' && !l.moved && l.day === day);
  return [tasks.filter((l) => l.state === 'done').length, tasks.length];
}

function DateHead({ day }: { day: Day }) {
  const desk = useDeskContext();
  const page = usePage(day);
  const { d, m, y } = parts(day);
  const [done, all] = doneOf(day, page);
  const words = [WEEKDAYS[weekday(day)], near(day, desk.today) || (y !== parts(desk.today).y ? String(y) : '')].filter(Boolean).join(', ');
  return (
    <header className="datehead">
      <h1 className="datewrap">
        <button
          type="button"
          className={`date${(page?.off ?? weekday(day) > 4) ? ' off' : ''}`}
          title="Открыть календарь"
          aria-label={`${dayMonth(day)}, ${WEEKDAYS[weekday(day)]}. Открыть календарь`}
          onClick={() => desk.openSheet({ type: 'jump' })}
        >
          <span className="dn num">{d}</span>
          <span className="dm num">
            {MONTHS[m - 1]}
            <Icon name="down" size={16} stroke={2.2} />
          </span>
          <span className="dw">{words}</span>
        </button>
      </h1>
      <div className="datebtns">
        {/* На телефоне «Сегодня» — внизу, а здесь — лупа. */}
        {desk.wide ? (
          day !== desk.today && (
            <button type="button" className="btn small" onClick={() => desk.openDay(desk.today)}>
              Сегодня
            </button>
          )
        ) : (
          <button type="button" className="icon-btn" aria-label="Поиск" onClick={() => desk.go('search')}>
            <Icon name="search" size={22} stroke={2} />
          </button>
        )}
        <button type="button" className="icon-btn" aria-label="Предыдущий день" onClick={() => desk.flip(-1)}>
          <Icon name="left" size={24} stroke={2} />
        </button>
        <button type="button" className="icon-btn" aria-label="Следующий день" onClick={() => desk.flip(1)}>
          <Icon name="right" size={24} stroke={2} />
        </button>
      </div>
      <p className="sum">{!page ? '' : all ? `Сделано ${done} из ${all}` : 'Дел нет'}</p>
      {!desk.wide && (
        <Seg
          small
          label="Вид страницы"
          value={desk.view}
          options={[
            ['list', 'Список'],
            ['hours', 'По часам'],
          ]}
          onChange={desk.setView}
        />
      )}
    </header>
  );
}

/** «Вчера осталось 3» — утром, пока недоделанное не разобрали. */
function Strip() {
  const desk = useDeskContext();
  const left = desk.now?.left ?? 0;
  if (!left) return null;
  return (
    <div className="strip">
      <span>
        {desk.now?.yesterday ? 'Вчера осталось' : 'С прошлых дней осталось'} <b className="num">{left}</b>
      </span>
      <button type="button" className="btn small primary" onClick={() => desk.openSheet({ type: 'left' })}>
        Разобрать
      </button>
    </div>
  );
}

/** Наступил новый день, а открыта прежняя страница: сама она не перелистывается. */
function Turned() {
  const desk = useDeskContext();
  if (!desk.turned) return null;
  return (
    <div className="strip" role="status">
      <span>Наступило {dayMonth(desk.today)}</span>
      <button type="button" className="btn small primary" onClick={() => desk.go('day')}>
        Открыть
      </button>
    </div>
  );
}

export default function DayScreen() {
  const desk = useDeskContext();
  const { day, wide, view } = desk;
  const page = usePage(day);
  if (!day) return null;
  const list = wide || view === 'list';
  return (
    <div className="page spread">
      <section className="leaf">
        <DateHead day={day} />
        {list && (
          <div className="leaf-scroll" key={day} data-turn={desk.turn || undefined}>
            <Turned />
            {day === desk.today && <Strip />}
            <Rows day={day} area="list" />
          </div>
        )}
        {!wide && !list && <Hours day={day} key={`h${day}`} />}
      </section>
      {wide && (
        <section className="leaf">
          <header className="datehead second">
            <h2 className="sec">По часам</h2>
            <p className="sum">{page ? busyText(linesOf(page), desk.now?.start ?? 0) : ''}</p>
          </header>
          <Hours day={day} key={`h${day}`} />
        </section>
      )}
    </div>
  );
}
