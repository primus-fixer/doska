// Демо в браузере (`npm run dev`): те же команды, что у приложения, но в памяти — для разработки экранов
// без Tauri. Связи по Wi-Fi и облака здесь нет: разделы показывают, как они выглядят.
import type { Api, ClaudeStatus, LockStatus, Phone, RemindPrefs, Reminders } from './api';
import { demoBackup, type CloudStatus, type LanView } from '@primus-fixer/kit/ui';
import { common, demoBook, demoCount } from './demoBook';
import { demoHabits, demoPhotos } from './demoHabits';
import { demoMore } from './demoMore';
import { demoStats } from './demoStats';
import { NAME } from './ui';

let pin: string | null = null;
let locked = false;
let recovering = false;

const lockView = (error: string | null = null): LockStatus => ({
  pin: !!pin,
  locked,
  bio: false,
  bio_ready: false,
  bio_kind: '',
  recover: '',
  wait: 0,
  left: 5,
  recovery: false,
  key: 'demo',
  notice: null,
  error,
});

const LAN: LanView = { name: 'Демо', hosts: ['192.168.1.20'], code: null, note: null, peers: [], nearby: [] };
let lan: LanView = { ...LAN };

const CLOUD_OFF: CloudStatus = {
  desktop: true,
  providers: [
    { code: 'yadisk', title: 'Яндекс Диск', kind: 'password' },
    { code: 'webdav', title: 'Другой сервер WebDAV', kind: 'password' },
  ],
  state: 'off',
  provider: null,
  title: null,
  login: null,
  dav: null,
  cloud_exists: false,
  backup_password: false,
  every: 'auto',
  running: false,
  progress: null,
  last: null,
  error: null,
  key_pending: false,
  notice: null,
};
let cloud: CloudStatus = { ...CLOUD_OFF };

// Разделы настроек — какими они бывают на телефоне: демо открыли с телефона или попросили `?phone`.
const onPhone = typeof location !== 'undefined' && (new URLSearchParams(location.search).has('phone') || window.matchMedia('(pointer: coarse)').matches);
let phone: Phone = { allowed: false, exact: true, free: false, maker: 'Xiaomi', pins: true, widgets: ['day'] };
let prefs: RemindPrefs = { on: true, morning: null, evening: null, open: false };
let computer = { tray: true, autostart: false, keys: 'Ctrl+Alt+D' as string | null, taken: false };
const reminders = (): Reminders => ({ ...prefs, before: common.before, pin: !!pin, phone: onPhone ? { ...phone } : null, computer: onPhone ? null : { ...computer } });

/** Коннектор: на «телефоне» его нет, а журнал — для примера. */
const ago = (min: number) => Math.floor(Date.now() / 1000) - min * 60;
let claude: ClaudeStatus = {
  desktop: !/[?&]phone/.test(location.search),
  on: false,
  write: false,
  log: [
    { id: 3, at: ago(2), text: 'записал «созвон с Петровым» — 25 декабря, 15:00', wrote: true, undone: false },
    { id: 2, at: ago(3), text: 'посмотрел 21–27 декабря', wrote: false, undone: false },
    { id: 1, at: ago(1500), text: 'искал «картриджи»', wrote: false, undone: false },
  ],
};

const now = () => Math.floor(Date.now() / 1000);
const noSync = () => Promise.reject(new Error('В демо в браузере связи с другими устройствами нет'));
const quiet = async () => () => undefined;

export const demo: Api = {
  lockStatus: async () => lockView(),
  pinUnlock: async (code) => {
    if (code !== pin) return lockView('Неверный PIN-код');
    locked = false;
    return lockView();
  },
  pinSet: async (code, current) => {
    if (pin && !recovering && current !== pin) return lockView('Неверный PIN-код');
    pin = code;
    recovering = false;
    return lockView();
  },
  pinOff: async (current) => {
    if (current !== pin) return lockView('Неверный PIN-код');
    pin = null;
    locked = false;
    return lockView();
  },
  bioUnlock: async () => lockView('В демо вход по отпечатку недоступен'),
  bioSet: async () => lockView('В демо вход по отпечатку недоступен'),
  pinRecover: async () => {
    locked = false;
    recovering = true;
    return { ...lockView(), recovery: true };
  },
  lockNow: async () => {
    if (pin) locked = true;
    return lockView();
  },
  appVisible: async () => lockView(),
  onLocked: quiet,
  lanStatus: async () => ({ ...lan }),
  lanScan: async () => ({ ...lan }),
  lanCodeStart: async () => {
    lan = { ...lan, code: { code: 'DEMO2026', secs: 300, left: 5, wrong: 0, qr_svg: '', hosts: lan.hosts, port: 0 } };
    return { ...lan };
  },
  lanCodeStop: async () => {
    lan = { ...lan, code: null };
    return { ...lan };
  },
  lanPair: noSync,
  lanPairQr: noSync,
  lanSyncNow: noSync,
  lanUnpair: async () => ({ ...lan }),
  onLan: quiet,
  cloudStatus: async () => ({ ...cloud }),
  cloudDavLogin: async (kind, url, user) => {
    const host = url ? new URL(url).host : 'webdav.yandex.ru';
    cloud = { ...cloud, state: 'password', provider: kind, title: kind === 'yadisk' ? 'Яндекс Диск' : 'Сервер WebDAV', dav: { url: url ?? 'https://webdav.yandex.ru', host, user: user.trim() }, error: null };
    return { ...cloud };
  },
  cloudAppPasswords: async () => undefined,
  cloudPassword: async () => {
    const last = { at: now(), received: 0, sent: 0, files_received: 0, files_sent: 0, files_waiting: 0, whole_received: 0, whole_sent: 0, whole_waiting: 0, problems: [] };
    cloud = { ...cloud, state: 'ready', cloud_exists: true, backup_password: true, last };
    return { ...cloud };
  },
  cloudSyncNow: async () => {
    cloud = { ...cloud, last: cloud.last ? { ...cloud.last, at: now() } : null };
    return { ...cloud };
  },
  cloudEvery: async (every) => {
    cloud = { ...cloud, every };
    return { ...cloud };
  },
  cloudDisconnect: async () => {
    cloud = { ...CLOUD_OFF };
    return { ...cloud };
  },
  onCloud: quiet,
  ...demoBackup({ name: NAME, ext: 'doska' }),
  updateCurrent: async () => __APP_VERSION__,
  updateCheck: async () => ({ current: __APP_VERSION__, update: null }),
  updateInstall: async () => {
    throw 'в демо обновлений нет';
  },
  onUpdateProgress: quiet,
  about: async () => ({ version: __APP_VERSION__, key_method: 'demo', device: 'демо', records: demoCount(), photos: [3, 1_240_000] }),
  openLink: async (url) => void window.open(url, '_blank', 'noopener'),
  // Страница дня — выдуманные записи (demoBook.ts).
  ...demoBook,
  // Наборы и поиск (demoMore.ts), привычки и фото (demoHabits.ts), итоги (demoStats.ts).
  ...demoMore,
  ...demoHabits,
  ...demoPhotos,
  ...demoStats,
  // Внутри чужой страницы печатать нельзя.
  print: async () => {
    if (window.self !== window.top) throw 'Здесь только просмотр: печатает сама «Доска»';
    window.print();
  },
  claudeStatus: async () => ({ ...claude, log: claude.on ? claude.log : [] }),
  claudeSet: async (on, write) => (claude = { ...claude, on, write: on && write }),
  claudeLog: async () => [],
  claudeLogClear: async () => void (claude = { ...claude, log: [] }),
  claudeUndo: async (id) => void (claude = { ...claude, log: claude.log.map((e) => (e.id === id ? { ...e, undone: true } : e)) }),
  claudeBundle: async () => {
    throw 'В демо в браузере расширения нет';
  },
  onClaude: quiet,
  reminders: async () => reminders(),
  remindersSet: async ({ prefs: p, before, keys, ...rest }) => {
    if (p) prefs = p;
    if (before) common.before = before;
    computer = { ...computer, ...rest, ...(keys !== undefined && { keys: keys || null }) };
    return reminders();
  },
  reminderTest: async () => {
    throw 'В демо в браузере напоминаний нет';
  },
  outsideStyle: async () => undefined,
  phone: async (what, name) => {
    if (what === 'pin' && name) phone = { ...phone, widgets: [...new Set([...phone.widgets, name])] };
    if (what === 'ask' || what === 'allow') phone = { ...phone, allowed: true };
    if (what === 'battery') phone = { ...phone, free: true };
  },
  opened: async () => ({ day: '', what: '' }),
  onOpened: quiet,
  onChanged: quiet,
  quickRead: async (q) => demoBook.lineRead('', q.text, null, { was: null, ...q }),
  quickAdd: async (q) => {
    const id = Array.from(crypto.getRandomValues(new Uint8Array(8)), (b) => b.toString(16).padStart(2, '0')).join('');
    const { day } = await demoBook.now();
    const done = await demoBook.lineWrite({ id, text: q.text, new: { id, day, ink: q.pen }, next: false, how: { was: null, ...q, typing: false } }, null);
    return { said: `Записано: ${done.went?.said ?? 'сегодня'}`, day };
  },
  quickFit: async () => undefined,
  quickHide: async () => undefined,
};
