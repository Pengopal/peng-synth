import { useEffect, useId, useRef, useState, type Dispatch } from 'react';
import { explain, levels, stages } from '../../content/tool';
import type { Level, Plan, Total } from '../../worker/generated/peng_synth';
import { Note } from './Note';
import { Segmented } from './Segmented';
import { rowsWanted, type Action, type State } from './state';

interface Props {
  state: State;
  plan: Plan;
  smallFile: boolean;
  /** How many versions were already made from this file, and what they add up to. */
  made: number;
  total: Total | undefined;
  levelsFor: (plan: Plan, epsilons: number[]) => Promise<Level[]>;
  dispatch: Dispatch<Action>;
  onGenerate: () => void;
  onStop: () => void;
}

/** Step 3. The one real decision, shown as what someone could still work out. */
export function PrivacyLevel({ state, plan, smallFile, made, total, levelsFor, dispatch, onGenerate, onStop }: Props) {
  const [details, setDetails] = useState<Level[]>([]);
  const [refused, setRefused] = useState(false);
  const count = useRef<HTMLInputElement>(null);
  const name = useId();
  const { busy, rows, level } = state;
  const running = busy?.task === 'running' ? busy : null;

  useEffect(() => {
    let current = true;
    // If the engine has stopped, Generate says so. Until then the choice still works without these numbers.
    levelsFor(plan, levels.map((l) => l.epsilon)).then((d) => current && setDetails(d), () => {});
    return () => {
      current = false;
    };
  }, [plan, levelsFor]);

  function start() {
    if (rowsWanted(rows).ok) return onGenerate();
    setRefused(true);
    count.current?.focus();
  }

  return (
    <section>
      <h1 tabIndex={-1}>Choose a privacy level</h1>
      <p className="lead">
        Stronger privacy adds more noise. More detail can preserve smaller groups.
      </p>
      <fieldset className="levels" disabled={!!running}>
        <legend className="visually-hidden">Privacy level</legend>
        {levels.map((l, i) => {
          const detail = details[i];
          const right = detail && Math.ceil(detail.worstCaseGuess * 100);
          return (
            <label key={l.id} className="level">
              <input type="radio" name={name} checked={level === l.id} onChange={() => dispatch({ type: 'level', level: l.id })} />
              <span className="level__name">
                <strong>{l.name}</strong>
                <span>{l.use}</span>
              </span>
              <span className="level__track" aria-hidden>
                <span style={{ width: `${right ?? 0}%` }} />
              </span>
              <span className="level__numbers">
                <span>Maximum correct guesses</span>
                <strong>{right ? `${right} in 100` : ' '}</strong>
                <span>{detail?.smallestGroup ? `Keeps groups of about ${Math.ceil(detail.smallestGroup)} rows or more` : ' '}</span>
              </span>
            </label>
          );
        })}
      </fieldset>
      <p className="hint levels__help">If someone knows every other row, how often can they guess whether one person was included? Lower is more private. Random guessing averages 50 in 100.</p>

      <fieldset className="question" disabled={!!running}>
        <legend>
          <h2>How many rows do you want?</h2>
        </legend>
        <Segmented
          label="How many rows do you want?"
          options={[{ value: 'same', label: 'About the same' }, { value: 'exact', label: 'An exact number' }]}
          value={rows.exact ? 'exact' : 'same'}
          onChange={(v) => {
            setRefused(false);
            dispatch({ type: 'rows', rows: { ...rows, exact: v === 'exact' } });
          }}
        />
        {rows.exact && (
          <div className="fields">
            <label>
              Number of rows
              <input
                ref={count}
                className="control"
                inputMode="numeric"
                autoComplete="off"
                value={rows.text}
                aria-invalid={refused || undefined}
                aria-describedby={`${name}-rows`}
                onChange={(e) => {
                  setRefused(false);
                  dispatch({ type: 'rows', rows: { exact: true, text: e.target.value } });
                }}
              />
              <span id={`${name}-rows`} className={refused ? 'hint hint--error' : 'hint'} aria-live="polite">
                {refused ? 'Enter a number from 1 to 500,000.' : 'More rows don’t add more detail.'}
              </span>
            </label>
          </div>
        )}
      </fieldset>

      {smallFile && (
        <Note kind="warning">
          This file has fewer than 1,000 rows. The noise that hides each person will also hide most patterns, so expect a rough result.
        </Note>
      )}
      {made > 0 && total && (
        <Note kind="warning">
          You’ve already made {made} {made === 1 ? 'version' : 'versions'} from this file, for a total of ε {round(total.epsilon)}. Each new
          one adds to what they reveal together. Sharing just one is safer, unless you pick it by comparing them.
        </Note>
      )}
      {state.error && <Note kind="error">{explain(state.error)}</Note>}

      <div className="bar">
        {running ? (
          <div className="running">
            <p aria-live="polite">{stages[running.stage]}…</p>
            <div
              className="running__track"
              role="progressbar"
              aria-label="Making your file"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(running.done * 100)}
            >
              <span style={{ transform: `scaleX(${running.done})` }} />
            </div>
            <button type="button" className="btn btn--secondary" onClick={onStop}>Stop</button>
          </div>
        ) : (
          <button type="button" className="btn btn--primary" onClick={start}>Generate</button>
        )}
      </div>
    </section>
  );
}

/** 4.32515 as 4.33. Rounded up, so that it never sounds more private than it is. */
export const round = (epsilon: number) => String(Math.ceil(epsilon * 100 - 1e-6) / 100);
