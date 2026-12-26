// Резервная копия — общий раздел из kit; здесь — слова приложения и счётчики копии (src-tauri/src/backup.rs).
import { BackupSection as Section, bytesText, countText, type BackupStatus, type BackupWords } from '@primus-fixer/kit/ui';
import { useEffect, useState } from 'react';
import { api, inApp, message } from '../api';
import { FEMININE, NAME } from '../ui';

const WORDS: BackupWords = {
  name: NAME,
  feminine: FEMININE,
  ext: 'doska',
  what: 'Все страницы, заметки, привычки, фото и настройки',
  phone: 'Страницы с телефона попадают',
  counts: (c) => [
    ...(c.lines ? [countText(c.lines, ['строка', 'строки', 'строк'])] : []),
    ...(c.days ? [countText(c.days, ['страница', 'страницы', 'страниц'])] : []),
    ...(c.habits ? [countText(c.habits, ['привычка', 'привычки', 'привычек'])] : []),
    ...(c.photos ? [countText(c.photos, ['фото', 'фото', 'фото'])] : []),
  ],
};

/** С фото копия тяжелеет, а ежедневных хранится четырнадцать: с этого размера предлагаем делать их реже. */
const HEAVY = 200 * 1024 * 1024;

function Heavy({ toast }: { toast: (text: string) => void }) {
  const [st, setSt] = useState<BackupStatus | null>(null);
  useEffect(() => {
    api.backupStatus().then(setSt, () => undefined);
  }, []);
  const bytes = st?.last?.bytes ?? 0;
  if (!st || st.every !== 'day' || bytes < HEAVY) return null;
  return (
    <div className="heavy">
      <p className="small">
        Копия занимает {bytesText(bytes)}, а их хранится {st.keep}. Делайте их раз в неделю — хватит места надолго.
      </p>
      <button
        type="button"
        className="btn small line"
        onClick={() =>
          api.backupEvery('week').then(
            (next) => {
              setSt(next);
              toast('Копии — раз в неделю');
            },
            (e) => toast(message(e)),
          )
        }
      >
        Раз в неделю
      </button>
    </div>
  );
}

/** Настройки → «Резервная копия»: пароль копий, папка, автокопии, восстановление из файла. */
export default function BackupSection({ toast, onRestored }: { toast: (text: string) => void; onRestored: () => void }) {
  return (
    <>
      <Section api={api} words={WORDS} message={message} toast={toast} onRestored={onRestored} demo={!inApp} />
      <Heavy toast={toast} />
    </>
  );
}
