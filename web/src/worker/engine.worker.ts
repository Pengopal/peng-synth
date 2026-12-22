import { initSync, version } from './generated/peng_synth.js';
import { wasmBytes } from './generated/wasm-bytes';

initSync({ module: wasmBytes() });
postMessage(version());
