import { Hospital, Upload } from 'lucide-react';
import { useRef, useState } from 'react';
import { explain } from '../../content/tool';
import type { Source } from '../../worker/client';
import { Note } from './Note';
// Part of the script, so that coming back to this screen never has to fetch it. The network may be off by then.
import spreadsheet from './spreadsheet.webp?inline';

export function AddData({ opening, error, onOpen }: { opening: string | null; error: string | null; onOpen: (s: Source) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [over, setOver] = useState(false);
  return (
    <section className="add-data">
      <div>
        <h1 tabIndex={-1}>Add your data</h1>
        <p className="lead">Choose a CSV. Next, review the columns and set a privacy level.</p>
        {error && <Note kind="error">{explain(error)}</Note>}
        <div
          className="sheet"
          data-over={over || undefined}
          onDragEnter={() => setOver(true)}
          onDragOver={() => setOver(true)}
          onDragLeave={(e) => !e.currentTarget.contains(e.relatedTarget as Node) && setOver(false)}
          onDrop={() => setOver(false)}
        >
          <img className="spreadsheet" src={spreadsheet} width="544" height="544" alt="" />
          <div className="sheet__drop" aria-live="polite">
            {opening ? (
              <p className="sheet__title">Reading {opening}…</p>
            ) : (
              <>
                <Upload aria-hidden size={34} />
                <p className="sheet__title">{over ? 'Drop it here' : 'Drop a CSV here'}</p>
                <button type="button" className="btn btn--primary" onClick={() => input.current?.click()}>Choose a file</button>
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
        <p className="hint">Using Excel? Save your spreadsheet as CSV UTF-8 first.</p>
      </div>
      <aside className="sample">
        <h2>Sample data</h2>
        <p>Explore the app with fictional clinic visits.</p>
        <div className="sample__file">
          <Hospital aria-hidden size={32} />
          <div><strong>clinic_visits.csv</strong><p className="hint">20,000 rows · 8 columns</p></div>
        </div>
        <p>See how the app replaces patient names and models visit dates, diagnoses and costs.</p>
        <button type="button" className="btn btn--secondary" disabled={!!opening} onClick={() => onOpen('sample')}>Use sample data</button>
      </aside>
    </section>
  );
}
