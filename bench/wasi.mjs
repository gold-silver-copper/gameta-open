import { WASI } from 'node:wasi'; import { readFileSync } from 'node:fs';
const w = new WASI({ version: 'preview1', args: [], env: {} });
const m = await WebAssembly.compile(readFileSync(process.argv[2]));
w.start(await WebAssembly.instantiate(m, w.getImportObject()));
