// Фото на странице: маленький снимок у правого края строки, их число — поверх. Нажали — снимки на весь экран.
import type { CSSProperties } from 'react';
import type { Line, Photo } from '../api';
import { useDeskContext } from '../desk';
import { useBlob } from '../photos';
import { Icon } from '../ui';
import { keepFocus } from './Line';
import { seeded } from './Strike';

/** `full` — снимок целиком, а не уменьшенный. */
export function Picture({ photo, alt = '', full }: { photo: Photo; alt?: string; full?: boolean }) {
  const url = useBlob(full ? photo.photo : photo.small);
  if (url) return <img src={url} alt={alt} draggable={false} />;
  return (
    <span className="nopic">
      <Icon name="image" size={18} />
    </span>
  );
}

export function Thumb({ line }: { line: Line }) {
  const desk = useDeskContext();
  const n = line.photos.length;
  if (!n) return null;
  // Приклеено чуть неровно, у одной строки — всегда одинаково.
  const tilt = `${((seeded(line.id)() - 0.5) * 9).toFixed(1)}deg`;
  return (
    <button
      type="button"
      className={`thumb${n > 1 ? ' many' : ''}`}
      style={{ '--tilt': tilt } as CSSProperties}
      aria-label={`${n} фото: ${line.text}. Посмотреть`}
      title={`${n} фото`}
      onMouseDown={keepFocus}
      onClick={() => desk.openSheet({ type: 'photos', line, at: 0 })}
    >
      <Picture photo={line.photos[0]} />
      {n > 1 && <span className="num">{n}</span>}
    </button>
  );
}
