import { steps } from '../../content/tool';
import type { State, Step } from './state';

/** Where you are, and the way back. The numbers matter here: the steps only work in this order. */
export function Steps({ state, onGo }: { state: State; onGo: (step: Step) => void }) {
  const running = state.busy?.task === 'running';
  const open = (step: Step) => (step === 'result' ? !!state.result : step === 'file' || !!state.plan) && !running;
  return (
    <nav className="steps" aria-label="Steps">
      <ol role="list">
        {(Object.keys(steps) as Step[]).map((step, i) => (
          <li key={step}>
            <button type="button" aria-current={state.step === step ? 'step' : undefined} disabled={!open(step)} onClick={() => onGo(step)}>
              <span className="steps__number">{i + 1}</span> {steps[step]}
            </button>
          </li>
        ))}
      </ol>
      {state.file && <p className="steps__file">{state.file.overview.fileName}</p>}
    </nav>
  );
}
