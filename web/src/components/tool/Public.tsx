import { useState } from 'react';
import type { ColumnSpec, Listed } from '../../worker/generated/peng_synth';

interface Props {
  spec: ColumnSpec;
  onChange: (spec: ColumnSpec) => void;
}

/**
 * A list anyone could know, such as provinces, can be kept in full. It starts from the real values, which aren't public
 * just because they're in the file, so nothing counts until the person has looked and agreed.
 */
export function PublicValues({ spec, onChange, valuesOf }: Props & { valuesOf: (column: string) => Promise<Listed | null> }) {
  const [draft, setDraft] = useState<string | null>(null);
  const [rare, setRare] = useState<string[]>([]);
  const [tooMany, setTooMany] = useState(false);
  const agreed = spec.publicValues;
  const listed = lines(draft ?? '');
  const doubtful = rare.filter((v) => listed.includes(v));

  async function start() {
    const found = await valuesOf(spec.name);
    if (!found) return setTooMany(true);
    setRare(found.rare);
    setDraft((agreed ?? found.values).join('\n'));
  }
  function agree() {
    onChange({ ...spec, publicValues: listed.length ? listed : null });
    setDraft(null);
  }

  if (draft !== null) {
    return (
      <div className="public">
        <label>
          Public values, one on each line
          <textarea className="control" rows={5} value={draft} onChange={(e) => setDraft(e.target.value)} />
        </label>
        <p className="hint">These come from your file. Remove anything that isn’t common knowledge, because all of them can appear in the new one.</p>
        {doubtful.length > 0 && (
          <p className="hint hint--warning">
            Only a few rows have {some(doubtful)}. Making {doubtful.length === 1 ? 'it' : 'them'} public could point at someone.
          </p>
        )}
        <div className="public__choices">
          <button type="button" className="btn btn--secondary" onClick={agree}>Make these public</button>
          <button type="button" className="link" onClick={() => setDraft(null)}>Cancel</button>
        </div>
      </div>
    );
  }
  if (agreed) {
    return (
      <div className="public">
        <p className="hint">{agreed.length} {agreed.length === 1 ? 'value is' : 'values are'} public.</p>
        <div className="public__choices">
          <button type="button" className="link" onClick={start}>Change the list</button>
          <button type="button" className="link" onClick={() => onChange({ ...spec, publicValues: null })}>Hide rare values again</button>
        </div>
      </div>
    );
  }
  return tooMany ? (
    <p className="hint">This column has too many different values to list.</p>
  ) : (
    <button type="button" className="link" onClick={start}>Set public values</button>
  );
}

const lines = (text: string) => text.split('\n').map((v) => v.trim()).filter(Boolean);

/** The first few, so that a long list doesn't fill the page. */
const some = (values: string[]) =>
  values.length > 5 ? `${values.slice(0, 5).join(', ')} and ${values.length - 5} more` : new Intl.ListFormat('en').format(values);

const DAY = 86_400_000;

/** Limits anyone could guess, such as 0 to 120 for an age. Saves the engine from spending privacy on finding them. */
export function PublicRange({ spec, onChange }: Props) {
  const isDate = spec.role === 'date';
  const show = (n: number) => (isDate ? new Date(n * DAY).toISOString().slice(0, 10) : String(n));
  const [open, setOpen] = useState(!!spec.range);
  const [ends, setEnds] = useState<[string, string]>(spec.range ? [show(spec.range[0]), show(spec.range[1])] : ['', '']);
  const read = (text: string) => (text.trim() === '' ? NaN : isDate ? Date.parse(text) / DAY : Number(text));
  const backwards = read(ends[0]) >= read(ends[1]);

  const save = (next: [string, string]) => {
    setEnds(next);
    const [lo, hi] = next.map(read) as [number, number];
    onChange({ ...spec, range: lo < hi ? [lo, hi] : null });
  };
  if (!open) return <button type="button" className="link" onClick={() => setOpen(true)}>Set a public range</button>;
  const type = isDate ? 'date' : 'number';
  return (
    <div className="public">
      <div className="fields">
        <label>
          Lowest
          <input className="control" type={type} step="any" value={ends[0]} onChange={(e) => save([e.target.value, ends[1]])} />
        </label>
        <label>
          Highest
          <input className="control" type={type} step="any" value={ends[1]} aria-invalid={backwards || undefined} onChange={(e) => save([ends[0], e.target.value])} />
        </label>
      </div>
      <p className="hint">
        {backwards ? 'The highest has to be above the lowest.' : 'Use limits anyone could guess, like 0 to 120 for an age. Not the real extremes in your file.'}
      </p>
      <button
        type="button"
        className="link"
        onClick={() => {
          save(['', '']);
          setOpen(false);
        }}
      >
        Find the range privately instead
      </button>
    </div>
  );
}
