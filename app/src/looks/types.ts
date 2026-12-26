// Оформление — набор настроек, а не правка экранов: цвета, шрифт написанного, вид черты и знаков, «ручка в руке».
// Экраны не знают, какое оформление включено. Новое добавляется файлом рядом и строкой в index.ts.
import type { Tokens } from '@primus-fixer/kit/ui';

/** Знаки слева от строки — рисунки 28 × 28: в рукописных шрифтах галочек и стрелок нет. `box` — клетка привычки, `fill` —
 * чем она отмечена: у соседних клеток штрихи разные. Отмечена не вся — штрихов меньше, а с `level` клетка залита снизу. */
export type Marks = { ring: string; check: string; cross: string; arrow: string; dash: string; event: string; box: string; fill: string[]; level?: boolean };

/** Цвета одной темы: рамка приложения (переменные kit) и страница. Страница — те же имена плюс свои: линовка, поля,
 * край листа, чернила. В стилях они становятся `--page-…`. */
export type LookTheme = { ui: Tokens; page: Tokens };

export type Look = {
  name: string;
  /** Рукописный шрифт: размер и толщина. `null` — печатный, 15 пикселей. */
  hand: { size: number; weight: number } | null;
  marks: Marks;
  /** Черта: толщина и насколько она неровная. */
  stroke: { width: number; wave: number };
  /** Толщина линий у знаков. */
  mark: number;
  /** Чем пишут: ручки, мелки или обычный переключатель kit. */
  pens: 'pen' | 'chalk' | null;
  /** На странице всё написано от руки: и дата, и часы, и кнопки. */
  byHand?: boolean;
  /** Бумага на выбор: код → название. */
  papers?: Record<string, string>;
  /** Свои цвета; нет — цвета берутся из пяти расцветок kit. */
  light?: LookTheme;
  dark?: LookTheme;
};
