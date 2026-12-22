import { useRef, useState } from 'react';
import { explain } from '../../content/tool';
import type { Source } from '../../worker/client';
import { Note } from './Note';

const COLUMNS = 'ABCDEFGH'.split('');
const ROWS = 9;

/** Step 1. An empty spreadsheet, waiting for its data. */
export function AddData({ opening, error, onOpen }: { opening: string | null; error: string | null; onOpen: (s: Source) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [over, setOver] = useState(false);
  return (
    <section>
      <h1 tabIndex={-1}>Add your data</h1>
      <p className="lead">Start with a CSV of real people. You’ll get back a file of invented ones that shows the same patterns.</p>
      {error && <Note kind="error">{explain(error)}</Note>}
      <div
        className="sheet"
        data-over={over || undefined}
        onDragEnter={() => setOver(true)}
        onDragOver={() => setOver(true)}
        onDragLeave={(e) => !e.currentTarget.contains(e.relatedTarget as Node) && setOver(false)}
        onDrop={() => setOver(false)}
      >
        <div className="sheet__cells" aria-hidden>
          <span className="sheet__head" />
          {COLUMNS.map((c) => <span key={c} className="sheet__head">{c}</span>)}
          {Array.from({ length: ROWS }, (_, r) => [
            <span key={r} className="sheet__head">{r + 1}</span>,
            ...COLUMNS.map((c) => <span key={`${r}${c}`} />),
          ])}
        </div>
        <div className="sheet__drop" aria-live="polite">
          {opening ? (
            <p className="sheet__title">Reading {opening}…</p>
          ) : (
            <>
              <p className="sheet__title">{over ? 'Drop it here' : 'Drop a CSV here'}</p>
              <div className="sheet__actions">
                <button type="button" className="btn btn--primary" onClick={() => input.current?.click()}>Choose a file</button>
                <button type="button" className="btn btn--secondary" onClick={() => onOpen('sample')}>Use sample data</button>
              </div>
              <p className="hint">Up to 100 MB, 500,000 rows and 50 columns.</p>
            </>
          )}
          <input
            ref={input}
            type="file"
            accept=".csv,.tsv,.txt,text/csv"
            hidden
            onChange={(e) => {
              const file = e.target.files?.[0];
              // Cleared so that choosing the same file again still counts as a choice.
              e.target.value = '';
              if (file) onOpen(file);
            }}
          />
        </div>
      </div>
      <p className="hint">The sample is 20,000 visits to a clinic that doesn’t exist. Excel file? Save it as “CSV UTF-8” first.</p>
    </section>
  );
}
