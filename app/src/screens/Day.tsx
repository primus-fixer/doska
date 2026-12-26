// Страница дня: дата, полоска недоделанного, список и шкала «По часам» — рядом на широком окне, по очереди на телефоне.
// Второй вид — по разделам: сверху дела и шкала, снизу события и заметки; на телефоне они идут друг под другом.
import { openMenu, type MenuItem } from '@primus-fixer/kit/ui';
import type { Kind } from '../api';
import { linesOf, useLeftovers, usePage } from '../book';
import { MONTHS, WEEKDAYS, dayMonth, monday, near, parts, weekday, type Day } from '../dates';
import { useDeskContext, type Printed } from '../desk';
import { fits, isOn } from '../filter';
import { busyText } from '../hours';
import { FilterButton, FilterStrip } from '../page/Filter';
import { HabitStrip } from '../page/Habits';
import { Hours } from '../page/Hours';
import { Rows } from '../page/Rows';
import { Icon, Seg } from '../ui';

/** Сколько дел сделано и сколько всего: следы, события и заметки не считаются. */
export function doneOf(day: Day | null, page: ReturnType<typeof usePage>): [number, number] {
  const tasks = linesOf(page).filter((l) => l.kind === 'task' && !l.moved && l.day === day);
  return [tasks.filter((l) => l.state === 'done').length, tasks.length];
}

/** Печать страницы: на компьютере — значком, на телефоне — в меню «Ещё» вместе с тем, что нужно изредка. */
export function PrintButton({ what }: { what: Printed }) {
  const desk = useDeskContext();
  const print = () => desk.openSheet({ type: 'print', what });
  if (!desk.wide) {
    // На узком телефоне и при крупном шрифте лупа и значок итогов сверху не помещаются — они здесь.
    const seen = (button: string) => !!document.querySelector<HTMLElement>(`.datebtns ${button}`)?.offsetParent;
    const items = (): MenuItem[] =>
      what === 'day'
        ? [
            ...(seen('.find') ? [] : [{ label: 'Поиск', icon: 'search', run: () => desk.go('search') }]),
            desk.layout === 'parts' ? { label: 'Одним списком', icon: 'lines', run: () => desk.setLayout('list') } : { label: 'По разделам', icon: 'parts', run: () => desk.setLayout('parts') },
            { label: 'Напечатать день', icon: 'print', run: print },
            { label: 'Поставить набор…', icon: 'calendar', run: desk.openSets },
            { label: 'Привычки', icon: 'habits', run: () => desk.openHabits(desk.day) },
            { label: 'Итоги недели', icon: 'stats', run: () => desk.openStats('week', desk.day) },
          ]
        : [
            ...(desk.week === monday(desk.today) ? [] : [{ label: 'Эта неделя', icon: 'week', run: () => desk.setWeek(monday(desk.today)) }]),
            { label: 'Напечатать неделю', icon: 'print', run: print },
            ...(desk.week > desk.today || seen('.stats-btn') ? [] : [{ label: 'Итоги недели', icon: 'stats', run: () => desk.openStats('week', desk.week) }]),
          ];
    return (
      <button type="button" className="icon-btn" aria-label="Ещё" aria-haspopup="menu" onClick={(e) => openMenu(e, 'Ещё', items())}>
        <Icon name="dots" size={22} stroke={3} />
      </button>
    );
  }
  return (
    <button type="button" className="icon-btn" aria-label="Напечатать" title="Напечатать (Ctrl+P)" onClick={print}>
      <Icon name="print" size={21} />
    </button>
  );
}

/** Итоги недели или месяца — из их верхней строки; `text` — сколько сделано, если это видно рядом. У будущего итогов нет. */
export function StatsButton({ term, day, text }: { term: 'week' | 'month'; day: Day; text?: string }) {
  const desk = useDeskContext();
  if (day > desk.today) return text ? <p className="sum">{text}</p> : null;
  const label = `Итоги ${term === 'week' ? 'недели' : 'месяца'}`;
  return (
    <button type="button" className={text ? 'sum to-stats' : 'icon-btn stats-btn'} aria-label={text ? `${text}. ${label}` : label} title={`${label} (S)`} onClick={() => desk.openStats(term, day)}>
      <Icon name="stats" size={text ? 18 : 21} stroke={2} />
      {text}
    </button>
  );
}

/** Вид страницы: одним списком или по разделам. */
function LayoutButton() {
  const desk = useDeskContext();
  const on = desk.layout === 'parts';
  const label = on ? 'Одним списком' : 'По разделам: дела, события, заметки';
  return (
    <button type="button" className={`icon-btn${on ? ' on' : ''}`} aria-label="По разделам" aria-pressed={on} title={label} onClick={() => desk.setLayout(on ? 'list' : 'parts')}>
      <Icon name="parts" size={20} />
    </button>
  );
}

function DateHead({ day }: { day: Day }) {
  const desk = useDeskContext();
  const page = desk.show(usePage(day));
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
          <button type="button" className="icon-btn find" aria-label="Поиск" onClick={() => desk.go('search')}>
            <Icon name="search" size={22} stroke={2} />
          </button>
        )}
        {desk.wide && <LayoutButton />}
        {desk.wide && <PrintButton what="day" />}
        <button type="button" className="icon-btn" aria-label="Предыдущий день" onClick={() => desk.flip(-1)}>
          <Icon name="left" size={24} stroke={2} />
        </button>
        <button type="button" className="icon-btn" aria-label="Следующий день" onClick={() => desk.flip(1)}>
          <Icon name="right" size={24} stroke={2} />
        </button>
        {!desk.wide && <PrintButton what="day" />}
      </div>
      <div className="sumrow">
        <p className="sum">
          {page && all > 0 && (
            <>
              <span className="sum-word">Сделано </span>
              {done} из {all}
            </>
          )}
          {page && !all && 'Дел нет'}
        </p>
        <FilterButton />
      </div>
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

/** «Вчера осталось 3» — утром, пока недоделанное не разобрали. Включён фильтр — сколько из них под него подходит. */
function Strip() {
  const desk = useDeskContext();
  const all = desk.now?.left ?? 0;
  const list = useLeftovers();
  const left = isOn(desk.filter) ? (list?.filter((l) => fits(l, desk.filter)).length ?? 0) : all;
  if (!all || !left) return null;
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

/** Раздел внизу листа: события или заметки. */
function Part({ day, kind, title }: { day: Day; kind: Kind; title: string }) {
  return (
    <section className="part" aria-label={title}>
      <h2 className="sec">{title}</h2>
      <div className="leaf-scroll" key={day}>
        <Rows day={day} area="list" part={kind} />
      </div>
    </section>
  );
}

export default function DayScreen() {
  const desk = useDeskContext();
  const { day, wide, view } = desk;
  const page = usePage(day);
  if (!day) return null;
  const list = wide || view === 'list';
  const parts = desk.layout === 'parts';
  return (
    <div className={`page spread${parts ? ' parts' : ''}`}>
      <section className="leaf">
        <DateHead day={day} />
        <FilterStrip hidden={desk.hidden([page])} />
        {list && (
          <div className="leaf-scroll" key={day} data-turn={desk.turn || undefined}>
            <Turned />
            {day === desk.today && <Strip />}
            <Rows day={day} area="list" part={parts ? 'task' : undefined} />
            {parts && !wide && (
              <>
                <h2 className="sec part-head">События</h2>
                <Rows day={day} area="list" part="event" />
                <h2 className="sec part-head">Заметки</h2>
                <Rows day={day} area="list" part="note" />
              </>
            )}
          </div>
        )}
        {!wide && !list && <Hours day={day} key={`h${day}`} />}
        {parts && wide ? (
          <div className="low">
            <Part day={day} kind="event" title="События" />
            <HabitStrip day={day} />
          </div>
        ) : (
          <HabitStrip day={day} />
        )}
      </section>
      {wide && (
        <section className="leaf">
          <header className="datehead second">
            <h2 className="sec">По часам</h2>
            <p className="sum">{page ? busyText(linesOf(page), desk.now?.start ?? 0) : ''}</p>
          </header>
          <Hours day={day} key={`h${day}`} />
          {parts && (
            <div className="low">
              <Part day={day} kind="note" title="Заметки" />
            </div>
          )}
        </section>
      )}
    </div>
  );
}
