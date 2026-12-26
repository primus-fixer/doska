// Настройки → «Claude»: коннектор для приложения Claude на компьютере — включить, разрешить запись, установить — и журнал того,
// что он делал.
import { useCallback, useEffect, useState } from 'react';
import { api, message, type ClaudeEntry, type ClaudeStatus } from '../api';
import * as book from '../book';
import { clock, dayMonth, make } from '../dates';
import { useDeskContext } from '../desk';
import { Cut, NAME, NAME_ACC } from '../ui';
import { Switch } from './Reminders';

/** О чём спросить — чтобы было понятно, зачем это. */
const ASK = ['Что у меня на неделе и куда влезет стенд на 3 часа?', 'Что я сделал по работе за неделю — для отчёта?', 'Когда я последний раз заказывал картриджи?', 'Сколько раз я бегал в декабре?'];
const ASK_WRITE = ['Запиши созвон с Петровым завтра в 15, напомни за час', 'Перенеси всё недоделанное на понедельник'];

const upper = (s: string) => s[0].toUpperCase() + s.slice(1);

/** «24 декабря, 12:40» */
function when(at: number, today: string): string {
  const d = new Date(at * 1000);
  const day = make(d.getFullYear(), d.getMonth() + 1, d.getDate());
  const time = clock(d.toTimeString().slice(0, 5));
  return day === today ? `сегодня, ${time}` : `${dayMonth(day, today)}, ${time}`;
}

export default function ClaudeSection() {
  const desk = useDeskContext();
  const [state, setState] = useState<ClaudeStatus | null>(null);
  const [ended, setEnded] = useState(false);
  const [busy, setBusy] = useState(false);
  const fail = useCallback((e: unknown) => desk.say(message(e)), [desk.say]);
  const version = book.useVersion();

  // Журнал перечитывается и когда Claude что-то сделал, и когда записанное вернули из сообщения.
  useEffect(() => {
    let alive = true;
    const load = () => void api.claudeStatus().then((s) => alive && (setState(s), setEnded(s.log.length < 20)), fail);
    load();
    const off = api.onClaude(load).catch(() => () => undefined);
    return () => {
      alive = false;
      void off.then((f) => f());
    };
  }, [version, fail]);

  if (!state) return null;
  if (!state.desktop)
    return (
      <Cut id="claude" title="Claude" hint="на компьютере">
        <p className="small muted">
          Подключение к приложению Claude — на компьютере: там Claude отвечает, что на дне и на неделе, и, если разрешить, записывает дела. Записанное им приходит на телефон при обмене.
        </p>
      </Cut>
    );

  const { on, write, log } = state;
  const set = (on: boolean, write: boolean, words: string) => void api.claudeSet(on, write).then((s) => (setState(s), desk.say(words)), fail);
  const install = async (open: boolean) => {
    setBusy(true);
    try {
      const path = await api.claudeBundle(open);
      desk.say(open ? 'Расширение открыто: подтвердите установку в приложении Claude' : `Сохранено: ${path}`);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };
  const undo = (e: ClaudeEntry) =>
    void api.claudeUndo(e.id).then(() => {
      desk.say('Возвращено, как было');
      void book.reload();
    }, fail);
  const more = () =>
    void api.claudeLog(log[log.length - 1].id).then((next) => {
      setEnded(next.length < 20);
      setState((s) => s && { ...s, log: [...s.log, ...next] });
    }, fail);

  return (
    <Cut id="claude" title="Claude" hint={!on ? 'выключен' : write ? 'читает и записывает' : 'только читает'}>
      <p className="small muted">В приложении Claude на этом компьютере можно спрашивать о своих днях, а если разрешить запись — просить записать, перенести и отметить:</p>
      <ul className="small muted asks">
        {[...ASK, ...(write || !on ? ASK_WRITE : [])].map((x) => (
          <li key={x}>«{x}»</li>
        ))}
      </ul>
      <Switch
        label="Подключение для Claude"
        hint={`Claude видит только то, что запросит по вашей просьбе, — это уходит в Anthropic вместе с разговором. Пока «${NAME}» закрыта PIN-кодом, он не видит ничего`}
        on={on}
        set={(on) => set(on, write, on ? 'Claude может читать' : 'Подключение для Claude выключено')}
      />
      <Switch
        label="Разрешить запись"
        hint="Новые дела и подпункты, перенос, отметки дел и привычек. Удалить или переписать дело Claude не может, а записанное возвращается одной кнопкой"
        on={write}
        off={!on}
        set={(write) => set(true, write, write ? 'Claude может записывать' : 'Claude только читает')}
      />
      {on && (
        <>
          <div className="sec-actions">
            <button type="button" className="btn primary small" disabled={busy} onClick={() => void install(true)}>
              Установить в Claude
            </button>
            <button type="button" className="btn line small" disabled={busy} onClick={() => void install(false)}>
              Только сохранить файл
            </button>
          </div>
          <p className="small muted">
            «Доска для Claude.mcpb» сохраняется в «Загрузки» и открывается приложением Claude — оно спросит, установить ли расширение. Это нужно один раз. Запускать «{NAME_ACC}» самим не обязательно: если она закрыта, Claude откроет её сам.
          </p>
        </>
      )}
      {log.length > 0 && (
        <div className="stack-s">
          <h3 className="label">Что делал Claude</h3>
          {log.map((e) => (
            <div key={e.id} className="row clog">
              <span className="row-label">
                <span className={e.undone ? 'muted struck' : ''}>{upper(e.text)}</span>
                <span className="small muted">{when(e.at, desk.today)}</span>
              </span>
              {e.undone ? (
                <span className="small muted">возвращено</span>
              ) : (
                e.wrote && (
                  <button type="button" className="btn line small" onClick={() => undo(e)}>
                    Вернуть
                  </button>
                )
              )}
            </div>
          ))}
          <div className="sec-actions">
            {!ended && (
              <button type="button" className="link-btn small" onClick={more}>
                Показать ещё
              </button>
            )}
            <button type="button" className="link-btn small warn-text" onClick={() => void api.claudeLogClear().then(() => setState({ ...state, log: [] }), fail)}>
              Очистить журнал
            </button>
          </div>
          <p className="small muted">Журнал хранится на этом компьютере: последние 500 обращений.</p>
        </div>
      )}
    </Cut>
  );
}
