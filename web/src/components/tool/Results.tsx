import { Download } from 'lucide-react';
import { advice, ratings } from '../../content/tool';
import type { Summary } from '../../worker/generated/peng_synth';
import type { Result } from '../../worker/protocol';
import { Chart } from './Chart';
import { Note } from './Note';
import { round } from './PrivacyLevel';

interface Props {
  result: Result;
  fileName: string;
  made: number;
  onAgain: () => void;
  onNewFile: () => void;
}

/** Step 4. The invented table, what was promised, and how good each column should be. */
export function Results({ result, fileName, made, onAgain, onNewFile }: Props) {
  const { summary, csv, total } = result;
  const { certificate, preview, names, rows } = summary;
  const stem = fileName.replace(/\.[^.]*$/, '');
  return (
    <section>
      <h1 tabIndex={-1}>Your synthetic file is ready</h1>
      <p className="lead">{rows.toLocaleString('en')} synthetic rows across {names.length} {names.length === 1 ? 'column' : 'columns'}.</p>
      {summary.quality.blank.length > 0 && (
        <Note kind="warning">
          {all(summary.quality.blank)} {summary.quality.blank.length === 1 ? 'is' : 'are'} empty. There were too few rows to find the
          range without giving someone away. If you know limits anyone could guess, set a public range under Columns and generate again.
        </Note>
      )}
      <div className="result">
        <aside className="result__side">
          <div className="result__actions">
            <button type="button" className="btn btn--primary" onClick={() => save(csv, `${stem}-synthetic.csv`, 'text/csv')}>
              <Download aria-hidden strokeWidth={1.75} /> Download CSV
            </button>
            <button
              type="button"
              className="btn btn--secondary"
              onClick={() => save(summary.dataSheet, `${stem}-data-sheet.html`, 'text/html')}
            >
              Download data sheet
            </button>
          </div>
          <p className="hint">The data sheet explains how the CSV was generated and which privacy settings you used.</p>
          <h2>Privacy summary</h2>
          <p>
            Someone who knows every other row, and guesses whether one person was in your file, is right at most{' '}
            <strong>{Math.ceil(certificate.worstCaseGuess * 100)} times in 100</strong>. A coin flip gets 50.
          </p>
          <p>
            {certificate.rowsPerPerson === 1
              ? 'This counts one row as one person.'
              : `This covers up to ${certificate.rowsPerPerson} rows for each person.`}{' '}
            Column names and anything you marked as public aren’t protected.
          </p>
          <p className="result__epsilon">ε {certificate.epsilon}, δ {certificate.delta.toFixed(6)}</p>
          {made > 1 && <p>Together, your {made} versions of this file come to ε {round(total.epsilon)}.</p>}
          <div className="result__next">
            <button type="button" className="link" onClick={onAgain}>Make another version</button>
            <button type="button" className="link" onClick={onNewFile}>Start with another file</button>
          </div>
        </aside>
        <div className="result__main">
          <h2 className="preview__title">CSV preview</h2>
          <div className="preview">
            {/* Focusable, because a table wider than the screen has to scroll by keyboard too. */}
            <div className="preview__scroll" tabIndex={0} role="region" aria-label="Preview of the invented rows">
              <table>
                <thead>
                  <tr>{names.map((n) => <th key={n} scope="col">{n}</th>)}</tr>
                </thead>
                <tbody>
                  {preview.map((row, i) => (
                    <tr key={i}>{row.map((v, j) => <td key={j}>{v}</td>)}</tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
          {rows > preview.length && <p className="hint">The first {preview.length} rows. The rest are in the CSV.</p>}
          <Quality summary={summary} />
        </div>
      </div>
    </section>
  );
}

/** How good each column should be. Worked out from the noise alone: checking against the real file would reveal it. */
function Quality({ summary: { quality, charts, rows } }: { summary: Summary }) {
  return (
    <>
      <h2 className="result__heading">Estimated accuracy by column</h2>
      <p className="hint">
        These estimates use the noise added during generation. Comparing the output directly with your file could reveal private information.
      </p>
      {quality.advice.length > 0 && (
        <div className="advice">
          <p>Some columns came out rough. To improve them:</p>
          <ul>{quality.advice.map((a) => <li key={a}>{advice[a]}</li>)}</ul>
        </div>
      )}
      <ul className="spreads" role="list">
        {charts.map((chart) => {
          const q = quality.columns.find((c) => c.name === chart.column);
          const linked = quality.links.flatMap((l) => (l.a === chart.column ? [l.b] : l.b === chart.column ? [l.a] : []));
          return (
            <li key={chart.column} className="spread">
              <div>
                <h3 className="column__name">{chart.column}</h3>
                {q && !quality.blank.includes(q.name) && (
                  <p className={`rating rating--${q.rating}`}>
                    <strong>{ratings[q.rating]}</strong>, about {off(q.expectedError)}% off
                  </p>
                )}
                {linked.length > 0 && <p className="spread__links">Linked with {list(linked)}</p>}
                {quality.merged.includes(chart.column) && <p className="spread__links">Rare values became “Other”</p>}
              </div>
              <Chart data={chart} total={rows} />
            </li>
          );
        })}
      </ul>
    </>
  );
}

const off = (error: number) => (error < 0.1 ? (error * 100).toFixed(1) : Math.round(error * 100));
const all = (names: string[]) => new Intl.ListFormat('en').format(names);
/** Names the first few and counts the rest, because a wide file can link a column with a dozen others. */
const list = (names: string[]) =>
  all(names.length > 4 ? [...names.slice(0, 3), `${names.length - 3} more`] : names);

function save(content: BlobPart, name: string, type: string) {
  const url = URL.createObjectURL(new Blob([content], { type }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  // Some browsers start the download a moment later, so leave the address working until then.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
