import { useEffect, useRef, useState } from 'react';
import { fakes, outcomes, roles } from '../../content/tool';
import type { ColumnSpec, FakeKind, Listed, Overview, Person, Plan, Role } from '../../worker/generated/peng_synth';
import { Note } from './Note';
import { PublicRange, PublicValues } from './Public';
import { Segmented } from './Segmented';

const USUAL_ROWS_PER_PERSON = 5;

interface Props {
  overview: Overview;
  plan: Plan;
  onColumn: (index: number, spec: ColumnSpec) => void;
  /** Whether the first row holds column names, once the person has said. */
  onNames: (named: boolean) => void;
  onPerson: (person: Person | null) => void;
  valuesOf: (column: string) => Promise<Listed | null>;
  onDone: () => void;
}

/** Step 2. One row for each column of the file, already filled in with the best guess. */
export function Columns({ overview, plan, onColumn, onNames, onPerson, valuesOf, onDone }: Props) {
  const [nothingKept, setNothingKept] = useState(false);
  const [unanswered, setUnanswered] = useState(false);
  const names = overview.namesLookLikeData;
  function finish() {
    if (names) setUnanswered(true);
    else if (plan.columns.every((c) => c.role === 'drop')) setNothingKept(true);
    else onDone();
  }
  const count = plan.columns.length;
  return (
    <section>
      <h1 tabIndex={-1}>Check the columns</h1>
      <p className="lead">
        We read {overview.rows.toLocaleString('en')} rows and {count} {count === 1 ? 'column' : 'columns'}. Review the detected types and choose how each column should appear in the new file.
      </p>
      {names && <FirstRow names={plan.columns.map((c) => c.name)} unanswered={unanswered} onNames={onNames} />}
      <div className="columns__head" aria-hidden>
        <span>Column</span>
        <span>Data type</span>
        <span>Synthetic output</span>
      </div>
      <ul className="columns" role="list">
        {plan.columns.map((spec, i) => (
          <Column
            key={spec.name}
            spec={spec}
            examples={overview.examples[i] ?? []}
            almostNumbers={overview.almostNumbers[i] ?? false}
            readings={overview.readings[i] ?? []}
            onChange={(next) => {
              setNothingKept(false);
              onColumn(i, next);
            }}
            valuesOf={valuesOf}
          />
        ))}
      </ul>
      <SamePerson plan={plan} guessed={overview.plan.person} gaps={overview.gaps} onPerson={onPerson} />
      {nothingKept && <Note kind="error">Keep at least one column.</Note>}
      <div className="bar">
        <button type="button" className="btn btn--primary" onClick={finish}>Choose privacy</button>
      </div>
    </section>
  );
}

/** Column names are never hidden, so a file without any would put its first person in every copy. */
function FirstRow({ names, unanswered, onNames }: { names: string[]; unanswered: boolean; onNames: Props['onNames'] }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (unanswered) box.current?.querySelector('button')?.focus();
  }, [unanswered]);
  const shown = names.slice(0, 4).join(', ');
  return (
    <div ref={box}>
      <Note kind={unanswered ? 'error' : 'warning'}>
        <strong>Is the first row somebody’s data?</strong>
        <p>
          We read it as column names: {shown}{names.length > 4 ? ' and so on' : ''}. Column names aren’t hidden, so if they’re a
          person’s details, everyone you share with would see them.
        </p>
        <p className="note__choices">
          <button type="button" className="btn btn--secondary" onClick={() => onNames(false)}>Yes, it’s data</button>
          <button type="button" className="btn btn--secondary" onClick={() => onNames(true)}>No, they’re column names</button>
        </p>
      </Note>
    </div>
  );
}

function Column({ spec, examples, almostNumbers, readings, onChange, valuesOf }: {
  spec: ColumnSpec;
  examples: string[];
  almostNumbers: boolean;
  readings: ColumnSpec[];
  onChange: (spec: ColumnSpec) => void;
  valuesOf: Props['valuesOf'];
}) {
  const pick = (role: Role) => {
    const reading = readings.find((r) => r.role === role);
    if (reading) onChange(reading);
  };
  return (
    <li className="column" data-dropped={spec.role === 'drop' || undefined}>
      <div className="column__what">
        <h2 className="column__name">{spec.name}</h2>
        <p className="column__examples">{examples.length ? examples.join(', ') : 'No values'}</p>
      </div>
      <select className="control" aria-label={`What ${spec.name} holds`} value={spec.role} onChange={(e) => pick(e.target.value as Role)}>
        {readings.map((r) => <option key={r.role} value={r.role}>{roles[r.role]}</option>)}
      </select>
      <div className="column__outcome">
        <p>{spec.publicValues ? 'Every value on your list stays, even rare ones.' : outcomes[spec.role]}</p>
        {spec.role === 'category' && almostNumbers && (
          <p className="hint">
            These look like numbers, but the symbols or commas stop us reading them, so most will become “Other”. To keep them, write
            them as plain numbers, like 52300 or 30.15, and add the file again.
          </p>
        )}
        {spec.role === 'identifier' && (
          <select
            className="control"
            aria-label={`What replaces ${spec.name}`}
            value={spec.fake ?? 'sequence'}
            onChange={(e) => onChange({ ...spec, fake: e.target.value as FakeKind })}
          >
            {Object.entries(fakes).map(([kind, label]) => <option key={kind} value={kind}>{label}</option>)}
          </select>
        )}
        {spec.role === 'category' && <PublicValues spec={spec} onChange={onChange} valuesOf={valuesOf} />}
        {(spec.role === 'number' || spec.role === 'date') && <PublicRange key={spec.role} spec={spec} onChange={onChange} />}
      </div>
    </li>
  );
}

/** The one question that covers everyone. A wrong "No" weakens the guarantee, so say so. */
function SamePerson({ plan, guessed, gaps, onPerson }: { plan: Plan; guessed: Person | null; gaps: number[]; onPerson: Props['onPerson'] }) {
  const { person, columns } = plan;
  const nameless = person ? (gaps[columns.findIndex((c) => c.name === person.column)] ?? 0) : 0;
  const start = guessed ?? {
    column: (columns.find((c) => c.role === 'identifier') ?? columns[0])?.name ?? '',
    maxRows: USUAL_ROWS_PER_PERSON,
  };
  return (
    <div className="question">
      <h2>Can the same person appear in more than one row?</h2>
      <p>
        {guessed ? (
          <>We assumed yes, because values in <code>{guessed.column}</code> repeat. </>
        ) : (
          'For example, one patient with several visits. '
        )}
        Choose Yes for repeated records so the privacy limit applies to the person across rows.
      </p>
      <Segmented
        label="Can the same person appear in more than one row?"
        options={[{ value: 'no', label: 'No' }, { value: 'yes', label: 'Yes' }]}
        value={person ? 'yes' : 'no'}
        onChange={(v) => onPerson(v === 'yes' ? start : null)}
      />
      {person && (
        <div className="fields">
          <label>
            Column that tells people apart
            <select className="control" value={person.column} onChange={(e) => onPerson({ ...person, column: e.target.value })}>
              {columns.map((c) => <option key={c.name}>{c.name}</option>)}
            </select>
          </label>
          <label>
            Most rows to use per person
            <input
              className="control"
              type="number"
              min={1}
              max={1000}
              value={person.maxRows}
              onChange={(e) => onPerson({ ...person, maxRows: Math.min(1000, Math.max(1, Math.trunc(e.target.valueAsNumber || 1))) })}
            />
            <span className="hint">Lower gives a sharper result. Extra rows are skipped at random.</span>
          </label>
        </div>
      )}
      {person && nameless > 0 && (
        <Note kind="warning">
          {nameless.toLocaleString('en')} {nameless === 1 ? 'row has' : 'rows have'} no {person.column}, so we can’t tell whose{' '}
          {nameless === 1 ? 'it is. It' : 'they are. They'}’ll be left out.
        </Note>
      )}
    </div>
  );
}
