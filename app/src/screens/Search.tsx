// Поиск по всем страницам: слово из дела, заметки, подпункта или метка. Нажали на найденное — открылась его страница.
import { Fragment, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { api, type Found, type Hit, type Spots } from '../api';
import { useTags, useVersion } from '../book';
import { clock, dayMonth, near, plural, range, type Day } from '../dates';
import { useDeskContext } from '../desk';
import { NO_FILTER, isOn } from '../filter';
import { FilterButton, FilterStrip } from '../page/Filter';
import { termOf, termTitle } from '../stats';
import { Icon } from '../ui';

/** Сколько ждать после последней буквы: искать на каждую — лишнее. */
const PAUSE = 120;
/** Сколько меток показать, пока ничего не ищут. */
const TAGS = 24;

/** Текст с выделенными словами. */
function marked(text: string, spots: Spots): ReactNode {
  const out: ReactNode[] = [];
  let at = 0;
  for (const [a, b] of spots) {
    out.push(text.slice(at, a), <mark key={a}>{text.slice(a, b)}</mark>);
    at = b;
  }
  return [...out, text.slice(at)].map((x, i) => <Fragment key={i}>{x}</Fragment>);
}

const dayText = (h: Hit, today: Day): string => {
  if (!h.day) return 'без даты';
  if (h.until) return range(h.day, h.until);
  const day = near(h.day, today) || dayMonth(h.day, today);
  return h.time ? `${day}, ${clock(h.time)}` : day;
};

const ALSO = { note: 'заметка', sub: 'подпункт', tag: 'метка' };

export default function SearchScreen() {
  const desk = useDeskContext();
  const { query, setQuery, wide, today, filter } = desk;
  const tags = useTags();
  const version = useVersion();
  const [found, setFound] = useState<(Found & { q: string }) | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const turn = useRef(0);

  // Вернулись к поиску — запрос на месте, а новый пишется поверх. Слова готовятся заранее, пока его пишут.
  useEffect(() => {
    field.current?.focus({ preventScroll: true });
    field.current?.select();
    if (!query) void api.find('', NO_FILTER).catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const mine = ++turn.current;
    const q = query.trim();
    if (!q && !isOn(filter)) return setFound(null);
    const t = window.setTimeout(
      () =>
        api.find(q, filter).then(
          (f) => mine === turn.current && setFound({ ...f, q }),
          (e) => mine === turn.current && desk.say(String(e)),
        ),
      found ? PAUSE : 0,
    );
    return () => window.clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, version, filter]);

  /** Стрелки ходят по найденному, Enter в поле открывает первое. */
  const keys = (e: KeyboardEvent<HTMLElement>) => {
    const all = [...e.currentTarget.querySelectorAll<HTMLElement>('.search-field input, .fline')];
    const at = all.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const to = all[at + (e.key === 'ArrowDown' ? 1 : -1)];
      if (!to) return;
      e.preventDefault();
      to.focus();
    } else if (e.key === 'Enter' && at === 0 && !e.nativeEvent.isComposing && all[1]) {
      e.preventDefault();
      all[1].click();
    } else if (e.key === 'Escape' && query) {
      setQuery('');
      field.current?.focus();
    }
  };

  const q = query.trim();
  const on = isOn(filter);
  const groups: [string, Hit[]][] = found ? [['Впереди', found.ahead], ['Раньше', found.past], ['Без даты', found.loose]] : [];
  const shown = groups.reduce((n, [, list]) => n + list.length, found?.said.length ?? 0);
  const count = found?.all ? `Нашлось ${found.all}` : '';
  const enough = [...q.replace(/^#/, '')].length > 1;
  return (
    <div className="page">
      <section className="leaf">
        <header className="datehead plainhead">
          <h1 className="date range num">Поиск</h1>
          <div className="datebtns">
            <p className="sum" role="status">
              {count}
            </p>
            <FilterButton />
            {!wide && (
              <button
                type="button"
                className="icon-btn"
                aria-label="Закрыть поиск"
                onClick={() => {
                  setQuery('');
                  desk.go('day');
                }}
              >
                <Icon name="x" size={24} stroke={2} />
              </button>
            )}
          </div>
        </header>
        <FilterStrip />
        <div className="leaf-scroll searchbox" onKeyDown={keys}>
          <div className="search-field">
            <Icon name="search" />
            <input
              ref={field}
              type="search"
              placeholder="Слово или #метка"
              aria-label="Поиск по всем страницам"
              autoComplete="off"
              autoCapitalize="off"
              spellCheck={false}
              enterKeyHint="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
            {query && (
              <button
                type="button"
                className="clear"
                aria-label="Очистить"
                onClick={() => {
                  setQuery('');
                  field.current?.focus();
                }}
              >
                <Icon name="x" size={18} />
              </button>
            )}
          </div>
          {!q && !on && (
            <>
              <p className="small muted">Ищет в делах, заметках, подпунктах, метках и итогах — слово в любой форме и даже не в той раскладке.</p>
              {tags.length > 0 && (
                <div className="chips" role="group" aria-label="Метки">
                  {tags.slice(0, TAGS).map((t) => (
                    <button key={t.name} type="button" className="chip" onClick={() => setQuery(`#${t.name}`)}>
                      #{t.name}
                    </button>
                  ))}
                </div>
              )}
            </>
          )}
          {(q || on) && found && (
            <div className="results">
              {found.other && (
                <p className="small muted">
                  По «{found.q}» ничего нет — вот что есть по «{found.other}».
                </p>
              )}
              {!shown && (enough || on) && (
                <p className="muted" role="status">
                  {on ? 'С таким фильтром ничего не нашлось.' : 'Ничего не нашлось.'}
                </p>
              )}
              {groups.map(
                ([title, list]) =>
                  list.length > 0 && (
                    <section key={title} className="found">
                      <h2 className="small muted">{title}</h2>
                      {list.map((h) => (
                        <button key={h.id} type="button" className={`fline ${h.ink}${h.state ? ` is-${h.state}` : ''}`} onClick={() => desk.reveal(h)}>
                          <span className="fbody">
                            <span className="t">{marked(h.text, h.spots)}</span>
                            {(h.also || h.repeat) && (
                              <span className="small muted fmore">
                                {h.also && (
                                  <>
                                    {ALSO[h.also.what]}: {marked(h.also.text, h.also.spots)}
                                  </>
                                )}
                                {h.also && h.repeat && ' · '}
                                {h.repeat?.label}
                              </span>
                            )}
                          </span>
                          <span className="when">{dayText(h, today)}</span>
                        </button>
                      ))}
                    </section>
                  ),
              )}
              {found.said.length > 0 && (
                <section className="found">
                  <h2 className="small muted">Итоги своими словами</h2>
                  {found.said.map((s) => (
                    <button key={`${s.term}${s.from}`} type="button" className="fline said" onClick={() => desk.openStats(s.term, s.from)}>
                      <span className="fbody">
                        <span className="t">{marked(s.text, s.spots)}</span>
                      </span>
                      <span className="when">{termTitle(s.term, termOf(s.term, s.from), true)}</span>
                    </button>
                  ))}
                </section>
              )}
              {found.all > shown && shown > 0 && (
                <p className="small muted">
                  Показано {shown} из {found.all} {plural(found.all, 'строки', 'строк', 'строк')}. {q ? 'Добавьте ещё одно слово' : 'Напишите слово'} — найдётся точнее.
                </p>
              )}
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
