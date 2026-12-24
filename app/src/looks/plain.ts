import { EXACT } from './marks';
import type { Look } from './types';

/** «Минимализм»: kit как есть, с пятью расцветками, без бумаги и украшений. Сделанное — тонкая черта и бледный текст. */
export const plain: Look = {
  name: 'Минимализм',
  hand: null,
  marks: EXACT,
  stroke: { width: 1.25, wave: 0 },
  mark: 1.75,
  pens: null,
};
