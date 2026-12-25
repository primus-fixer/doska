import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
// Общий вид приложений на kit: шрифты, стили, своя полоса окна; свои стили — после общих.
import '@primus-fixer/kit/ui/fonts';
import '@primus-fixer/kit/ui/styles.css';
// Почерк: Caveat, на выбор Bad Script и Marck Script — в приложении, из сети не загружаются.
import '@fontsource/caveat/500.css';
import '@fontsource/caveat/700.css';
import '@fontsource/bad-script/400.css';
import '@fontsource/marck-script/400.css';
import './styles.css';
import './looks/looks.css';
import './quick/quick.css';
import { TitleBar, customTitleBar } from '@primus-fixer/kit/ui';
import App from './App';
import Quick from './quick/Quick';

// Окошко быстрого ввода — та же страница с другим экраном (src-tauri/src/quick.rs).
const quick = location.hash === '#quick';
document.documentElement.classList.toggle('is-quick', quick);
// Своя полоса окна — сразу, чтобы раскладка не прыгала.
if (customTitleBar && !quick) document.documentElement.classList.add('own-titlebar');

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {quick ? (
      <Quick />
    ) : (
      <>
        <TitleBar />
        <App />
      </>
    )}
  </StrictMode>,
);
