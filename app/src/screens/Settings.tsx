import { useEffect, useState } from 'react';
import { UpdateSection, bytesText } from '@primus-fixer/kit/ui';
import { api, inApp, message, type About } from '../api';
import * as book from '../book';
import { useDeskContext } from '../desk';
import type { LookPrefs } from '../looks';
import { Cut, NAME } from '../ui';
import BackupSection from './Backup';
import ClaudeSection from './Claude';
import CloudSection from './Cloud';
import DaySection from './DayPrefs';
import DeletedSection from './Deleted';
import LookSection from './Look';
import { QuickSection, RemindSection, WidgetSection, useReminders } from './Reminders';
import SecuritySection, { type Security } from './Security';
import WifiSection from './Wifi';

type Props = {
  prefs: LookPrefs;
  setPrefs: (p: Partial<LookPrefs>) => void;
  /** Какая тема сейчас: в «Как в системе» её выбирает система. */
  theme: 'light' | 'dark';
  /** Зачёркивать движением по тексту. */
  strike: boolean;
  setStrike: (on: boolean) => void;
  /** Подсказывать цвет по словам. */
  guess: boolean;
  setGuess: (on: boolean) => void;
  /** Вход по PIN-коду и отпечатку. */
  security: Security;
};

const METHOD: Record<string, string> = {
  dpapi: 'ключ базы защищён учётной записью Windows',
  'android-keystore': 'ключ базы — в хранилище ключей Android',
  file: 'ключ базы — в файле рядом с базой (режим разработки)',
  demo: 'демо в браузере: данные не сохраняются',
};

/** Настройки — один экран из разделов под катом. */
export default function Settings({ prefs, setPrefs, theme, strike, setStrike, guess, setGuess, security }: Props) {
  const desk = useDeskContext();
  const [about, setAbout] = useState<About | null>(null);
  const reminders = useReminders();
  useEffect(() => {
    api.about().then(setAbout, (e) => desk.say(message(e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // Пришли записи с другого устройства или из копии.
  const reload = () => void book.reload();

  return (
    <div className="inner">
      <div className="stack settings">
        <h1 className="screen-title">Настройки</h1>
        <LookSection prefs={prefs} setPrefs={setPrefs} theme={theme} />
        <DaySection strike={strike} setStrike={setStrike} guess={guess} setGuess={setGuess} />
        <RemindSection state={reminders} />
        <WidgetSection state={reminders} />
        <QuickSection state={reminders} />
        <SecuritySection sec={security} />
        <WifiSection onSynced={reload} />
        <CloudSection />
        <BackupSection toast={desk.say} onRestored={reload} />
        <ClaudeSection />
        <UpdateSection api={api} />
        <DeletedSection />
        <Cut id="data" title="Данные">
          <p className="small muted">
            Страницы — в зашифрованной базе на устройстве{about ? `; ${METHOD[about.key_method] ?? about.key_method}` : ''}. На другие устройства они уходят только по Wi-Fi или через облако — зашифрованными.
          </p>
          {!!about?.photos[0] && (
            <p className="small muted">
              Фото: {about.photos[0]}, вместе — {bytesText(about.photos[1])}. Удалённое фото занимает место ещё сутки, а фото удалённой строки — 30 дней.
            </p>
          )}
          {!inApp && <p className="small warn-text">Это демо в браузере: изменения пропадут после перезагрузки.</p>}
        </Cut>
        <p className="small muted3">
          {NAME} {__APP_VERSION__}
        </p>
      </div>
    </div>
  );
}
