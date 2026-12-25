import { useEffect, useMemo, useReducer, useRef } from 'react';
import { levels } from '../../content/tool';
import { Engine, Stopped, type Source } from '../../worker/client';
import { AddData } from './AddData';
import { Columns } from './Columns';
import { PrivacyLevel } from './PrivacyLevel';
import { Results } from './Results';
import { Steps } from './Steps';
import { initial, reduce, rowsWanted } from './state';
import './tool.css';

export default function Tool() {
  const [state, dispatch] = useReducer(reduce, initial);
  const engine = useMemo(() => new Engine(), []);
  const page = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // Load the results typography while online, including the privacy symbols.
    void document.fonts.load('400 1rem "JetBrains Mono"', '0εδ').catch(() => {});
    engine.start();
    return () => engine.close();
  }, [engine]);

  // A new step replaces the whole page, so start reading it from its heading.
  const lastStep = useRef(state.step);
  useEffect(() => {
    if (lastStep.current === state.step) return;
    lastStep.current = state.step;
    window.scrollTo({ top: 0 });
    page.current?.querySelector('h1')?.focus({ preventScroll: true });
  }, [state.step]);

  const report = (e: unknown) => {
    if (!(e instanceof Stopped)) dispatch({ type: 'failed', error: e instanceof Error ? e.message : String(e) });
  };

  const source = useRef<Source>('sample');
  async function open(from: Source, named = true) {
    source.current = from;
    const [name, key] =
      from === 'sample' ? ['the sample', 'sample'] : [from.name, `${from.name}/${from.size}/${from.lastModified}`];
    dispatch({ type: 'opening', name });
    try {
      dispatch({ type: 'opened', key, overview: await engine.load(from, named) });
    } catch (e) {
      report(e);
    }
  }

  async function generate() {
    const wanted = rowsWanted(state.rows);
    const level = levels.find((l) => l.id === state.level);
    if (!state.plan || !state.file || !level || !wanted.ok) return;
    dispatch({ type: 'running' });
    try {
      const ask = { plan: state.plan, epsilon: level.epsilon, rows: wanted.rows, earlier: state.runs[state.file.key] ?? [] };
      const result = await engine.run(ask, (stage, done) => dispatch({ type: 'progress', stage, done }));
      dispatch({ type: 'finished', epsilon: level.epsilon, result });
    } catch (e) {
      report(e);
    }
  }

  function stop() {
    dispatch({ type: 'stopped' });
    engine.stop().catch(report);
  }

  // A file dropped anywhere is opened here. Otherwise the browser would leave the page to show it.
  const openLatest = useRef(open);
  openLatest.current = open;
  // The landing page links here with #sample. Clear it, so that a reload starts with an empty page.
  useEffect(() => {
    if (location.hash !== '#sample') return;
    history.replaceState(null, '', location.pathname);
    void openLatest.current('sample');
  }, []);
  useEffect(() => {
    const over = (e: DragEvent) => e.preventDefault();
    const drop = (e: DragEvent) => {
      e.preventDefault();
      const file = e.dataTransfer?.files[0];
      if (file) void openLatest.current(file);
    };
    window.addEventListener('dragover', over);
    window.addEventListener('drop', drop);
    return () => {
      window.removeEventListener('dragover', over);
      window.removeEventListener('drop', drop);
    };
  }, []);

  const { step, file, plan, result, busy } = state;
  const total = file ? state.totals[file.key] : undefined;
  const made = file ? (state.runs[file.key]?.length ?? 0) : 0;
  return (
    <div className="tool" ref={page}>
      <Steps state={state} onGo={(to) => dispatch({ type: 'go', step: to })} />
      {step === 'file' && <AddData opening={busy?.task === 'opening' ? busy.name : null} error={state.error} onOpen={open} />}
      {step === 'columns' && file && plan && (
        <Columns
          key={file.key}
          overview={file.overview}
          plan={plan}
          onColumn={(index, spec) => dispatch({ type: 'column', index, spec })}
          onNames={(named) => (named ? dispatch({ type: 'namesAreFine' }) : void open(source.current, false))}
          onPerson={(person) => dispatch({ type: 'person', person })}
          valuesOf={(column) =>
            engine.values(column).catch((e) => {
              report(e);
              return null;
            })
          }
          onDone={() => dispatch({ type: 'go', step: 'privacy' })}
        />
      )}
      {step === 'privacy' && file && plan && (
        <PrivacyLevel
          state={state}
          plan={plan}
          smallFile={file.overview.rows < 1000}
          made={made}
          total={total}
          levelsFor={engine.levels}
          dispatch={dispatch}
          onGenerate={generate}
          onStop={stop}
        />
      )}
      {step === 'result' && file && result && (
        <Results
          result={result}
          fileName={file.overview.fileName}
          made={made}
          onAgain={() => dispatch({ type: 'go', step: 'privacy' })}
          onNewFile={() => dispatch({ type: 'go', step: 'file' })}
        />
      )}
    </div>
  );
}
