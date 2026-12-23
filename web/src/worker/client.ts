import type { Overview, Plan, Stage } from './generated/peng_synth';
import type { Ask, Reply, Requests, Result, Task } from './protocol';

export type Source = File | 'sample';

/** Thrown when a task was cut short on purpose. The page has already moved on, so there is nothing to report. */
export class Stopped extends Error {}

/** The engine, running in its own worker so that the page stays responsive. */
export class Engine {
  #worker: Worker | undefined;
  #source: { source: Source; named: boolean } | undefined;
  /** Whether a file has been opened in this worker. */
  #used = false;
  #waiting = new Map<number, { resolve(answer: never): void; reject(why: Error): void; onProgress?: OnProgress }>();
  #next = 0;

  /** Gets a worker ready before there is a file, so that the network can be switched off from here on. */
  start() {
    if (!this.#worker) this.#start();
  }

  /** Opens a file in a fresh worker. Anything still running on an earlier file is stopped. */
  load(source: Source, named = true): Promise<Overview> {
    if (this.#used) this.#end(new Stopped());
    this.#source = { source, named };
    this.start();
    this.#used = true;
    return this.#ask('load', this.#source);
  }

  /** One count with noise added, several times over. This needs no file. */
  publish(count: number, epsilon: number, times: number) {
    this.start();
    return this.#ask('publish', { count, epsilon, times });
  }

  #start() {
    this.#worker = new Worker(new URL('./engine.worker.ts', import.meta.url), { type: 'module' });
    this.#worker.onmessage = (e: MessageEvent<Reply>) => this.#receive(e.data);
    this.#worker.onerror = (e) => {
      e.preventDefault();
      // A script that throws gives a message. One that never arrived doesn't.
      this.#end(new Error(e instanceof ErrorEvent ? 'crashed' : 'no-engine'));
    };
  }

  values = (column: string) => this.#ask('values', column);
  levels = (plan: Plan, epsilons: number[]) => this.#ask('levels', { plan, epsilons });
  run = (ask: Requests['run']['ask'], onProgress: OnProgress): Promise<Result> => this.#ask('run', ask, onProgress);

  /** Stops the current run at once, then opens the same file again so that another can start. */
  async stop(): Promise<void> {
    if (this.#source) await this.load(this.#source.source, this.#source.named);
  }

  close() {
    this.#end(new Stopped());
  }

  #ask<T extends Task>(task: T, ask: Requests[T]['ask'], onProgress?: OnProgress): Promise<Requests[T]['answer']> {
    return new Promise((resolve, reject) => {
      if (!this.#worker) return reject(new Error('crashed'));
      const id = this.#next++;
      this.#waiting.set(id, { resolve, reject, onProgress });
      this.#worker.postMessage({ id, task, ask } as Ask);
    });
  }

  #receive(reply: Reply) {
    const waiting = this.#waiting.get(reply.id);
    if (!waiting) return;
    if ('stage' in reply) return waiting.onProgress?.(reply.stage, reply.done);
    this.#waiting.delete(reply.id);
    if ('error' in reply) waiting.reject(new Error(reply.error));
    else waiting.resolve(reply.answer as never);
  }

  #end(why: Error) {
    this.#worker?.terminate();
    this.#worker = undefined;
    this.#used = false;
    const waiting = [...this.#waiting.values()];
    this.#waiting.clear();
    waiting.forEach((w) => w.reject(why));
  }
}

type OnProgress = (stage: Stage, done: number) => void;
