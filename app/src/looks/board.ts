import { DRAWN } from './marks';
import type { Look } from './types';

/** «Грифельная доска»: мелом написано всё, что на доске, — и дата, и часы, и «Сделано», и кнопки. */
export const board: Look = {
  name: 'Грифельная доска',
  hand: { size: 25, weight: 700 },
  marks: DRAWN,
  stroke: { width: 2.8, wave: 1.5 },
  mark: 2.4,
  pens: 'chalk',
  byHand: true,
  light: {
    ui: { bg: '#E8ECE9', surf: '#F8FAF8', inset: '#D9E0DB', ink: '#1A2823', ink2: '#42524A', ink3: '#56665E', line: '#C6D0C9', own: '#2C5A49', ownBg: '#D6E6DD', onOwn: '#FFFFFF', work: '#7A5A00', workBg: '#F4E8C6', onWork: '#FFFFFF', pos: '#1F6B4F', warn: '#A32A2A', warnBg: '#F6E1DD' },
    page: { bg: '#2F5C4C', surf: '#3A6858', inset: '#41705F', ink: '#F5F4EC', ink2: '#CFDDD5', ink3: '#BDD0C6', line: '#4C7A69', own: '#F8F7F0', work: '#FAE08A', rule: 'rgba(255, 255, 255, .10)', margin: 'rgba(255, 255, 255, .34)', red: '#FFC2AD', glow: '#F6AE84', edge: '#C9D1D3', shade: 'rgba(10, 25, 20, .22)' },
  },
  dark: {
    ui: { bg: '#0F1214', surf: '#181C1F', inset: '#242A2E', ink: '#ECEBE4', ink2: '#BBBFBE', ink3: '#989E9D', line: '#30373B', own: '#E4E3DC', ownBg: '#2E3438', onOwn: '#15191B', work: '#F3D77E', workBg: '#3A321A', onWork: '#221B05', pos: '#78CFA6', warn: '#F1968F', warnBg: '#40231F' },
    page: { bg: '#1D2225', surf: '#272D31', inset: '#2D3438', ink: '#F1F0E8', ink2: '#BCC1C0', ink3: '#9AA1A0', line: '#3A4247', own: '#F5F4EC', work: '#F7DC86', rule: 'rgba(255, 255, 255, .075)', margin: 'rgba(255, 255, 255, .26)', red: '#F5AE98', glow: '#EFA67C', edge: '#3B444A', shade: 'rgba(0, 0, 0, .4)' },
  },
};
