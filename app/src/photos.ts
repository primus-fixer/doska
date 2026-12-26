// Фото к строкам: выбор, уменьшение и показ. Снимок хранится дважды: целиком и маленький — для страницы.
import { imagesOf, pickPhotos, toJpegs, type Picked } from '@primus-fixer/kit/ui';
import { useEffect, useState } from 'react';
import { api, type NewPhoto, type Photo } from './api';
import { newId, useVersion } from './book';

/** Длинная сторона, точек: надпись на шкафу и шильдик читаются, а снимок весит 200–400 КБ. */
const SIDES = [1600, 320];
/** Больше у одной строки не бывает (`doska_core::photos`). */
const MOST = 10;

export { imagesOf };

/** Снимки, готовые к записи; `why` — что сказать, если вышло не всё. */
export type Shots = { photos: NewPhoto[]; why: string };

const ready = ({ shots, bad, more }: Picked): Shots => ({
  photos: shots.map(([full, small]) => ({ id: newId().slice(0, 8), ...full, small: small.data })),
  why: [
    bad && (shots.length ? `Не открылось: ${bad}` : 'Снимок не открылся: подходят JPEG, PNG и WebP'),
    more && `У одной строки — не больше ${MOST} фото`,
  ]
    .filter(Boolean)
    .join('. '),
});

/** Галерея или, на телефоне, камера; `had` — сколько снимков у строки уже есть. */
export const pickShots = async (camera: boolean, had: number): Promise<Shots> => ready(await pickPhotos({ camera, most: camera ? 1 : Math.max(1, MOST - had), sides: SIDES }));

/** Снимки из буфера или перетащенные. */
export const shotsOf = async (files: File[]): Promise<Shots> => ready(await toJpegs(files, SIDES, MOST));

/** Снимок из буфера. Word и Excel кладут к тексту ещё и картинку — тогда вставляют текст. */
export const pasted = (data: DataTransfer | null): File[] => (data?.types.includes('text/plain') ? [] : imagesOf(data?.files));

const urls = new Map<string, Promise<string | null>>();
/** Снимок к строке, которой ещё нет в базе: показать до того, как она записана. */
export function notYet(p: NewPhoto): Photo {
  const put = (id: string, base64: string) => {
    urls.set(id, Promise.resolve(`data:image/jpeg;base64,${base64}`));
    return id;
  };
  return { id: p.id, photo: put(`new-${p.id}`, p.data), small: put(`new-${p.id}-s`, p.small), w: p.w, h: p.h, size: 0 };
}
/** Снимок по номеру вложения; `undefined` — читается, `null` — ещё не пришёл с другого устройства. */
export function useBlob(id: string): string | null | undefined {
  const [got, set] = useState<{ id: string; url: string | null }>();
  // Снимок приходит позже записи: пока его нет, спрашиваем снова каждый раз, когда страницы перечитаны.
  const version = useVersion();
  const again = got?.id === id && got.url === null ? version : 0;
  useEffect(() => {
    let alive = true;
    let p = urls.get(id);
    if (!p) urls.set(id, (p = api.blobUrl(id)));
    p.then(
      (url) => {
        if (!url) urls.delete(id);
        if (alive) set({ id, url });
      },
      () => urls.delete(id),
    );
    return () => {
      alive = false;
    };
  }, [id, again]);
  return got?.id === id ? got.url : undefined;
}
