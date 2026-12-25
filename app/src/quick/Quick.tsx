// Окошко быстрого ввода на компьютере: одна строка поверх всех окон. Понимает то же, что строка на странице, а выглядит, как
// выбрано в «Виде». Прежних дел здесь не видно.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { stored } from '@primus-fixer/kit/ui';
import { api, message, type Ink, type Part, type Read } from '../api';
import { applyLook, loadPrefs, look } from '../looks';
import { Got, Pens } from '../page/Tray';

/** Сколько ждать после последней буквы: слово уже не допишут. */
const WORD = 600;
/** Сколько видно «Записано: завтра, 15:00», прежде чем окошко спрячется. */
const SAID = 1300;

const pen = (): Ink => (stored('doska.pen', 'own') === 'work' ? 'work' : 'own');
const guessing = () => stored('doska.guess', '1') !== '0';

export default function Quick() {
  const [text, setText] = useState('');
  // `fixed` — ручку взяли сами: слова её не меняют.
  const [hand, setHand] = useState({ ink: pen(), fixed: false });
  const [skip, setSkip] = useState<string[]>([]);
  const [read, setRead] = useState<Read | null>(null);
  const [typing, setTyping] = useState(false);
  const [said, setSaid] = useState<{ text: string; bad?: boolean } | null>(null);
  const [, setLook] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const turn = useRef(0);

  // Окошко показали: вид могли поменять, а писать можно сразу.
  useEffect(() => {
    const wake = () => {
      applyLook(loadPrefs());
      setLook((n) => n + 1);
      setSaid(null);
      setHand((h) => (h.fixed || field.current?.value ? h : { ink: pen(), fixed: false }));
      field.current?.focus();
    };
    wake();
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    window.addEventListener('focus', wake);
    mq.addEventListener('change', wake);
    return () => {
      window.removeEventListener('focus', wake);
      mq.removeEventListener('change', wake);
    };
  }, []);

  // Высота окна — по содержимому: понятое может занять вторую строку.
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => void api.quickFit(Math.ceil(el.getBoundingClientRect().height)).catch(() => undefined));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const ask = { text, pen: hand.ink, skip, guess: guessing() && !hand.fixed, typing };
  const now = useRef(ask);
  now.current = ask;
  const key = JSON.stringify(ask);
  useEffect(() => {
    const mine = ++turn.current;
    if (!now.current.text.trim()) return setRead(null);
    api.quickRead(now.current).then(
      (r) => mine === turn.current && setRead(r),
      () => undefined,
    );
  }, [key]);
  useEffect(() => {
    if (!typing) return;
    const t = window.setTimeout(() => setTyping(false), WORD);
    return () => window.clearTimeout(t);
  }, [text, typing]);
  // Записали — видно куда, и окошко прячется само; начали писать следующее — остаётся.
  useEffect(() => {
    if (!said || said.bad) return;
    const t = window.setTimeout(() => void api.quickHide(), SAID);
    return () => window.clearTimeout(t);
  }, [said]);

  const save = async () => {
    if (!text.trim()) return void api.quickHide();
    try {
      const done = await api.quickAdd({ ...ask, typing: false });
      setText('');
      setSkip([]);
      setRead(null);
      setHand({ ink: pen(), fixed: false });
      setSaid({ text: done.said });
    } catch (e) {
      setSaid({ text: message(e), bad: true });
    }
    field.current?.focus();
  };
  const refuse = (p: Part) => {
    setSkip((s) => [...s, ...p.words]);
    field.current?.focus();
  };
  const take = (ink: Ink) => {
    // Цвет выбран — подсказанный раньше больше не нужен.
    setHand({ ink, fixed: true });
    field.current?.focus();
  };

  const ink = read?.ink ?? hand.ink;
  const bare = !!read && !read.text && read.parts.length > 0 && !typing;
  const m = look().marks;
  return (
    <div className="quick" ref={box} data-tauri-drag-region onKeyDown={(e) => e.key === 'Escape' && void api.quickHide()}>
      <div className={`quick-page entry t-task ${ink}`} data-tauri-drag-region>
        <span className="mark still">
          <svg viewBox="0 0 28 28" aria-hidden="true">
            <path className="ring" d={m.ring} />
          </svg>
        </span>
        <input
          ref={field}
          className="t"
          aria-label="Новое дело"
          placeholder="Что сделать"
          autoComplete="off"
          spellCheck={false}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setTyping(true);
            setSaid(null);
          }}
          onKeyDown={(e) => {
            if (e.key !== 'Enter' || e.nativeEvent.isComposing) return;
            e.preventDefault();
            void save();
          }}
        />
      </div>
      <div className="quick-tray" data-tauri-drag-region>
        <div className="quick-got" aria-live="polite">
          {said ? (
            <p className={`small${said.bad ? ' warn-text' : ''}`} role="status">
              {said.text}
            </p>
          ) : read?.parts.length ? (
            <Got got={read} bare={bare} reasons onRefuse={refuse} />
          ) : (
            <p className="small muted">Сегодня. Можно с датой: «завтра в 15 созвон»</p>
          )}
        </div>
        <div className="tray-row">
          <Pens ink={ink} onPick={take} />
          <button type="button" className="btn primary" onClick={() => void save()}>
            Записать
          </button>
        </div>
      </div>
    </div>
  );
}
