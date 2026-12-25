// Фото к строкам: выбор, уменьшение и показ. Снимок хранится дважды: целиком и маленький — для страницы.
import { useEffect, useState } from 'react';
import { api, type NewPhoto, type Photo } from './api';
import { newId } from './book';

/** Длинная сторона, точек: надпись на шкафу и шильдик читаются, а снимок весит 200–400 КБ. */
const SIDE = 1600;
const SMALL = 320;

/** Окно выбора файлов; `camera` — на телефоне сразу камера. */
export function pickPhotos(camera: boolean): Promise<File[]> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'image/*';
    if (camera) input.setAttribute('capture', 'environment');
    else input.multiple = true;
    input.style.display = 'none';
    const finish = () => {
      input.remove();
      resolve(imagesOf(input.files));
    };
    input.addEventListener('change', finish);
    input.addEventListener('cancel', finish);
    document.body.append(input);
    input.click();
  });
}

/** Картинки из того, что выбрали, вставили или перетащили. */
export const imagesOf = (files: Iterable<File> | null | undefined): File[] => [...(files ?? [])].filter((f) => f.type.startsWith('image/'));

/** Снимок из буфера. Word и Excel кладут к тексту ещё и картинку — тогда вставляют текст. */
export const pasted = (data: DataTransfer | null): File[] => (data?.types.includes('text/plain') ? [] : imagesOf(data?.files));

function open(file: Blob): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    const url = URL.createObjectURL(file);
    img.onload = () => {
      URL.revokeObjectURL(url);
      resolve(img);
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      reject('Снимок не открылся: подходят JPEG, PNG и WebP');
    };
    img.src = url;
  });
}

/** JPEG не больше `side` точек по длинной стороне. */
function shrink(img: HTMLImageElement, side: number): { data: string; w: number; h: number } {
  const k = Math.min(1, side / Math.max(img.naturalWidth, img.naturalHeight));
  const [w, h] = [img.naturalWidth, img.naturalHeight].map((x) => Math.max(1, Math.round(x * k)));
  const el = document.createElement('canvas');
  el.width = w;
  el.height = h;
  const c = el.getContext('2d');
  if (!c) throw 'Снимок не обработался';
  // Прозрачное в JPEG стало бы чёрным.
  c.fillStyle = '#fff';
  c.fillRect(0, 0, w, h);
  c.imageSmoothingQuality = 'high';
  c.drawImage(img, 0, 0, w, h);
  const url = el.toDataURL('image/jpeg', 0.82);
  return { data: url.slice(url.indexOf(',') + 1), w, h };
}

export async function toPhoto(file: Blob): Promise<NewPhoto> {
  const img = await open(file);
  const full = shrink(img, SIDE);
  return { id: newId().slice(0, 8), ...full, small: shrink(img, SMALL).data };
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
