// Напоминания, виджеты и быстрый ввод: что включено на этом устройстве и что для этого нужно от телефона или компьютера.
import { useEffect, useState } from 'react';
import { api, isMobileApp, message, type RemindChange, type Reminders } from '../api';
import * as book from '../book';
import { clock } from '../dates';
import { useDeskContext } from '../desk';
import { LEADS, flip } from '../remind';
import { Cut, Icon, NAME, NAME_ACC, NAME_GEN } from '../ui';

export type State = { all: Reminders | null; set: (change: RemindChange) => void; ask: (what: 'allow' | 'notices' | 'exact' | 'battery' | 'pin', name?: string) => void };

/** Настройки читаются вместе с экраном и ещё раз, когда вернулись из настроек телефона: там могли что-то разрешить. */
export function useReminders(): State {
  const desk = useDeskContext();
  const [all, setAll] = useState<Reminders | null>(null);
  const fail = (e: unknown) => desk.say(message(e));
  useEffect(() => {
    const load = () => void api.reminders().then(setAll, fail);
    const back = () => document.visibilityState === 'visible' && load();
    load();
    document.addEventListener('visibilitychange', back);
    return () => document.removeEventListener('visibilitychange', back);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return {
    all,
    // Общая настройка видна и в карточке дела.
    set: (change) => void api.remindersSet(change).then((r) => (setAll(r), void book.tick()), fail),
    ask: (what, name) => void api.phone(what, name).then(() => api.reminders().then(setAll), fail),
  };
}

export function Switch({ label, hint, on, off, set }: { label: string; hint?: string; on: boolean; off?: boolean; set: (on: boolean) => void }) {
  return (
    <label className="cloud-check">
      <input type="checkbox" role="switch" aria-label={label} checked={on} disabled={off} onChange={(e) => set(e.target.checked)} />
      <span className="row-label">
        <span>{label}</span>
        {hint && <span className="small muted">{hint}</span>}
      </span>
    </label>
  );
}

/** Сводка по желанию: выключатель, а у включённой — во сколько. */
function Summary({ label, hint, at, usual, off, set }: { label: string; hint: string; at: string | null; usual: string; off: boolean; set: (at: string | null) => void }) {
  return (
    <>
      <Switch label={label} hint={hint} on={at !== null} off={off} set={(on) => set(on ? usual : null)} />
      {at !== null && (
        <label className="field inline">
          <span>Во сколько</span>
          <input type="time" value={at} disabled={off} onChange={(e) => e.target.value && set(e.target.value)} />
        </label>
      )}
    </>
  );
}

/** Где на телефонах разных марок разрешают работать в фоне: своя настройка у каждой. */
const MAKERS: [RegExp, string][] = [
  [/xiaomi|redmi|poco/i, `Обычно это «Настройки» → «Приложения» → «${NAME}»: включите «Автозапуск», а в «Контроле активности» выберите «Нет ограничений».`],
  [/huawei|honor/i, `Обычно это «Настройки» → «Батарея» → «Запуск приложений» → «${NAME}»: выключите автоматическое управление и разрешите все пункты.`],
  [/samsung/i, `Обычно это «Настройки» → «Батарея» → «Ограничения в фоновом режиме»: добавьте «${NAME_ACC}» в «Приложения, никогда не переходящие в спящий режим».`],
  [/oppo|realme|oneplus|vivo/i, `Обычно это «Настройки» → «Приложения» → «${NAME}» → «Батарея»: разрешите автозапуск и работу в фоне.`],
];

/** Чего телефон не разрешает. */
function Allow({ state }: { state: State }) {
  const phone = state.all?.phone;
  if (!phone) return null;
  const row = (text: string, button: string, what: 'allow' | 'exact' | 'battery', warn: boolean) => (
    <div className="allow">
      <p className={`small ${warn ? 'warn-text' : 'muted'}`}>{text}</p>
      <button type="button" className={`btn small ${warn ? 'primary' : 'line'}`} onClick={() => state.ask(what)}>
        {button}
      </button>
    </div>
  );
  const maker = MAKERS.find(([re]) => re.test(phone.maker))?.[1];
  return (
    <>
      {!phone.allowed && row('Телефон не показывает уведомления «Доски»: напоминаний не будет.', 'Разрешить', 'allow', true)}
      {phone.allowed && !phone.exact && row('Телефон не даёт напоминать точно в срок: напоминания могут опаздывать.', 'Разрешить', 'exact', true)}
      {phone.allowed && !phone.free && row(`Чтобы беречь батарею, телефон может остановить «${NAME_ACC}» вместе с напоминаниями. Если они опаздывают или не приходят, разрешите ей работать без ограничений.`, 'Настройки батареи', 'battery', false)}
      {phone.allowed && maker && <p className="small muted">{maker}</p>}
    </>
  );
}

export function RemindSection({ state }: { state: State }) {
  const desk = useDeskContext();
  const { all, set } = state;
  const prefs = all && { on: all.on, morning: all.morning, evening: all.evening, open: all.open };
  const put = (p: Partial<NonNullable<typeof prefs>>) => prefs && set({ prefs: { ...prefs, ...p } });
  const off = !prefs?.on;
  const secs = isMobileApp ? 10 : 5;
  const test = () =>
    api.reminderTest(secs).then(
      () => desk.say(isMobileApp ? `Придёт через ${secs} секунд — можно закрыть «${NAME_ACC}»` : `Придёт через ${secs} секунд`),
      (e) => desk.say(message(e)),
    );
  const blocked = all?.phone && !all.phone.allowed;
  const sums = [all?.morning && `утром в ${clock(all.morning)}`, all?.evening && `вечером в ${clock(all.evening)}`].filter(Boolean).join(', ');
  return (
    <Cut id="remind" title="Напоминания" hint={!all ? undefined : off ? 'выключены' : blocked ? 'телефон не разрешает' : sums || 'о делах со временем'}>
      <Allow state={state} />
      <Switch label="Напоминать на этом устройстве" on={!off} off={!all} set={(on) => put({ on })} />
      <div className="stack-s">
        <span className="label">О деле со временем</span>
        <div className="chips" role="group" aria-label="О деле со временем">
          {LEADS.slice(0, 5).map(([m, label]) => {
            const on = !!all?.before.includes(m);
            return (
              <button key={m} type="button" className={`chip${on ? ' sel' : ''}`} aria-pressed={on} disabled={off} onClick={() => all && set({ before: flip(all.before, m) })}>
                {label}
              </button>
            );
          })}
        </div>
        <p className="small muted">{all?.before.length ? '' : 'Ничего не выбрано — о делах со временем «Доска» молчит. '}Одинаково на всех ваших устройствах. У отдельного дела это меняет «Напомнить» в карточке; там же можно напомнить о деле без времени.</p>
      </div>
      <Summary label="Утром — что на сегодня" hint="Сколько дел, первое по времени и «Вчера осталось 3» с кнопкой «Всё на сегодня»" at={all?.morning ?? null} usual="08:00" off={off} set={(morning) => put({ morning })} />
      <Summary label="Вечером — что осталось" hint="С кнопкой «Всё на завтра»; в воскресенье и в последний день месяца — ещё и сколько сделано за неделю и за месяц" at={all?.evening ?? null} usual="21:00" off={off} set={(evening) => put({ evening })} />
      {all?.pin && (
        <Switch
          label="Показывать текст дел"
          hint={`Стоит PIN-код, поэтому в уведомлениях${all.phone ? ' и виджетах' : ''} — только время и сколько дел. Включите, если текст можно видеть, не открывая «${NAME_ACC}»`}
          on={all.open}
          set={(open) => put({ open })}
        />
      )}
      {all?.computer && (
        <>
          <Switch label="Работать в фоне" hint="Закрытое окно остаётся значком рядом с часами: напоминания приходят, новое дело записывается сочетанием клавиш. Выйти — из меню значка" on={all.computer.tray} set={(tray) => set({ tray })} />
          <Switch label="Запускаться вместе с компьютером" hint="Сразу значком, без окна: напоминания придут, даже если вы ничего не открывали" on={all.computer.autostart} off={!all.computer.tray} set={(autostart) => set({ autostart })} />
        </>
      )}
      <div className="sec-actions">
        <button type="button" className="btn line small" disabled={!all || !!blocked} onClick={() => void test()}>
          <Icon name="bell" size={18} />
          <span>Проверить напоминание</span>
        </button>
      </div>
    </Cut>
  );
}

/** Виджеты телефона: названия — как в списке виджетов Android. */
const WIDGETS: [string, string, string][] = [
  ['day', 'День', 'Дела на сегодня: отмечаются прямо в виджете'],
  ['line', 'Новая строка', 'Две ручки: взяли одну — и пишете, не открывая «Доски»'],
  ['date', 'Число', 'Отрывной календарь: число и сколько осталось'],
  ['next', 'Дальше', 'Ближайшее дело и через сколько оно'],
  ['week', 'Неделя', 'Семь дней: сколько в каждом дел и события на несколько дней'],
  ['habits', 'Привычки', 'Сегодняшние привычки: отмечаются прямо в виджете'],
];

export function WidgetSection({ state }: { state: State }) {
  const phone = state.all?.phone;
  if (!phone) return null;
  const placed = WIDGETS.filter(([id]) => phone.widgets.includes(id));
  return (
    <Cut id="widgets" title="Виджеты" hint={placed.length ? placed.map(([, name]) => name).join(', ') : 'не поставлены'}>
      {WIDGETS.map(([id, name, about]) => (
        <div key={id} className="allow">
          <p>
            {name}
            <span className="small muted">
              {about}
              {phone.widgets.includes(id) ? '. Уже стоит' : ''}
            </span>
          </p>
          {phone.pins && (
            <button type="button" className="btn small line" aria-label={`Поставить виджет «${name}»`} onClick={() => state.ask('pin', id)}>
              Поставить
            </button>
          )}
        </div>
      ))}
      <p className="small muted">
        {phone.pins ? 'Или подержите' : 'Чтобы поставить, подержите'} пустое место на главном экране и выберите «Виджеты» → «{NAME}». Выглядят они так же, как страница: оформление меняется в «Виде».
      </p>
      <p className="small muted">Записать дело можно и без виджета: подержите значок «{NAME_GEN}» или выберите её в «Поделиться» другого приложения — для текста, ссылки или фото.</p>
    </Cut>
  );
}

const KEYS: [string, string][] = [
  ['Ctrl+Alt+D', 'Ctrl + Alt + D'],
  ['Ctrl+Alt+N', 'Ctrl + Alt + N'],
  ['Ctrl+Alt+Space', 'Ctrl + Alt + Пробел'],
  ['Ctrl+Shift+Space', 'Ctrl + Shift + Пробел'],
  ['', 'выключено'],
];

/** Окошко быстрого ввода на компьютере. */
export function QuickSection({ state }: { state: State }) {
  const computer = state.all?.computer;
  if (!computer) return null;
  const keys = computer.keys ?? '';
  const words = KEYS.find(([k]) => k === keys)?.[1] ?? keys;
  return (
    <Cut id="quick" title="Быстрый ввод" hint={words}>
      <label className="field">
        <span>Сочетание клавиш</span>
        <select className="input" value={keys} onChange={(e) => state.set({ keys: e.target.value })}>
          {(KEYS.some(([k]) => k === keys) ? KEYS : [[keys, keys], ...KEYS]).map(([k, label]) => (
            <option key={k} value={k}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {computer.taken && <p className="small warn-text">Это сочетание держит другая программа. Выберите другое.</p>}
      <p className="small muted">Строка появляется поверх всех окон, в любой программе: напишите «завтра в 15 созвон» и нажмите Enter. То же открывает «Новое дело» в меню значка рядом с часами.</p>
    </Cut>
  );
}
