// Фото к строкам: выбор, уменьшение и показ. Снимок хранится дважды: целиком и маленький — для страницы.
import { imagesOf, openImage, pickFiles, toJpeg } from '@primus-fixer/kit/ui';
import { useEffect, useState } from 'react';
import { api, type NewPhoto, type Photo } from './api';
import { newId } from './book';

/** Длинная сторона, точек: надпись на шкафу и шильдик читаются, а снимок весит 200–400 КБ. */
const SIDE = 1600;
const SMALL = 320;

/** Окно выбора; `camera` — на телефоне сразу камера. Галерея называет вид снимка не всегда, поэтому берём всё, что выбрали:
 * не картинка — так и скажем. */
export const pickPhotos = (camera: boolean): Promise<File[]> => pickFiles({ accept: 'image/*', capture: camera, multiple: !camera });

export { imagesOf };

/** Снимок из буфера. Word и Excel кладут к тексту ещё и картинку — тогда вставляют текст. */
export const pasted = (data: DataTransfer | null): File[] => (data?.types.includes('text/plain') ? [] : imagesOf(data?.files));

async function toPhoto(file: Blob): Promise<NewPhoto> {
  const img = await openImage(file);
  const full = toJpeg(img, SIDE);
  return { id: newId().slice(0, 8), ...full, small: toJpeg(img, SMALL).data };
}

/** Снимки по одному: не открылся один — остальные всё равно на месте. Возвращает, сколько вышло и что помешало другим. */
export async function eachPhoto(files: File[], put: (p: NewPhoto) => unknown): Promise<[number, unknown]> {
  let n = 0;
  let bad: unknown = null;
  for (const f of files) {
    try {
      await put(await toPhoto(f));
      n++;
    } catch (e) {
      bad = e;
    }
  }
  return [n, bad];
}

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
  useEffect(() => {
    let alive = true;
    let p = urls.get(id);
    if (!p) urls.set(id, (p = api.blobUrl(id)));
    p.then(
      (url) => {
        // Не пришёл — спросим снова, когда экран перерисуется.
        if (!url) urls.delete(id);
        if (alive) set({ id, url });
      },
      () => urls.delete(id),
    );
    return () => {
      alive = false;
    };
  }, [id]);
  return got?.id === id ? got.url : undefined;
}
