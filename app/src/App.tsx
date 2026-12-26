import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { ContextMenu, KeysSheet, LockScreen, PinFlow, UpdateNotice, keyHint, openMenu, overlayOpen, store, stored, typing, useAndroidBack, useKeys, type KeyGroup, type MenuItem, type PinMode } from '@primus-fixer/kit/ui';
import { api, isMobileApp, LOCKED, message, type Ink, type Line, type LockStatus } from './api';
import * as book from './book';
import { add, type Day } from './dates';
import { DeskContext, useDesk, useDeskContext, type Desk, type Tab, type Toast } from './desk';
import { tintBars, watchKeyboard } from './fit';
import { applyLook, loadPrefs, type LookPrefs } from './looks';
import { outsideStyle } from './looks/outside';
import { FilterSheet, FilterSide } from './page/Filter';
import { useGestures, type GestureOptions } from './page/gestures';
import { keepFocus } from './page/Line';
import { Tray } from './page/Tray';
import { imagesOf, pasted, pickShots, shotsOf } from './photos';
import DayScreen from './screens/Day';
import MonthScreen from './screens/Month';
import SearchScreen from './screens/Search';
import Settings from './screens/Settings';
import SomedayScreen from './screens/Someday';
import StatsScreen from './screens/Stats';
import WeekScreen from './screens/Week';
import { CardSheet } from './sheets/Card';
import { CountSheet } from './sheets/Count';
import { JumpSheet, PickSheet, SpanSheet } from './sheets/Days';
import { HabitSheet } from './sheets/Habit';
import { PhotosView, hasCamera } from './sheets/Photos';
import { LeftSheet } from './sheets/Left';
import { PackSheet, SetSheet } from './sheets/Sets';
import { PrintSheet } from './print/Print';
import { Icon, NAME, NAME_ACC } from './ui';

/** Разделы: на телефоне — нижняя панель, на компьютере — меню слева. Поиск на телефоне открывает лупа на странице дня, итоги —
 * значок в «Неделе» и «Месяце». */
const TABS: { id: Tab; label: string; icon: string }[] = [
  { id: 'day', label: 'Сегодня', icon: 'day' },
  { id: 'week', label: 'Неделя', icon: 'week' },
  { id: 'month', label: 'Месяц', icon: 'month' },
  { id: 'someday', label: 'Когда-нибудь', icon: 'someday' },
  { id: 'settings', label: 'Настройки', icon: 'settings' },
];
const STATS = { id: 'stats' as Tab, label: 'Итоги', icon: 'stats' };
const SEARCH = { id: 'search' as Tab, label: 'Поиск', icon: 'search' };

const KEYS: KeyGroup[] = [
  {
    title: 'Страницы',
    rows: [
      [keyHint('←', '→'), 'Соседний день, неделя или месяц'],
      [keyHint('T'), 'Сегодня'],
      [keyHint('W'), 'Неделя'],
      [keyHint('M'), 'Месяц'],
      [keyHint('S'), 'Итоги'],
      [keyHint('/'), 'Поиск по всем страницам'],
    ],
  },
  {
    title: 'Строки',
    rows: [
      [keyHint('N'), 'Новая строка'],
      [keyHint('Enter'), 'Следующая строка'],
      [keyHint('↑', '↓'), 'Соседняя строка, пока пишете'],
      [keyHint('Esc'), 'Закончить писать'],
      [keyHint('Ctrl+Z'), 'Вернуть, как было'],
      [keyHint('Shift+F10'), 'Меню строки, как по правой кнопке мыши'],
    ],
  },
  {
    title: 'Ещё',
    rows: [
      [keyHint('H'), 'Привычки'],
      [keyHint('F'), 'Фильтр'],
      [keyHint('Ctrl+P'), 'Печать дня или недели'],
      [keyHint('Ctrl+V'), 'Снимок из буфера — в строку или на страницу'],
      [keyHint('?'), 'Эта подсказка'],
    ],
  },
];

function useWide(): boolean {
  // Телефон на боку бывает широким, но низким: колонка меню и шкала рядом там не помещаются.
  const query = '(min-width: 900px) and (min-height: 461px)';
  const [wide, setWide] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const mq = window.matchMedia(query);
    // Во время печати ширина — у листа, а не у окна.
    const on = () => !window.matchMedia('print').matches && setWide(mq.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return wide;
}

/** Меню строки: правая кнопка мыши или долгое нажатие. */
function lineMenu(desk: Desk, l: Line, day: Day | null): MenuItem[] {
  if (l.moved) {
    const { to } = l.moved;
    return [
      { label: 'Открыть, где оно теперь', icon: 'arrow', run: () => (to ? desk.openDay(to) : desk.go('someday')) },
      'sep',
      { label: 'Убрать след', icon: 'trash', danger: true, run: () => day && desk.untrace(l.id, day) },
    ];
  }
  const { today } = desk;
  const tomorrow = add(today, 1);
  const task = l.kind === 'task';
  const ink: Ink = l.ink === 'own' ? 'work' : 'own';
  const when = (on: boolean, item: MenuItem): MenuItem[] => (on ? [item] : []);
  const shoot = (camera: boolean) => void desk.addPhotos(l.id, pickShots(camera, l.photos.length));
  return [
    { label: 'Подробнее', icon: 'lines', run: () => desk.openSheet({ type: 'card', id: l.id }) },
    ...when(task, { label: l.state ? 'Вернуть в дела' : 'Сделано', icon: 'check', run: () => desk.toggle(l.id) }),
    ...when(task && !l.state, { label: 'Вычеркнуть', icon: 'x', run: () => desk.mark(l.id, 'dropped', 'Вычеркнуто') }),
    ...when(task && !!l.day, { label: l.top ? 'Убрать из главных' : 'Главное', icon: 'star', run: () => desk.star(l.id, !l.top) }),
    { label: ink === 'work' ? 'Сделать рабочим' : 'Сделать личным', icon: 'pen', run: () => void desk.alter(l, { ink }, { ink }) },
    ...when(hasCamera, { label: 'Снять фото', icon: 'camera', run: () => shoot(true) }),
    { label: hasCamera ? 'Фото из галереи' : 'Добавить фото…', icon: 'image', run: () => shoot(false) },
    'sep',
    ...when(l.day !== today, { label: 'На сегодня', icon: 'day', run: () => void desk.put(l, today) }),
    ...when(l.day !== tomorrow, { label: 'На завтра', icon: 'arrow', run: () => void desk.put(l, tomorrow) }),
    { label: 'На день…', icon: 'calendar', run: () => desk.pickDay(l.id) },
    ...when(!!l.day && !l.until, { label: 'Когда-нибудь', icon: 'someday', run: () => void desk.put(l, null) }),
    'sep',
    { label: l.repeat ? 'Удалить только это' : 'Удалить', icon: 'trash', danger: true, run: () => desk.remove(l.id) },
    ...when(!!l.repeat, { label: 'Удалить это и следующие', icon: 'trash', danger: true, run: () => desk.remove(l.id, true) }),
  ];
}

/** Сообщение внизу; закрыло бы строку, в которой пишут, — встаёт сверху. */
function Message({ toast }: { toast: Toast }) {
  const desk = useDeskContext();
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const place = () => {
      const el = box.current;
      if (!el) return;
      el.classList.remove('up');
      el.style.removeProperty('--lift');
      const line = document.querySelector('.entry.editing')?.getBoundingClientRect();
      const { top, left, right, bottom } = el.getBoundingClientRect();
      el.classList.toggle('up', !!line && line.bottom > top - 4 && line.right > left && line.left < right);
      // Клетки привычек остаются под пальцем: «+1» нажимают и несколько раз подряд.
      const strip = document.querySelector('.habits')?.getBoundingClientRect();
      if (!line && strip && bottom > strip.top && top < strip.bottom && right > strip.left && left < strip.right) el.style.setProperty('--lift', `${strip.top - bottom - 8}px`);
    };
    place();
    // Список мог подвинуться, чтобы показать новую строку.
    const later = requestAnimationFrame(place);
    return () => cancelAnimationFrame(later);
  }, [toast, desk.edit]);
  const button = (label: string, onClick: () => void) => (
    <button type="button" className="toast-btn" onMouseDown={keepFocus} onClick={onClick}>
      {label}
    </button>
  );
  return (
    <div className="toast with-action" role="status" ref={box}>
      <span>{toast.text}</span>
      <div className="toast-acts">
        {toast.open &&
          button('Открыть', () => {
            desk.hush();
            toast.open!();
          })}
        {toast.next && button('И следующие', toast.next)}
        {toast.more && button(...toast.more)}
        {toast.undo != null && button('Вернуть', () => void desk.undo(toast.undo!))}
      </div>
    </div>
  );
}

export default function App() {
  // Вход по PIN-коду: состояние, экран входа поверх всего, экраны «задать/сменить PIN».
  const [lock, setLock] = useState<LockStatus | null>(null);
  const [locked, setLocked] = useState(false);
  const lockedRef = useRef(false);
  const [lockKey, setLockKey] = useState(0);
  const [pinFlow, setPinFlow] = useState<PinMode | null>(null);
  const [ready, setReady] = useState(false);
  const [prefs, setPrefsState] = useState<LookPrefs>(loadPrefs);
  const [theme, setTheme] = useState<'light' | 'dark'>(() => applyLook(loadPrefs()));
  const [strike, setStrikeState] = useState(() => stored('doska.strike', '1') !== '0');
  const [guess, setGuessState] = useState(() => stored('doska.guess', '1') !== '0');
  const wide = useWide();
  const screen = useRef<HTMLDivElement>(null);
  /** Сколько раз фильтр открывали клавишей. */
  const [asked, setAsked] = useState(0);

  const setPrefs = (p: Partial<LookPrefs>) => {
    const next = { ...prefs, ...p };
    setPrefsState(next);
    setTheme(applyLook(next));
  };
  // «Как в системе»: система сменила тему — страница тоже.
  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const on = () => setTheme(applyLook(prefs));
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, [prefs]);

  // Виджеты и строка ввода поверх главного экрана выглядят так же.
  useEffect(() => {
    if (isMobileApp) api.outsideStyle(outsideStyle(prefs, guess)).catch(() => undefined);
  }, [prefs, guess]);

  useEffect(watchKeyboard, []);

  /** Экран входа — только если его ещё нет на экране (он сам спросит отпечаток). */
  const showLock = useCallback(() => {
    if (lockedRef.current) return;
    lockedRef.current = true;
    setLockKey((k) => k + 1);
    setLocked(true);
  }, []);
  const goLocked = useCallback(() => {
    api.lockStatus().then(
      (st) => {
        setLock(st);
        if (st.locked) showLock();
      },
      () => showLock(),
    );
  }, [showLock]);

  // Ответ «locked» от любой команды — не сообщение, а экран входа.
  const sayRef = useRef<(t: string) => void>(() => undefined);
  const fail = useCallback((e: unknown) => (message(e) === LOCKED ? goLocked() : sayRef.current(message(e))), [goLocked]);
  const desk = useDesk(wide, guess, fail);
  const say = useCallback((text: string) => (text === LOCKED ? goLocked() : sayRef.current(text)), [goLocked]);
  sayRef.current = desk.say;
  const live = useRef(desk);
  live.current = desk;

  useEffect(() => {
    book.setComplain(fail);
  }, [fail]);

  // Сначала — вход: с PIN-кодом данные приходят только после него.
  useEffect(() => {
    api.lockStatus().then(
      (st) => {
        setLock(st);
        if (st.notice) sayRef.current(st.notice);
        if (st.locked) showLock();
        else setReady(true);
      },
      () => setReady(true),
    );
    // Свернули — приложение считает время в фоне; вернулись через 5 минут — экран входа.
    const onVisible = () => {
      const visible = document.visibilityState === 'visible';
      if (!visible) live.current.commit();
      api.appVisible(visible).then(
        (st) => {
          setLock(st);
          if (!visible) return;
          if (st.locked) goLocked();
          else void book.reload().then(() => live.current.wake());
        },
        () => undefined,
      );
    };
    document.addEventListener('visibilitychange', onVisible);
    const unlisten = api.onLocked(goLocked).catch(() => () => undefined);
    return () => {
      document.removeEventListener('visibilitychange', onVisible);
      unlisten.then((f) => f());
    };
  }, [showLock, goLocked]);

  // Страницы — как только вошли.
  useEffect(() => {
    if (ready) void book.reload();
  }, [ready]);

  // Обмен по Wi-Fi и через облако идёт в фоне: пришло новое — перечитать.
  useEffect(() => {
    const lan = api.onLan((e) => (e.received > 0 || e.paired) && void book.reload()).catch(() => () => undefined);
    const cloud = api.onCloud((e) => !e.running && e.received > 0 && void book.reload()).catch(() => () => undefined);
    return () => {
      lan.then((f) => f());
      cloud.then((f) => f());
    };
  }, []);

  // Записи поменяли без этого окна: кнопкой уведомления, в виджете, в окошке быстрого ввода.
  useEffect(() => {
    const unlisten = api.onChanged(() => void book.reload()).catch(() => () => undefined);
    return () => void unlisten.then((f) => f());
  }, []);

  // Claude что-то записал: это видно сразу и возвращается.
  useEffect(() => {
    const unlisten = api.onClaude(({ entry, undo }) => undo !== null && live.current.say({ text: `Claude ${entry.text}`, undo })).catch(() => () => undefined);
    return () => void unlisten.then((f) => f());
  }, []);

  // Нажали на виджет или уведомление — открыть ту страницу; под PIN-кодом — как только вошли.
  const awake = ready && !locked && !!desk.today;
  useEffect(() => {
    if (!awake) return;
    const open = () =>
      api.opened().then(
        ({ day, what }) => {
          const { today, go, openDay, openSheet, openSets, openHabits, openStats } = live.current;
          if (what === 'week') go('week');
          else if (what === 'sets') openSets();
          else if (what === 'habits') openHabits(day || today);
          else if (what === 'stats_week') openStats('week', day || today);
          else if (what === 'stats_month') openStats('month', day || today);
          else if (what === 'left') {
            openDay(today);
            openSheet({ type: 'left' });
          } else if (day) openDay(day);
        },
        () => undefined,
      );
    void open();
    const unlisten = api.onOpened(() => void open()).catch(() => () => undefined);
    return () => void unlisten.then((f) => f());
  }, [awake]);

  // Часы: который час (опоздания, шкала) и не наступил ли новый день.
  const next = desk.now?.next;
  useEffect(() => {
    if (!ready || locked) return;
    const every = window.setInterval(() => void book.tick(), 30_000);
    const midnight = next && next < 3600 ? window.setTimeout(() => void book.tick(), next * 1000 + 300) : undefined;
    return () => {
      window.clearInterval(every);
      window.clearTimeout(midnight);
    };
  }, [ready, locked, next]);

  const onUnlocked = useCallback((st: LockStatus) => {
    setLock(st);
    lockedRef.current = false;
    setLocked(false);
    setReady(true);
    void book.reload().then(() => live.current.wake());
    if (st.recovery) setPinFlow('reset');
  }, []);

  const security = useMemo(
    () => ({
      lock,
      onPin: (m: PinMode) => setPinFlow(m),
      onBio: (on: boolean) => {
        api
          .bioSet(on)
          .then((st) => {
            setLock(st);
            say(st.error ?? (on ? 'Вход по отпечатку включён' : 'Вход по отпечатку выключен'));
          })
          .catch(fail);
      },
      onLockNow: () => {
        api
          .lockNow()
          .then((st) => {
            setLock(st);
            if (st.locked) showLock();
          })
          .catch(fail);
      },
    }),
    [lock, say, fail, showLock],
  );

  const options = useRef<GestureOptions>({ strike, menu: () => undefined });
  options.current = {
    strike,
    menu: (l, day, x, y) => openMenu({ clientX: x, clientY: y }, 'Действия со строкой', lineMenu(live.current, l, day)),
  };
  useGestures(screen, live, options);

  // Клавиши — по месту на клавиатуре, а не по букве.
  const free = !desk.sheet && !locked && !pinFlow;
  const turn = (n: 1 | -1) => (desk.tab === 'day' ? desk.flip(n) : ['week', 'month', 'stats'].includes(desk.tab) ? desk.page(n) : false);
  useKeys(
    {
      ArrowLeft: () => turn(-1),
      ArrowRight: () => turn(1),
      KeyT: () => desk.go('day'),
      KeyW: () => desk.go('week'),
      KeyM: () => desk.go('month'),
      KeyS: () => desk.go('stats'),
      KeyF: () => {
        if (desk.tab === 'settings') desk.go('day');
        if (wide) setAsked((n) => n + 1);
        else desk.openSheet({ type: 'filter' });
      },
      KeyH: () => desk.openHabits(desk.tab === 'day' ? desk.day : desk.today),
      KeyN: () => {
        if (['settings', 'month', 'stats', 'search'].includes(desk.tab)) desk.go('day');
        if (desk.tab === 'someday') desk.setShelf('list');
        desk.add(desk.tab === 'day' ? desk.day : desk.tab === 'someday' ? null : desk.today);
      },
      Slash: () => desk.go('search'),
      'Shift+Slash': () => desk.openSheet({ type: 'keys' }),
    },
    free && ready,
  );
  useEffect(() => {
    if (!free) return;
    const f = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.code !== 'KeyZ' || typing(e) || overlayOpen()) return;
      e.preventDefault();
      void live.current.undo(null);
    };
    window.addEventListener('keydown', f);
    return () => window.removeEventListener('keydown', f);
  }, [free]);

  // Ctrl+P — своя печать: обычная вывела бы на бумагу кнопки и меню.
  const canPrint = free && ready;
  useEffect(() => {
    const f = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.code !== 'KeyP') return;
      e.preventDefault();
      const { tab, openSheet } = live.current;
      if (canPrint && !overlayOpen()) openSheet({ type: 'print', what: tab === 'week' ? 'week' : 'day' });
    };
    window.addEventListener('keydown', f);
    return () => window.removeEventListener('keydown', f);
  }, [canPrint]);

  // Снимок вставили или перетащили: в строку, где пишут или над которой держат, иначе — новой заметкой на эту страницу.
  useEffect(() => {
    const el = screen.current;
    if (!el || !free || !ready) return;
    const here = () => {
      const { tab, day, today } = live.current;
      return tab === 'day' ? day : tab === 'someday' ? null : today;
    };
    const paste = (e: ClipboardEvent) => {
      const files = pasted(e.clipboardData);
      if (!files.length || overlayOpen()) return;
      e.preventDefault();
      const { edit, commit, addPhotos, photoLine } = live.current;
      if (!edit || edit.empty) return void photoLine(here(), shotsOf(files));
      commit();
      void addPhotos(edit.id, shotsOf(files));
    };
    const rowOf = (e: DragEvent) => (e.target instanceof Element ? e.target.closest<HTMLElement>('.entry[data-id]:not([data-moved])') : null);
    const mark = (row: HTMLElement | null) => {
      el.querySelectorAll('.take').forEach((x) => x !== row && x.classList.remove('take'));
      row?.classList.add('take');
    };
    const over = (e: DragEvent) => {
      if (!e.dataTransfer?.types.includes('Files')) return;
      e.preventDefault();
      mark(rowOf(e));
    };
    const drop = (e: DragEvent) => {
      if (!e.dataTransfer?.types.includes('Files')) return;
      e.preventDefault();
      mark(null);
      const files = imagesOf(e.dataTransfer.files);
      if (!files.length) return;
      const id = rowOf(e)?.dataset.id;
      const page = e.target instanceof Element ? e.target.closest<HTMLElement>('[data-drop]')?.dataset.drop : undefined;
      if (id) void live.current.addPhotos(id, shotsOf(files));
      else void live.current.photoLine(page === 'someday' ? null : (page ?? here()), shotsOf(files));
    };
    const leave = (e: DragEvent) => !e.relatedTarget && mark(null);
    window.addEventListener('paste', paste);
    el.addEventListener('dragover', over);
    el.addEventListener('drop', drop);
    el.addEventListener('dragleave', leave);
    return () => {
      window.removeEventListener('paste', paste);
      el.removeEventListener('dragover', over);
      el.removeEventListener('drop', drop);
      el.removeEventListener('dragleave', leave);
    };
  }, [free, ready]);

  // «Назад» на телефоне: закрыть окно, закончить писать, вернуться на сегодня — и только потом свернуть «Доску».
  const home = desk.tab === 'day' && desk.day === desk.today;
  useAndroidBack(
    () => {
      if (pinFlow) setPinFlow(null);
      else if (document.querySelector('.ctx-menu')) window.dispatchEvent(new Event('blur'));
      else if (desk.sheet) desk.back();
      else if (desk.edit) desk.commit();
      else desk.go(desk.tab === 'stats' ? desk.came : 'day');
    },
    !locked && (!!pinFlow || !!desk.sheet || !!desk.edit || !home),
  );

  // Под строкой состояния — сама страница, а в настройках и на экране входа — рама.
  const framed = locked || !!pinFlow || desk.tab === 'settings' || wide;
  useEffect(() => tintBars(framed ? '--bg' : '--page-bg', wide || locked || pinFlow ? '--bg' : '--surf'), [framed, wide, locked, pinFlow, theme, prefs]);

  const { tab, sheet, drag, toast } = desk;
  const writing = tab === 'day' || tab === 'week' || (tab === 'someday' && desk.shelf === 'list') || (tab === 'month' && !wide && desk.grid === 'lines');
  const over = drag?.over;
  const shelf = over?.end && over.day === null;
  // Своего места внизу у итогов нет: горит раздел, из которого их открыли.
  const at = tab === 'stats' && !wide ? desk.came : tab;
  const item = (t: typeof SEARCH, cls: string, size: number) => (
    <button
      key={t.id}
      type="button"
      className={`${cls}${at === t.id ? ' on' : ''}${t.id === 'someday' && shelf ? ' hit' : ''}`}
      data-drop={t.id === 'someday' ? 'someday' : undefined}
      aria-current={tab === t.id ? 'page' : undefined}
      onClick={() => desk.go(t.id)}
    >
      <Icon name={t.icon} size={size} stroke={at === t.id && size > 20 ? 2 : 1.75} />
      <span>{t.label}</span>
    </button>
  );

  let body;
  if (!ready || !desk.today) body = null;
  else if (tab === 'settings')
    body = (
      <Settings
        prefs={prefs}
        setPrefs={setPrefs}
        theme={theme}
        strike={strike}
        setStrike={(on) => {
          store('doska.strike', on ? '1' : '0');
          setStrikeState(on);
        }}
        guess={guess}
        setGuess={(on) => {
          store('doska.guess', on ? '1' : '0');
          setGuessState(on);
        }}
        security={security}
      />
    );
  else if (tab === 'week') body = <WeekScreen />;
  else if (tab === 'month') body = <MonthScreen />;
  else if (tab === 'someday') body = <SomedayScreen />;
  else if (tab === 'stats') body = <StatsScreen />;
  else if (tab === 'search') body = <SearchScreen />;
  else body = <DayScreen />;

  return (
    <DeskContext.Provider value={desk}>
      <div className="screen" ref={screen}>
        <div className={wide ? 'app wide' : 'app phone'} inert={locked || undefined}>
          {wide && (
            <aside className="side" aria-label="Разделы">
              <p className="wordmark num">{NAME}</p>
              {[...TABS.slice(0, 4), STATS, SEARCH].map((t) => item(t, 'navitem', 20))}
              {ready && desk.today && tab !== 'settings' && <FilterSide asked={asked} />}
              <span className="side-gap" />
              {item(TABS[4], 'navitem', 20)}
            </aside>
          )}
          <main className={`main${tab === 'settings' ? '' : ' flush'}`}>
            {body}
            {ready && desk.today && writing && <Tray />}
          </main>
          {!wide && (
            <nav className="bottomnav" aria-label="Разделы">
              {TABS.map((t) => item(t, '', 22))}
            </nav>
          )}
          {/* «Доступна версия X — Обновить»: проверка при запуске и раз в 6 часов. Место ему дают стили окна. */}
          {!locked && <UpdateNotice api={api} />}
        </div>
        {drag && (
          <div className={`ghost entry ${drag.line.ink}${over?.end ? ` aside${over.day === null ? ' up' : ''}` : ''}`} style={{ width: drag.w }}>
            <span className="t">{drag.line.text}</span>
          </div>
        )}
        {!locked && sheet?.type === 'card' && <CardSheet key={sheet.id} id={sheet.id} fresh={sheet.fresh} />}
        {!locked && sheet?.type === 'pick' && <PickSheet key={sheet.id} id={sheet.id} />}
        {!locked && sheet?.type === 'jump' && <JumpSheet />}
        {!locked && sheet?.type === 'span' && <SpanSheet />}
        {!locked && sheet?.type === 'filter' && <FilterSheet />}
        {!locked && sheet?.type === 'left' && <LeftSheet term={sheet.term} />}
        {!locked && sheet?.type === 'set' && <SetSheet pack={sheet.pack} />}
        {!locked && sheet?.type === 'pack' && <PackSheet pack={sheet.pack} />}
        {!locked && sheet?.type === 'habit' && <HabitSheet key={sheet.id} id={sheet.id} text={sheet.text} />}
        {!locked && sheet?.type === 'count' && <CountSheet id={sheet.id} day={sheet.day} />}
        {!locked && sheet?.type === 'print' && <PrintSheet what={sheet.what} />}
        {!locked && sheet?.type === 'photos' && <PhotosView key={sheet.line.id} line={sheet.line} at={sheet.at} />}
        {!locked && sheet?.type === 'keys' && <KeysSheet groups={KEYS} onClose={desk.closeSheet} />}
        {locked && lock && <LockScreen key={lockKey} status={lock} api={api} names={{ name: NAME, nameAcc: NAME_ACC }} onUnlocked={onUnlocked} />}
        {pinFlow && !locked && (
          <PinFlow
            api={api}
            mode={pinFlow}
            onClose={() => setPinFlow(null)}
            onDone={(st, text) => {
              setLock(st);
              setPinFlow(null);
              desk.say(text);
            }}
          />
        )}
        <ContextMenu />
        {toast && <Message toast={toast} />}
      </div>
    </DeskContext.Provider>
  );
}
