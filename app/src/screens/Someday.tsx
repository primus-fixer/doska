import { useDeskContext } from '../desk';
import { linesOf, usePage } from '../book';
import { plural } from '../dates';
import { Rows } from '../page/Rows';

/** «Когда-нибудь»: дела без даты. У каждого — выбор дня. */
export default function SomedayScreen() {
  const { wide } = useDeskContext();
  const page = usePage(null);
  const n = linesOf(page).length;
  return (
    <div className="page">
      <section className="leaf">
        <header className="datehead plainhead">
          <h1 className="date range num">Когда-нибудь</h1>
          {wide && n > 0 && (
            <p className="sum">
              {n} {plural(n, 'строка', 'строки', 'строк')}
            </p>
          )}
        </header>
        <div className="leaf-scroll">
          <Rows day={null} area="list" />
        </div>
      </section>
    </div>
  );
}
