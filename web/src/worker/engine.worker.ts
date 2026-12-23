import { initSync, levelFor, publish, Session, totalAfter } from './generated/peng_synth.js';
import { wasmBytes } from './generated/wasm-bytes';
import type { Ask, Reply, Requests, Task } from './protocol';

initSync({ module: wasmBytes() });
let session: Session | undefined;

const tasks: { [T in Task]: (ask: Requests[T]['ask'], id: number) => Requests[T]['answer'] | Promise<Requests[T]['answer']> } = {
  async load({ source, named }) {
    session?.free();
    session = undefined;
    session = source === 'sample' ? Session.sample() : Session.open(new Uint8Array(await source.arrayBuffer()), source.name, named);
    return session.overview();
  },
  values: (column) => open().values(column) ?? null,
  levels: ({ plan, epsilons }) => epsilons.map((e) => levelFor(plan, e)),
  publish: ({ count, epsilon, times }) => publish(count, epsilon, times),
  run({ plan, epsilon, rows, earlier }, id) {
    const run = open().run(plan, epsilon, rows, (stage: never, done: number) => reply({ id, stage, done }));
    const summary = run.summary();
    return { summary, csv: run.into_csv() as Uint8Array<ArrayBuffer>, total: totalAfter([...earlier, epsilon]) };
  },
};

function open(): Session {
  if (!session) throw new Error('no-file');
  return session;
}

function reply(message: Reply, transfer: Transferable[] = []) {
  postMessage(message, { transfer });
}

async function answer({ id, task, ask }: Ask) {
  try {
    const answer = await tasks[task](ask as never, id);
    reply({ id, answer }, answer && 'csv' in answer ? [answer.csv.buffer] : []);
  } catch (e) {
    // A trap leaves the engine unusable. Running out of memory on a huge file ends up here too.
    const crashed = e instanceof WebAssembly.RuntimeError || e instanceof RangeError;
    reply({ id, error: crashed ? 'crashed' : e instanceof Error ? e.message : String(e) });
  }
}

// One at a time, in order. Reading a file takes a moment, and whatever comes next needs it open.
let queue = Promise.resolve();
onmessage = ({ data }: MessageEvent<Ask>) => {
  queue = queue.then(() => answer(data));
};
