// «Итоги»: неделя, месяц или год. На компьютере слева — сколько и когда, справа — что именно: своими словами, осталось,
// сделано; на телефоне это один лист. «Личное» и «Рабочее» — и подпись к рисунку, и выбор: нажали — всё ниже только об этом.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { copy } from '@primus-fixer/kit/ui';
import { api, type Habit, type Ink, type StatLine, type Stats } from '../api';
import * as book from '../book';
import { MONTHS, MONTH_NAMES, SHORT, WEEKDAYS, add, brief, dayMonth, daysIn, diff, make, monday, parts, plural, range, stepMonth, weekday, whenText, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { forHabits, forStats, isOn } from '../filter';
import { runText, sumText } from '../habits';
import { FilterButton, FilterStrip } from '../page/Filter';
import { Columns, Key, Meter, Pole, Shade, Shades, Stack, levelOf, partsOf } from '../page/Charts';
import { beforeOf, beforeText, best, byWeekday, daily, daysText, hoursText, mine, pairOf, reportText, sumOf, tally, tasks, tenth, longOf, termFor, termOf, termTitle, together, total, usual, type Only } from '../stats';
import { Icon, Seg } from '../ui';
import { Halo } from './Week';

type Props = { s: Stats; only: Only };

/** До десяти дней — столбик у каждого, до двух месяцев — календарь, дальше — маленькие месяцы, а из дел — только главное. */
const COLUMNS = 10;
const MANY = 62;
const size = (s: Stats) => longOf([s.from, s.to]);
/** Есть и личное, и рабочее — есть из чего выбирать. */
const both = (s: Stats) => (['own', 'work'] as Ink[]).every((ink) => total(tally(s.days, ink)) > 0);

/** Самый высокий столбик недели: до семи дел клетка в полный размер, дальше — ниже. */
const TALL = 150;
/** Сколько меток показать. */
const TAGS = 6;

function Head({ s }: { s: Stats | null }) {
  const desk = useDeskContext();
  const { term, range: days, today, wide } = desk;
  const [from, to] = days;
  const pick = () => desk.openSheet({ type: 'span' });
  const back = term !== 'days' && to < today && (
    <button type="button" className="btn small" onClick={() => desk.setStatDay(today)}>
      {wide ? { week: 'Эта неделя', month: 'Этот месяц', year: 'Этот год' }[term] : 'Сейчас'}
    </button>
  );
  const [prev, next] = { week: ['Предыдущая неделя', 'Следующая неделя'], month: ['Предыдущий месяц', 'Следующий месяц'], year: ['Предыдущий год', 'Следующий год'], days: ['Столько же дней раньше', 'Столько же дней позже'] }[term];
  return (
    <header className="datehead plainhead months stathead">
      <h1 className="date range num">
        {term === 'days' ? (
          <button type="button" className="rangebtn" title="Выбрать другие дни" onClick={pick}>
            {termTitle(term, days, !wide)}
            <Icon name="down" size={16} stroke={2.2} />
          </button>
        ) : (
          termTitle(term, days, !wide)
        )}
      </h1>
      <div className="datebtns">
        {wide && back}
        <FilterButton />
        <button type="button" className="icon-btn" aria-label={prev} disabled={!!s?.first && from <= s.first} onClick={() => desk.page(-1)}>
          <Icon name="left" size={24} stroke={2} />
        </button>
        <button type="button" className="icon-btn" aria-label={next} disabled={to >= today} onClick={() => desk.page(1)}>
          <Icon name="right" size={24} stroke={2} />
        </button>
        {!wide && (
          <button type="button" className="icon-btn" aria-label="Закрыть итоги" onClick={() => desk.go(desk.came)}>
            <Icon name="x" size={24} stroke={2} />
          </button>
        )}
      </div>
      <Seg
        small
        label="Итоги за"
        value={term}
        options={[
          ['week', 'Неделя'],
          ['month', 'Месяц'],
          ['year', 'Год'],
          ['days', wide ? 'Свои дни' : 'Дни'],
        ]}
        onChange={(t) => {
          // Нажали на то, что и так выбрано, — к текущей неделе или месяцу; у своих дней — выбрать другие.
          if (t === 'days') return desk.span && term !== t ? desk.openSpan(desk.span) : pick();
          if (t === term) desk.setStatDay(today);
          desk.setTerm(t);
        }}
      />
      {!wide && back}
    </header>
  );
}

/** Сколько сделано, сколько было раньше и чьи дела считать. */
function Sum({ s, only, setOnly }: Props & { setOnly: (o: Only) => void }) {
  const { today } = useDeskContext();
  const t = tally(s.days, only);
  const of: [Ink, string, number, number][] = (['own', 'work'] as Ink[]).map((ink) => {
    const x = tally(s.days, ink);
    return [ink, ink === 'own' ? 'Личное' : 'Рабочее', x.done, total(x)];
  });
  const before = beforeText(s.term, s, today, only);
  // Несделанное показывают клетки столбиков; в календаре их нет — только слова.
  const rest = (
    [
      ['left', 'не сделано', t.left],
      ['ahead', 'впереди', t.ahead],
      ['dropped', 'вычеркнуто', t.dropped],
    ] as const
  ).filter(([, , n]) => n > 0);
  return (
    <section className="st-sum">
      <p className="st-big num">
        <span className="st-cap">Сделано</span> {t.done}
        <small> из {total(t)}</small>
      </p>
      {before && <p className="st-before">{before}</p>}
      <div className="st-keys">
        {both(s) && (
          <div className="chips" role="group" aria-label="Чьи дела считать">
            {of.map(([ink, name, n]) => (
              <button key={ink} type="button" className={`chip st-chip ${ink}${only === ink ? ' sel' : ''}`} aria-pressed={only === ink} onClick={() => setOnly(only === ink ? null : ink)}>
                <Key part={ink} />
                {name} <b className="num">{n}</b>
              </button>
            ))}
          </div>
        )}
        {rest.length > 0 && (
          <p className="st-rest">
            {rest.map(([part, name, n]) => (
              <span key={part}>
                {size(s) <= COLUMNS && <Key part={part} />}
                {name} <b className="num">{n}</b>
              </span>
            ))}
          </p>
        )}
      </div>
    </section>
  );
}

/** До десяти дней: у каждого столбик, клетка — дело. */
function DaysChart({ s, only }: Props) {
  const desk = useDeskContext();
  const list = s.days.map((d) => ({ ...d, of: partsOf(d.own, d.work, only), all: total(tally([d], only)), done: tally([d], only).done }));
  const most = Math.max(5, ...list.map((d) => d.all));
  const tall = Math.min(TALL, most * 20);
  return (
    <Columns label="Дела по дням" n={list.length}>
      {list.map((d) => {
        const w = weekday(d.day);
        const words = `${WEEKDAYS[w]}, ${dayMonth(d.day)}: ${d.all ? `сделано ${d.done} из ${d.all}` : 'дел нет'}`;
        return (
          <button key={d.day} type="button" className={`st-col${d.off ? ' off' : ''}`} aria-label={`${words}. Открыть страницу`} title={words} onClick={() => desk.openDay(d.day)}>
            <span className="st-foot" style={{ minHeight: tall + 20 }}>
              {d.all > 0 && (
                <span className="st-n num">
                  {d.done}/{d.all}
                </span>
              )}
              <Stack of={d.of} most={most} width={28} tall={tall} seed={d.day} />
            </span>
            <span className="st-day">
              <span className="ww">{SHORT[w]}</span>
              <span className="wn num">
                {parts(d.day).d}
                {d.day === desk.today && <Halo />}
              </span>
            </span>
          </button>
        );
      })}
    </Columns>
  );
}

const dayTitle = (d: Day, done: number, all: number) => `${dayMonth(d)}, ${WEEKDAYS[weekday(d)]}: ${all ? `сделано ${done} из ${all}` : 'дел нет'}`;

/** Месяц или несколько недель: календарь, где полный день заштрихован гуще. */
function MonthChart({ s, only }: Props) {
  const desk = useDeskContext();
  const list = s.days.map((d) => ({ day: d.day, off: d.off, done: tally([d], only).done, all: total(tally([d], only)) }));
  const most = Math.max(...list.map((d) => d.done));
  // Дни из двух месяцев: у первого числа — ещё и месяц.
  const cross = parts(s.from).m !== parts(s.to).m;
  const name = (d: Day, i: number) => (cross && (!i || parts(d).d === 1) ? `${parts(d).d}.${String(parts(d).m).padStart(2, '0')}` : parts(d).d);
  /** Справа от воскресенья или последнего дня — сколько за эту неделю; нажали — её итоги. */
  const week = (d: Day) => {
    const n = list.filter((x) => monday(x.day) === monday(d)).reduce((sum, x) => sum + x.done, 0);
    const what = `неделя ${range(...termOf('week', d))}`;
    return (
      <button key={`w${d}`} type="button" className="st-week num" disabled={monday(d) > desk.today} aria-label={`${what}: сделано ${n}. Открыть её итоги`} title={`Итоги: ${what}`} onClick={() => desk.openStats('week', monday(d))}>
        {n || ''}
      </button>
    );
  };
  return (
    <div className={`st-month ${only ?? ''}`} role="group" aria-label="Сделанное по дням">
      {[...SHORT, 'всего'].map((w) => (
        <span key={w} className="mw" aria-hidden="true">
          {w}
        </span>
      ))}
      {list.flatMap((d, i) => {
        const words = dayTitle(d.day, d.done, d.all);
        const cls = ['st-cell', d.off && 'off', d.day > desk.today && 'later'].filter(Boolean).join(' ');
        const cell = (
          <button key={d.day} type="button" className={cls} style={i ? undefined : { gridColumnStart: weekday(d.day) + 1 }} aria-label={`${words}. Открыть страницу`} title={words} onClick={() => desk.openDay(d.day)}>
            <span className="num">
              {name(d.day, i)}
              {d.day === desk.today && <Halo />}
            </span>
            <Shade level={levelOf(d.done, most)} seed={d.day} />
          </button>
        );
        return weekday(d.day) === 6 || i === list.length - 1 ? [cell, week(d.day)] : [cell];
      })}
    </div>
  );
}

/** Год или много месяцев: маленькие календари; нажали — итоги месяца. */
function MonthsChart({ s, only }: Props) {
  const desk = useDeskContext();
  const done = new Map(s.days.map((d) => [d.day, tally([d], only).done]));
  const most = Math.max(...done.values());
  const first = parts(s.from);
  const last = parts(s.to);
  const months = Array.from({ length: (last.y - first.y) * 12 + last.m - first.m + 1 }, (_, i) => stepMonth(first, i));
  return (
    <div className={`st-year ${only ?? ''}`} role="group" aria-label="Сделанное по месяцам">
      {months.map(({ y, m }) => {
        const start = make(y, m, 1);
        const days = Array.from({ length: daysIn(y, m) }, (_, i) => add(start, i));
        const n = days.reduce((sum, d) => sum + (done.get(d) ?? 0), 0);
        const later = start > desk.today;
        const cells = [...Array.from({ length: weekday(start) }, () => null), ...days.map((d) => (done.has(d) ? levelOf(done.get(d)!, most) : null))];
        const name = MONTH_NAMES[m - 1];
        return (
          <button key={start} type="button" className="st-mini" disabled={later} aria-label={`${name}: сделано ${n}. Открыть итоги месяца`} onClick={() => desk.openStats('month', start)}>
            <span className="st-mini-head">
              <span>{name}</span>
              {!later && <span className="num">{n || ''}</span>}
            </span>
            <Shades cells={cells} cols={7} size={12} gap={2} seed={start} />
          </button>
        );
      })}
    </div>
  );
}

/** В какие дни недели делается больше. */
function Weekdays({ s, only }: Props) {
  const { today } = useDeskContext();
  const list = byWeekday(s, today, only);
  if (size(s) < 28 || list.filter((x) => x !== null).length < 7) return null;
  const most = Math.max(...list.map((x) => x ?? 0));
  if (!most) return null;
  return (
    <section className={`st-part st-avg ${only ?? ''}${size(s) <= MANY ? ' under' : ''}`}>
      <h2 className="sec">В среднем по дням недели</h2>
      <Columns label="В среднем сделано по дням недели">
        {list.map((x, i) => (
          <div key={SHORT[i]} className={`st-col${i > 4 ? ' off' : ''}`}>
            <span className="st-foot" style={{ minHeight: 84 }}>
              <span className="st-n num">{tenth(x!)}</span>
              <Pole part={x! / most} tall={64} seed={`avg/${i}`} />
            </span>
            <span className="ww">{SHORT[i]}</span>
          </div>
        ))}
      </Columns>
    </section>
  );
}

function Figures({ s, only }: Props) {
  const { today } = useDeskContext();
  const rows: [string, ReactNode][] = [];
  const [done, all] = pairOf(s.main, only);
  if (all) rows.push(['Главное', `${done} из ${all}`]);
  if (size(s) > COLUMNS) {
    const days = usual(s, today, only);
    const top = best(s, only);
    if (days) rows.push(['Обычно за день', days]);
    if (top && top.n > 1) rows.push(['Больше всего за день', `${tasks(top.n)}, ${dayMonth(top.day)}`]);
  }
  const busy = only ? s.busy[only] : s.busy.all;
  if (busy) rows.push(['Занято по часам', only || !s.busy.work || !s.busy.own ? hoursText(busy) : `${hoursText(busy)}, рабочее\u00a0—\u00a0${hoursText(s.busy.work)}`]);
  const moved = sumOf(s.moved, only);
  if (moved) rows.push(['Перенесено на другой день', tasks(moved)]);
  if (!rows.length) return null;
  return (
    <dl className="st-figs">
      {rows.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd className="num">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

function HabitsPart({ list }: { list: Habit[] }) {
  const desk = useDeskContext();
  if (!list.length) return null;
  return (
    <section className="st-part">
      <h2 className="sec">Привычки</h2>
      {list.map((h) => (
        <button key={h.id} type="button" className={`st-row ${h.ink}`} title={runText(h) || undefined} onClick={() => desk.openSheet({ type: 'habit', id: h.id })}>
          <span className="t">{h.text}</span>
          <Meter part={h.plan ? h.done.length / h.plan : 1} ink={h.ink} seed={h.id} track />
          <span className="num">{sumText(h)}</span>
        </button>
      ))}
    </section>
  );
}

function TagsPart({ s, only }: Props) {
  const desk = useDeskContext();
  const all = s.tags.map((t) => ({ name: t.name, n: pairOf(t, only)[0], ink: (only ?? (t.work[0] > t.own[0] ? 'work' : 'own')) as Ink })).filter((t) => t.n > 0).sort((a, b) => b.n - a.n);
  const list = all.slice(0, TAGS);
  if (!list.length) return null;
  return (
    <section className="st-part">
      <h2 className="sec">Сделано по меткам</h2>
      {list.map((t) => (
        <button
          key={t.name}
          type="button"
          className={`st-row ${t.ink}`}
          title={`Найти всё с меткой #${t.name}`}
          onClick={() => {
            desk.go('search');
            desk.setQuery(`#${t.name}`);
          }}
        >
          <span className="t">#{t.name}</span>
          <Meter part={t.n / list[0].n} ink={t.ink} seed={t.name} />
          <span className="num">{t.n}</span>
        </button>
      ))}
    </section>
  );
}

function EventsPart({ s, only }: Props) {
  const desk = useDeskContext();
  const list = mine(s.events, only);
  if (!list.length) return null;
  const inside = (a: Day, b: Day) => diff(a < s.from ? s.from : a, b > s.to ? s.to : b) + 1;
  const days = list.reduce((n, e) => n + inside(e.day, e.until), 0);
  return (
    <section className="st-part">
      <h2 className="sec st-both">
        События на несколько дней
        {size(s) > COLUMNS && (
          <span className="st-aside num" aria-label={`Всего ${daysText(days)}`}>
            {daysText(days)}
          </span>
        )}
      </h2>
      {list.map((e) => {
        // Итоги поездки — за её дни; ещё не началась или они и так открыты — её первая страница.
        const over = e.day <= desk.today && !(e.day === s.from && e.until === s.to);
        return (
          <button key={e.id} type="button" className={`st-row plainrow ${e.ink}`} title={over ? 'Итоги за эти дни' : 'Открыть первый день'} onClick={() => (over ? desk.openSpan([e.day, e.until]) : desk.openDay(e.day))}>
            <span className="t">{e.text}</span>
            <span className="num">{range(e.day, e.until, true)}</span>
          </button>
        );
      })}
    </section>
  );
}

/** Своими словами: что вышло и что поменять. Слова недель видны в месяце, слова месяцев — в году. */
function WordsPart({ s }: { s: Stats }) {
  const desk = useDeskContext();
  const { term } = s;
  // У своих дней своей строки нет: видно только написанное за недели или месяцы внутри них.
  const own = term !== 'days';
  const saved = s.words.find((w) => w.term === term)?.text ?? '';
  const inner = s.words.filter((w) => w.term !== term);
  const [text, setText] = useState(saved);
  const [session] = useState(() => `words-${term}-${s.from}-${Date.now()}`);
  const field = useRef<HTMLTextAreaElement>(null);
  const kept = useRef(saved);
  // Правка пришла с другого устройства, а здесь сейчас не пишут.
  useEffect(() => {
    if (document.activeElement !== field.current) setText(saved);
    kept.current = saved;
  }, [saved]);
  useLayoutEffect(() => {
    const el = field.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight}px`;
  }, [text]);
  const save = (value: string) => {
    if (value.trim() === kept.current) return;
    kept.current = value.trim();
    void desk.run(() => api.wordsSave({ term, from: s.from, text: value }, session));
  };
  // Остановились на полторы секунды — записано, как и на странице.
  useEffect(() => {
    if (text.trim() === kept.current) return;
    const t = window.setTimeout(() => save(text), 1500);
    return () => window.clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [text]);
  if (!own && !inner.length) return null;
  return (
    <section className="st-words">
      {/* Нажали на заголовок — пишем: сама строка на телефоне ниже пальца. */}
      <div className="st-title" onClick={() => field.current?.focus()}>
        <h2 className="sec">Своими словами</h2>
      </div>
      {own && (
      <div className="st-line">
        <textarea ref={field} rows={1} className="hand" aria-label="Итоги своими словами" placeholder="Что вышло, что нет, что поменять" value={text} onChange={(e) => setText(e.target.value)} onBlur={() => save(text)} />
      </div>
      )}
      {inner.map((w) => {
        const t = w.term === 'week' ? 'week' : 'month';
        const days = termOf(t, w.from);
        return (
          <button key={w.from} type="button" className="st-line st-inner" title={`Итоги за ${termFor(t, days)}`} onClick={() => desk.openStats(t, w.from)}>
            <span className="st-date num">{t === 'week' ? days.map((d) => parts(d).d).join('–') : MONTHS[parts(w.from).m - 1].slice(0, 3)}</span>
            <span className="hand">{w.text}</span>
          </button>
        );
      })}
    </section>
  );
}

/** Дни не из одного месяца: на полях нужен и месяц. */
const far = (s: Stats) => s.from.slice(0, 7) !== s.to.slice(0, 7);
/** Дата на полях: «21 пн», а когда месяцев несколько — «21 дек». */
const DateText = ({ day, month }: { day: Day; month?: boolean }) =>
  month ? (
    <>{brief(day)}</>
  ) : (
    <>
      {parts(day).d} <small>{SHORT[weekday(day)]}</small>
    </>
  );

/** Что осталось: не сделано на своих страницах и ушло дальше. */
function RestPart({ s, only }: Props) {
  const desk = useDeskContext();
  const { today } = desk;
  const left = together(mine(s.left, only));
  const moves = (l: StatLine) => l.moves > 1 && `переносили ${l.moves} ${plural(l.moves, 'раз', 'раза', 'раз')}`;
  const list = [
    ...left.map((l) => ({ ...l, on: l.day as Day | null, more: l.days.length > 1 ? daysText(l.days.length) : moves(l) })),
    // Ушедшее открывается там, где оно теперь.
    ...mine(s.later, only).map((l) => ({ ...l, on: l.to, more: [`→ ${whenText(l.to, today)}`, moves(l)].filter(Boolean).join(', ') })),
  ];
  if (!list.length) return null;
  return (
    <section>
      <div className="st-title">
        <h2 className="sec">Осталось</h2>
        {left.some((l) => !l.repeat) && (
          <button type="button" className="btn small" onClick={() => desk.openSheet({ type: 'left', term: s.term })}>
            Разобрать
          </button>
        )}
      </div>
      {list.map((l, i) => (
        <button key={l.id} type="button" className={`st-line st-open ${l.ink}`} onClick={() => desk.reveal({ id: l.id, day: l.on })}>
          <span className={`st-date num${far(s) ? ' long' : ''}`}>{l.day !== list[i - 1]?.day && <DateText day={l.day} month={far(s)} />}</span>
          <span className={`hand${l.main ? ' main' : ''}`}>
            <span>{l.text}</span>
            {l.more && <small>{l.more}</small>}
          </span>
        </button>
      ))}
    </section>
  );
}

function DonePart({ s, only }: Props) {
  const desk = useDeskContext();
  const long = size(s) > MANY;
  const list = mine(s.done, only);
  if (!list.length) return null;
  return (
    <section>
      <div className="st-title">
        <h2 className="sec">{long ? 'Главное' : 'Что сделано'}</h2>
        <button
          type="button"
          className="btn small"
          onClick={() => {
            copy(reportText(s, only, forStats(desk.filter)));
            desk.say('Скопировано: можно вставить в письмо или отчёт');
          }}
        >
          <Icon name="copy" size={17} />
          Скопировать
        </button>
      </div>
      {daily(list).map(([day, lines]) => (
        <div key={day} className="st-group">
          <button type="button" className={`st-date num${far(s) ? ' long' : ''}`} title={`Открыть ${dayMonth(day)}, ${WEEKDAYS[weekday(day)]}`} onClick={() => desk.openDay(day)}>
            <DateText day={day} month={far(s)} />
          </button>
          <ul>
            {lines.map((l) => (
              <li key={l.id} className={`hand ${l.ink}${l.main && !long ? ' main' : ''}`}>
                <span>{l.text}</span>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </section>
  );
}

export default function StatsScreen() {
  const desk = useDeskContext();
  const { term, range: days, today, wide } = desk;
  const [from, to] = days;
  const filter = forStats(desk.filter);
  const s = book.useStats({ term, from, to, before: beforeOf(term, days, today), filter });
  const habits = book.useHabits(from, to);
  const [picked, setOnly] = useState<Only>(null);
  // Пока читается соседний период, на экране прежний — и показан он так, как его читали.
  const old = !!s && (s.from !== from || s.to !== to);
  const box = useRef<HTMLDivElement>(null);
  // Другой период — с начала листа.
  useEffect(() => {
    const page = box.current?.closest('.statpage');
    [page, ...(page?.querySelectorAll('.leaf-scroll') ?? [])].forEach((el) => el && (el.scrollTop = 0));
  }, [from, to]);
  const page = (body: ReactNode) => (
    <div className="page statpage">
      <Head s={s} />
      <FilterStrip />
      {body}
    </div>
  );
  if (!s) return page(null);
  const empty = !total(tally(s.days, null)) && !s.events.length;
  // Личное или рабочее уже выбрано в фильтре — рисунки того же цвета, и выбирать здесь не из чего.
  const only = filter.ink ?? (both(s) ? picked : null);
  const props = { s, only };
  const n = size(s);
  const Chart = n <= COLUMNS ? DaysChart : n <= MANY ? MonthChart : MonthsChart;
  const mineHabits = forHabits(filter) ? mine(habits ?? [], only).filter((h) => h.plan > 0 || h.done.length > 0) : [];
  const numbers = (
    <>
      <Sum {...props} setOnly={setOnly} />
      <div data-pager>
        <Chart {...props} />
        {n > COLUMNS && <p className="st-hint">Чем гуще клетка, тем больше сделано за день.</p>}
      </div>
      <Weekdays {...props} />
      <Figures {...props} />
    </>
  );
  const more = (
    <>
      <HabitsPart list={mineHabits} />
      <TagsPart {...props} />
      <EventsPart {...props} />
    </>
  );
  const words = <WordsPart key={`${s.term}${s.from}${s.to}`} s={s} />;
  const cls = `leaf-scroll${old ? ' old' : ''}`;
  if (empty)
    return page(
      <div className="leaf-scroll">
        <p className="hempty">{isOn(filter) ? 'С таким фильтром дел здесь нет.' : `${{ week: 'На этой неделе', month: 'В этом месяце', year: 'В этом году', days: 'В эти дни' }[s.term]} дел не было.`}</p>
      </div>,
    );
  return page(
    wide ? (
      <div className="st-leaves" ref={box} key={s.term}>
        <div className={`${cls} st-numbers`}>
          {numbers}
          {more}
        </div>
        <div className={cls}>
          <div className="rows st-lines">
            {words}
            <RestPart {...props} />
            <DonePart {...props} />
          </div>
        </div>
      </div>
    ) : (
      <div className="st-leaves" ref={box} key={s.term}>
        <div className={`${cls} st-numbers`}>
          {numbers}
          <div className="rows st-lines">{words}</div>
          <div className="rows st-lines roomy">
            <RestPart {...props} />
          </div>
          {more}
          <div className="rows st-lines">
            <DonePart {...props} />
          </div>
        </div>
      </div>
    ),
  );
}
