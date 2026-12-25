// Ссылки, телефоны и почта из текста дела и заметки — в карточке они становятся кнопками.
export type Link = { kind: 'link' | 'phone' | 'mail'; label: string; url: string };

const SITE = /(?<![\p{L}\d@])(?:https?:\/\/|www\.)[^\s<>«»"']+/giu;
const MAIL = /[\p{L}\d._%+-]+@[\p{L}\d-]+(?:\.[\p{L}\d-]+)*\.\p{L}{2,}/giu;
/** «+7 912 345-67-89», «8 (912) 345 67 89». Шесть цифр подряд — не телефон, а номер заявки. */
const PHONE = /(?<![\d\p{L}])(?:\+\d{1,3}|8)[\s\u00a0(-]{0,2}\d{3}[\s\u00a0)-]{0,2}\d{3}[\s\u00a0-]?\d{2}[\s\u00a0-]?\d{2}(?!\d)/gu;
/** Больше кнопок — уже не карточка дела. */
const MAX = 6;

/** Знаки, которыми кончается фраза, а не ссылка; скобка — если в самой ссылке её не открывали. */
const tail = (s: string): string => {
  const cut = s.replace(/[.,;:!?…]+$/, '');
  const n = (c: string) => cut.split(c).length;
  return cut.endsWith(')') && n(')') > n('(') ? tail(cut.slice(0, -1)) : cut;
};

function readable(path: string): string {
  try {
    return decodeURI(path);
  } catch {
    return path;
  }
}

function site(found: string): Link | null {
  try {
    const u = new URL(/^www\./i.test(found) ? `https://${found}` : found);
    const label = `${u.host.replace(/^www\./, '')}${u.pathname === '/' ? '' : readable(u.pathname)}`;
    return { kind: 'link', label: label.length > 34 ? `${label.slice(0, 33)}…` : label, url: u.href };
  } catch {
    return null;
  }
}

/** Что из текста можно открыть — по порядку и без повторов. */
export function linksOf(text: string): Link[] {
  const found: [number, Link][] = [];
  for (const m of text.matchAll(SITE)) {
    const link = site(tail(m[0]));
    if (link) found.push([m.index, link]);
  }
  // Почта и цифры внутри ссылки — её часть.
  const rest = text.replace(SITE, (s) => ' '.repeat(s.length));
  for (const m of rest.matchAll(MAIL)) found.push([m.index, { kind: 'mail', label: m[0], url: `mailto:${m[0]}` }]);
  for (const m of rest.matchAll(PHONE)) found.push([m.index, { kind: 'phone', label: m[0], url: `tel:${m[0].replace(/[^\d+]/g, '')}` }]);
  const all = found.sort((a, b) => a[0] - b[0]).map(([, l]) => l);
  return all.filter((l, i) => all.findIndex((x) => x.url === l.url) === i).slice(0, MAX);
}
