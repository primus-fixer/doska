// Окно поверх: закрывается кнопкой, нажатием мимо и клавишей Esc.
import { useEffect, useRef, type ClipboardEvent, type DragEvent, type ReactNode } from 'react';
import { imagesOf, pasted } from '../photos';
import { Icon } from '../ui';

/** `onFiles` — что сделать со снимками, которые вставили или перетащили в окно. */
export function Sheet({ title, label, onClose, onFiles, children, className = '' }: { title: string; label?: string; onClose: () => void; onFiles?: (files: File[]) => void; children: ReactNode; className?: string }) {
  const box = useRef<HTMLDivElement>(null);
  const back = useRef<Element | null>(null);
  useEffect(() => {
    back.current = document.activeElement;
    if (!box.current?.contains(document.activeElement)) box.current?.focus({ preventScroll: true });
    return () => {
      // Окно закрылось — фокус туда, откуда его открыли.
      if (back.current instanceof HTMLElement && document.contains(back.current)) back.current.focus({ preventScroll: true });
    };
  }, []);
  // Нажатая кнопка исчезла (выбрали день — календарь закрылся): фокус остаётся в окне, а не уходит на страницу под ним.
  useEffect(() => {
    if (document.activeElement === document.body) box.current?.focus({ preventScroll: true });
  });
  // Выехала клавиатура телефона, окно стало ниже — поле, в котором пишут, остаётся на виду.
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      const field = document.activeElement;
      if (field?.matches('input, textarea') && el.contains(field)) field.scrollIntoView({ block: 'nearest' });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const take = (e: ClipboardEvent | DragEvent, files: File[]) => {
    if (!onFiles || !files.length) return;
    e.preventDefault();
    onFiles(files);
  };
  return (
    <div
      className="sheet-back"
      onClick={(e) => e.target === e.currentTarget && onClose()}
      onPaste={(e) => take(e, pasted(e.clipboardData))}
      onDragOver={(e) => onFiles && e.dataTransfer.types.includes('Files') && e.preventDefault()}
      onDrop={(e) => take(e, imagesOf(e.dataTransfer.files))}
    >
      <div
        className={`sheet ${className}`}
        ref={box}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-label={label ?? title}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            e.stopPropagation();
            onClose();
          } else if (e.key === 'Tab') trap(e.currentTarget, e.nativeEvent);
        }}
      >
        <div className="sheet-head">
          <h2 className="sec">{title}</h2>
          <button type="button" className="icon-btn" aria-label="Закрыть" onClick={onClose}>
            <Icon name="x" size={24} stroke={2} />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

/** Tab ходит внутри окна, а не по странице под ним. */
function trap(box: HTMLElement, e: globalThis.KeyboardEvent) {
  const all = [...box.querySelectorAll<HTMLElement>('button, input, select, textarea, a[href]')].filter((x) => !x.hasAttribute('disabled') && x.offsetParent !== null);
  if (!all.length) return;
  const [first, last] = [all[0], all[all.length - 1]];
  if (e.shiftKey && (document.activeElement === first || document.activeElement === box)) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && document.activeElement === last) {
    e.preventDefault();
    first.focus();
  }
}
