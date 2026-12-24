import { DRAWN } from './marks';
import type { Look } from './types';

/** «Ежедневник»: бумага с полями; рукописным — то, что написал человек, печатным — дата, часы и кнопки. */
export const paper: Look = {
  name: 'Ежедневник',
  hand: { size: 24, weight: 500 },
  marks: DRAWN,
  stroke: { width: 1.9, wave: 1.25 },
  mark: 1.7,
  pens: 'pen',
  papers: { line: 'Линейка', cell: 'Клетка', dots: 'Точки', clean: 'Чистая' },
  light: {
    ui: { bg: '#E3E8EB', surf: '#F4F7F8', inset: '#D5DDE1', ink: '#1D2A35', ink2: '#44525D', ink3: '#586671', line: '#C2CCD2', own: '#2747A3', ownBg: '#DBE3F6', onOwn: '#FFFFFF', work: '#8A4517', workBg: '#F3E2D4', onWork: '#FFFFFF', pos: '#0B6B57', warn: '#A4262C', warnBg: '#F8E3E1' },
    page: { bg: '#FDFDFB', surf: '#FFFFFF', inset: '#EDF1F3', ink: '#1D2A35', ink2: '#4F5D68', ink3: '#61707B', line: '#D3DCE2', own: '#2443A0', work: '#8A4214', rule: '#C5D6E6', margin: '#E3A29B', red: '#B3352C', glow: 'rgba(255, 214, 92, .62)', edge: '#CBD4D9', shade: 'rgba(29, 42, 53, .10)' },
  },
  dark: {
    ui: { bg: '#13181C', surf: '#1B2126', inset: '#273037', ink: '#E9E7E0', ink2: '#B8BDBF', ink3: '#969DA1', line: '#333D45', own: '#A9C1FF', ownBg: '#26324F', onOwn: '#0E1830', work: '#F0B485', workBg: '#3D2B1C', onWork: '#2A1708', pos: '#5FCFB0', warn: '#F4968E', warnBg: '#43241F' },
    page: { bg: '#1E252B', surf: '#262E35', inset: '#2C363E', ink: '#E9E7E0', ink2: '#B3B9BC', ink3: '#969DA1', line: '#3A464F', own: '#AFC5FF', work: '#F2B98C', rule: '#35434F', margin: '#7C4C48', red: '#F0A198', glow: 'rgba(255, 186, 73, .27)', edge: '#2E3840', shade: 'rgba(0, 0, 0, .28)' },
  },
};
