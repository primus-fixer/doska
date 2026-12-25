// Фото: раздел в карточке и просмотр на весь экран — листают пальцем или стрелками, нажали на снимок — крупнее.
import { useEffect, useLayoutEffect, useRef, useState, type MouseEvent } from 'react';
import { api, inApp, isMobileApp, message, type Line, type Photo } from '../api';
import * as book from '../book';
import { useDeskContext } from '../desk';
import { Picture } from '../page/Photos';
import { pickPhotos, useBlob } from '../photos';
import { Icon } from '../ui';

/** Снимают камерой телефона, остальные только выбирают файл. */
export const hasCamera = isMobileApp || (!inApp && window.matchMedia('(pointer: coarse)').matches);

export function PhotosField({ photos, onAdd, onOpen }: { photos: Photo[]; onAdd: (files: File[]) => void; onOpen: (at: number) => void }) {
  const add = async (camera: boolean) => {
    const files = await pickPhotos(camera);
    if (files.length) onAdd(files);
  };
  return (
    <div className="field">
      <span>Фото</span>
      {photos.length > 0 && (
        <div className="shots">
          {photos.map((p, i) => (
            <button key={p.id} type="button" className="shot" aria-label={`Фото ${i + 1} из ${photos.length}. Посмотреть`} onClick={() => onOpen(i)}>
              <Picture photo={p} />
            </button>
          ))}
        </div>
      )}
      <div className="chips">
        {hasCamera && (
          <button type="button" className="chip iconchip" onClick={() => void add(true)}>
            <Icon name="camera" size={18} />
            Снять
          </button>
        )}
        <button type="button" className="chip iconchip" onClick={() => void add(false)}>
          <Icon name="image" size={18} />
          {hasCamera ? 'Из галереи' : 'Выбрать файл'}
        </button>
        {!hasCamera && <span className="small muted or">или перетащите сюда, или Ctrl+V</span>}
      </div>
    </div>
  );
}

/** Во сколько раз крупнее, когда на снимок нажали. */
const ZOOM = 2.6;

function Slide({ photo, zoom, onZoom }: { photo: Photo; zoom: boolean; onZoom: (on: boolean) => void }) {
  const url = useBlob(photo.photo);
  const box = useRef<HTMLDivElement>(null);
  const at = useRef<[number, number]>([0.5, 0.5]);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || !zoom) return;
    // Крупнее становится то место, на которое нажали.
    el.scrollLeft = el.scrollWidth * at.current[0] - el.clientWidth / 2;
    el.scrollTop = el.scrollHeight * at.current[1] - el.clientHeight / 2;
  }, [zoom]);
  const click = (e: MouseEvent<HTMLImageElement>) => {
    const b = e.currentTarget.getBoundingClientRect();
    at.current = [(e.clientX - b.left) / b.width, (e.clientY - b.top) / b.height];
    onZoom(!zoom);
  };
  return (
    <div className={`slide${zoom ? ' zoom' : ''}`} ref={box} style={zoom ? undefined : { overflow: 'hidden' }}>
      {url ? (
        <img src={url} alt="" draggable={false} style={zoom ? { width: `${ZOOM * 100}%`, maxHeight: 'none' } : undefined} onClick={click} />
      ) : (
        <p>{url === null ? 'Снимок ещё не пришёл с другого устройства' : ''}</p>
      )}
    </div>
  );
}

export function PhotosView({ line: given, at }: { line: Line; at: number }) {
  const desk = useDeskContext();
  const [line] = book.useLine(given.id);
  const photos = (line ?? given).photos;
  const [i, setI] = useState(at);
  const [zoom, setZoom] = useState(false);
  const row = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const n = photos.length;
  const here = Math.min(i, n - 1);
  const photo = photos[here];
  const close = desk.back;
  const show = (to: number, smooth = true) => {
    const el = row.current;
    if (!el || to < 0 || to >= n) return;
    setZoom(false);
    el.scrollTo({ left: to * el.clientWidth, behavior: smooth && !window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'smooth' : 'auto' });
    setI(to);
  };
  useLayoutEffect(() => show(at, false), []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => box.current?.focus({ preventScroll: true }), []);
  // Последний снимок удалили — смотреть больше нечего.
  useEffect(() => {
    if (!n) close();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [n]);
  if (!photo) return null;
  const name = `${(line ?? given).text} ${here + 1}`;
  return (
    <div
      className="viewer sheet-back"
      ref={box}
      tabIndex={-1}
      role="dialog"
      aria-modal="true"
      aria-label={`Фото: ${given.text}`}
      onKeyDown={(e) => {
        const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
        if (e.key !== 'Escape' && !step) return;
        e.preventDefault();
        e.stopPropagation();
        if (step) show(here + step);
        else if (zoom) setZoom(false);
        else close();
      }}
    >
      <header>
        <p>
          <span>{(line ?? given).text}</span>
          {n > 1 && (
            <span className="num">
              {here + 1} из {n}
            </span>
          )}
        </p>
        <button type="button" className="icon-btn" aria-label="Закрыть" onClick={close}>
          <Icon name="x" size={24} stroke={2} />
        </button>
      </header>
      <div
        className="slides"
        ref={row}
        style={zoom ? { overflow: 'hidden' } : undefined}
        onScroll={(e) => {
          const el = e.currentTarget;
          const to = Math.round(el.scrollLeft / el.clientWidth);
          if (to !== i) setI(to);
        }}
      >
        {photos.map((p, k) => (
          <Slide key={p.id} photo={p} zoom={zoom && k === here} onZoom={setZoom} />
        ))}
      </div>
      {n > 1 && !hasCamera && (
        <>
          <button type="button" className="icon-btn prev" aria-label="Предыдущее фото" disabled={here === 0} onClick={() => show(here - 1)}>
            <Icon name="left" size={28} stroke={2} />
          </button>
          <button type="button" className="icon-btn next" aria-label="Следующее фото" disabled={here === n - 1} onClick={() => show(here + 1)}>
            <Icon name="right" size={28} stroke={2} />
          </button>
        </>
      )}
      <footer>
        <button type="button" className="btn" onClick={() => void api.photoShare(photo.photo, name).then((t) => t && desk.say(t), (e) => desk.say(message(e)))}>
          <Icon name={hasCamera ? 'share' : 'download'} size={20} />
          {hasCamera ? 'Поделиться' : 'Сохранить'}
        </button>
        <button type="button" className="btn" onClick={() => void desk.act('Фото удалено', () => api.photoRemove(given.id, photo.id))}>
          <Icon name="trash" size={20} />
          Удалить
        </button>
      </footer>
    </div>
  );
}
