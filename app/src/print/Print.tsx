// «Печать»: слева лист, каким он выйдет, справа — что на нём показать. Печатается то же самое в натуральную величину:
// второй такой же лист лежит в `.paper-root`, на экране его не видно, а при печати видно только его.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { store, stored } from '@primus-fixer/kit/ui';
import { api, inApp, message } from '../api';
import { linesOf, useHabits, usePages } from '../book';
import { SHORT, add, dayMonth, monday, near, range, weekday } from '../dates';
import { useDeskContext, type Printed } from '../desk';
import { filterText, forHabits, isOn } from '../filter';
import { goes } from '../habits';
import { LOOKS, loadPrefs } from '../looks';
import { Sheet } from '../sheets/Sheet';
import { Icon, Seg } from '../ui';
import { DayPaper, SHEET, WeekPaper, type Show, type Size } from './Paper';
import './print.css';

type Prefs = Show & { size: Size };
/** Пока не выбрали, лист — в том же оформлении, что и экран. */
const first = (parts: boolean): Prefs => ({ size: 'A4', parts, hours: true, more: true, habits: true, done: true, photos: false, mono: false, plain: !LOOKS[loadPrefs().look].hand });
/** Что выбрали сами: запоминается только это. */
const chosen = (): Partial<Prefs> => {
  try {
    return JSON.parse(stored('doska.print', '{}'));
  } catch {
    return {};
  }
};

/** Внутри чужой страницы (версия для браузера) принтера нет. */
const onlyView = !inApp && window.self !== window.top;

/** Ждёт, пока на листе прочитаются шрифты и снимки, — но не дольше пяти секунд. */
async function settled() {
  await document.fonts.ready;
  for (let i = 0; i < 50 && document.querySelector('.paper-root .nopic'); i++) await new Promise((r) => setTimeout(r, 100));
  await Promise.all([...document.querySelectorAll<HTMLImageElement>('.paper-root img')].map((x) => x.decode().catch(() => undefined)));
}

export function PrintSheet({ what: asked }: { what: Printed }) {
  const desk = useDeskContext();
  const [what, setWhat] = useState(asked);
  const [day, setDay] = useState(asked === 'week' ? (desk.week <= desk.today && desk.today <= add(desk.week, 6) ? desk.today : desk.week) : desk.day);
  const [p, setP] = useState<Prefs>(() => ({ ...first(desk.layout === 'parts'), ...chosen() }));
  const week = monday(day);
  const days = what === 'week' ? Array.from({ length: 7 }, (_, i) => add(week, i)) : [day];
  // Включён фильтр — на листе то же, что на экране; можно напечатать и всё.
  const filtered = isOn(desk.filter);
  const [sifted, setSifted] = useState(true);
  const under = filtered && sifted;
  const full = usePages(days);
  const pages = under ? full.map(desk.show) : full;
  const all = useHabits(week, add(week, 6))?.filter((h) => days.some((d) => goes(h, d))) ?? [];
  const habits = !under ? all : forHabits(desk.filter) ? all.filter((h) => !desk.filter.ink || h.ink === desk.filter.ink) : [];
  const put = (x: Partial<Prefs>) => {
    store('doska.print', JSON.stringify({ ...chosen(), ...x }));
    setP({ ...p, ...x });
  };
  // Шрифт листа мог ещё не прочитаться: на экране сейчас другой. Пришёл — строки меряются заново.
  const [fonts, setFonts] = useState(0);
  useEffect(() => {
    const f = () => setFonts((n) => n + 1);
    document.fonts.addEventListener('loadingdone', f);
    return () => document.fonts.removeEventListener('loadingdone', f);
  }, []);
  const wide = what === 'week';
  const ready = pages.every(Boolean);
  const lines = pages.flatMap(linesOf);
  const note = under ? filterText(desk.filter).toLowerCase() : undefined;
  const sheet = { habits, size: p.size, show: p, note };
  const paper = what === 'week' ? <WeekPaper key={fonts} week={week} pages={pages} {...sheet} /> : <DayPaper key={fonts} day={day} page={pages[0]} hours={desk.now?.hours} start={desk.now?.start ?? 0} {...sheet} />;
  const title = wide ? range(week, add(week, 6), !desk.wide) : `${SHORT[weekday(day)]}, ${dayMonth(day, desk.today)}`;
  const step = (n: number) => setDay(add(day, wide ? 7 * n : n));
  const [busy, setBusy] = useState(false);
  const print = async () => {
    if (busy || !ready || onlyView) return;
    setBusy(true);
    try {
      await settled();
      await api.print(wide ? `Неделя ${title}` : dayMonth(day), { size: p.size, wide, mono: p.mono });
    } catch (e) {
      desk.say(message(e));
    }
    setBusy(false);
  };
  // Ctrl+P в этом окне — печатать.
  const go = useRef(print);
  go.current = print;
  useEffect(() => {
    const f = (e: KeyboardEvent) => (e.ctrlKey || e.metaKey) && e.code === 'KeyP' && !e.repeat && void go.current();
    window.addEventListener('keydown', f);
    return () => window.removeEventListener('keydown', f);
  }, []);
  const chip = (key: keyof Show, label: string) => (
    <button key={key} type="button" className={`chip${p[key] ? ' sel' : ''}`} aria-pressed={p[key]} onClick={() => put({ [key]: !p[key] })}>
      {label}
    </button>
  );

  return (
    <Sheet title="Печать" className="print" onClose={desk.closeSheet}>
      <div className={`print-view${wide ? ' on-side' : ''}`}>
        {ready && (
          <Preview size={p.size} wide={wide}>
            {paper}
          </Preview>
        )}
      </div>
      <div className="print-side">
        <Seg
          small
          cols
          label="Что печатать"
          value={what}
          options={[
            ['day', 'День'],
            ['week', 'Неделя'],
          ]}
          onChange={setWhat}
        />
        <div className="print-when">
          <button type="button" className="icon-btn" aria-label={wide ? 'Предыдущая неделя' : 'Предыдущий день'} onClick={() => step(-1)}>
            <Icon name="left" size={22} stroke={2} />
          </button>
          <span className="num" aria-live="polite">
            {title}
            {!wide && near(day, desk.today) && <span className="muted"> · {near(day, desk.today)}</span>}
          </span>
          <button type="button" className="icon-btn" aria-label={wide ? 'Следующая неделя' : 'Следующий день'} onClick={() => step(1)}>
            <Icon name="right" size={22} stroke={2} />
          </button>
        </div>
        <Seg
          small
          cols
          label="Оформление"
          value={p.plain ? 'plain' : 'paper'}
          options={['paper', 'plain'].map((id) => [id, LOOKS[id].name])}
          onChange={(v) => put({ plain: v === 'plain' })}
        />
        <div className="print-kind">
          <Seg small cols label="Лист" value={p.size} options={Object.keys(SHEET).map((s) => [s as Size, s])} onChange={(size) => put({ size })} />
          <Seg
            small
            label="Цвет"
            value={p.mono ? 'mono' : 'colour'}
            options={[
              ['colour', 'Цветная'],
              ['mono', 'Чёрно-белая'],
            ]}
            onChange={(v) => put({ mono: v === 'mono' })}
          />
        </div>
        {filtered && (
          <div className="field">
            <span>Фильтр</span>
            <div className="chips">
              <button type="button" className={`chip${sifted ? ' sel' : ''}`} aria-pressed={sifted} onClick={() => setSifted(!sifted)}>
                {filterText(desk.filter)}
              </button>
            </div>
          </div>
        )}
        <div className="field">
          <span>Показать</span>
          <div className="chips">
            {!wide && chip('parts', 'По разделам')}
            {!wide && chip('hours', 'По часам')}
            {chip('done', 'Сделанное')}
            {chip('more', 'Подпункты и заметки')}
            {habits.length > 0 && chip('habits', 'Привычки')}
            {lines.some((l) => l.photos.length) && chip('photos', 'Фото')}
          </div>
        </div>
        <div className="sheet-actions sec-actions">
          <button type="button" className="btn primary" disabled={!ready || busy || onlyView} onClick={() => void print()}>
            Напечатать
          </button>
        </div>
        {onlyView && <p className="small muted">В версии для браузера — только просмотр: так лист выйдет на принтере.</p>}
      </div>
      {ready &&
        createPortal(
          <div className="paper-root" aria-hidden="true">
            {/* Лист меньше бумаги в принтере — браузер дописал бы по краям дату, «Доска» и адрес. Свои пустые поля их отменяют,
                но только если они не совсем нулевые (print.css, `--tall`). */}
            <style>{`@page { size: ${p.size} ${wide ? 'landscape' : 'portrait'}; margin: 0.2mm 0; @top-left { content: '' } @bottom-left { content: '' } }`}</style>
            {paper}
          </div>,
          document.body,
        )}
    </Sheet>
  );
}

/** Листы, уменьшенные под место на экране. */
function Preview({ size, wide, children }: { size: Size; wide: boolean; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [k, setK] = useState(0.4);
  const [w, h] = wide ? [SHEET[size][1], SHEET[size][0]] : SHEET[size];
  useLayoutEffect(() => {
    const el = box.current?.closest<HTMLElement>('.print-view');
    if (!el) return;
    const fit = () => {
      const pad = 2 * parseFloat(getComputedStyle(el).paddingLeft);
      setK(Math.min((el.clientWidth - pad) / ((w * 96) / 25.4), (el.clientHeight - pad) / ((h * 96) / 25.4)));
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => ro.disconnect();
  }, [w, h]);
  // `transform` места в разметке не меняет, поэтому высоту уменьшенных листов ставим сами.
  const [tall, setTall] = useState(0);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setTall(el.offsetHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return (
    <div className="print-stack" style={{ width: ((w * 96) / 25.4) * k, height: tall * k }}>
      <div ref={box} style={{ transform: `scale(${k})`, gap: 10 / k }}>
        {children}
      </div>
    </div>
  );
}
