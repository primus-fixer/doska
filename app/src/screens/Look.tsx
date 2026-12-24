// «Вид»: оформление, тема, бумага, почерк и расцветка. Меняется сразу, у каждого устройства — своё.
import type { CSSProperties } from 'react';
import { SCHEMES, type ThemeMode } from '@primus-fixer/kit/ui';
import { HANDS, LOOKS, SIZES, lookTokens, type LookPrefs } from '../looks';
import { Cut, Seg } from '../ui';

const MODES: [ThemeMode, string][] = [
  ['light', 'Светлая'],
  ['dark', 'Тёмная'],
  ['system', 'Как в системе'],
];

/** Маленькая страница в этом оформлении. */
function Swatch({ id, prefs, theme }: { id: string; prefs: LookPrefs; theme: 'light' | 'dark' }) {
  const vars = Object.fromEntries(Object.entries(lookTokens({ ...prefs, look: id }, theme)).map(([k, v]) => [`--${k}`, v])) as CSSProperties;
  return (
    <span className={`sw look-${id}`} style={vars} aria-hidden="true">
      <span className="sw-page">
        <span className="sw-line own">Купить ёлку</span>
        <span className="sw-line work is-done">
          Отчёт
          <svg viewBox="0 0 60 8" preserveAspectRatio="none">
            <path d="M1 4.6C14 2.9 22 5.4 33 4s17-1.5 26 .3" />
          </svg>
        </span>
      </span>
    </span>
  );
}

export default function LookSection({ prefs, setPrefs, theme }: { prefs: LookPrefs; setPrefs: (p: Partial<LookPrefs>) => void; theme: 'light' | 'dark' }) {
  const look = LOOKS[prefs.look];
  const mode = MODES.find(([m]) => m === prefs.mode)?.[1].toLowerCase() ?? '';
  return (
    <Cut id="look" title="Вид" hint={`${look.name}, ${mode}`}>
      <p className="label">Оформление</p>
      <div className="looks" role="group" aria-label="Оформление">
        {Object.entries(LOOKS).map(([id, l]) => (
          <button key={id} type="button" className={`lookcard${prefs.look === id ? ' on' : ''}`} aria-pressed={prefs.look === id} onClick={() => setPrefs({ look: id })}>
            <Swatch id={id} prefs={prefs} theme={theme} />
            <span>{l.name}</span>
          </button>
        ))}
      </div>
      <p className="label">Тема</p>
      <Seg cols small label="Тема" value={prefs.mode} options={MODES} onChange={(mode) => setPrefs({ mode })} />
      {look.papers && (
        <>
          <p className="label">Бумага</p>
          <Seg cols small label="Бумага" value={prefs.paper} options={Object.entries(look.papers)} onChange={(paper) => setPrefs({ paper })} />
        </>
      )}
      {look.hand && (
        <>
          <p className="label">Почерк</p>
          <div className="hands" role="group" aria-label="Почерк">
            {Object.entries(HANDS).map(([id, h]) => (
              <button key={id} type="button" className={`handbtn${prefs.hand === id ? ' on' : ''}`} aria-pressed={prefs.hand === id} onClick={() => setPrefs({ hand: id })}>
                <span style={{ fontFamily: h.css, fontSize: 22 * h.k }}>Съёмка в № 5</span>
                <span className="small muted">{h.name}</span>
              </button>
            ))}
          </div>
          <p className="label">Размер почерка</p>
          <Seg cols small label="Размер почерка" value={prefs.size} options={SIZES} onChange={(size) => setPrefs({ size })} />
        </>
      )}
      {!look.light && (
        <>
          <p className="label">Расцветка</p>
          <div className="schemes" role="group" aria-label="Расцветка">
            {Object.entries(SCHEMES).map(([id, s]) => (
              <button key={id} type="button" className={`scheme${id === prefs.scheme ? ' on' : ''}`} aria-pressed={id === prefs.scheme} onClick={() => setPrefs({ scheme: id })}>
                <span className="swatch" style={{ background: `linear-gradient(90deg, ${s[theme].own} 50%, ${s[theme].work} 50%)` }} />
                <span>{s.name}</span>
              </button>
            ))}
          </div>
        </>
      )}
    </Cut>
  );
}
