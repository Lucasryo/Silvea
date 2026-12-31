// Deixa .br e .gz prontos ao lado de cada arquivo: o servidor só entrega, não comprime na hora.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { brotliCompress, constants, gzip } from 'node:zlib';

const [aperta, encolhe] = [promisify(brotliCompress), promisify(gzip)];
const pasta = fileURLToPath(new URL('../dist/', import.meta.url));
const fila = readdirSync(pasta, { recursive: true });
const um = async (nome) => {
  if (!/\.(js|css|html|svg|json|bin|txt)$/.test(nome)) return;
  const b = readFileSync(pasta + nome);
  // Os quadros do site já chegam comprimidos, um por um.
  if (b.length < 200 || b.subarray(0, 4).toString() === 'SQ02') return;
  const texto = !nome.endsWith('.bin');
  const br = await aperta(b, {
    params: {
      [constants.BROTLI_PARAM_QUALITY]: 11,
      [constants.BROTLI_PARAM_LGWIN]: 24,
      [constants.BROTLI_PARAM_SIZE_HINT]: b.length,
      [constants.BROTLI_PARAM_MODE]: texto ? constants.BROTLI_MODE_TEXT : constants.BROTLI_MODE_GENERIC,
    },
  });
  writeFileSync(`${pasta}${nome}.br`, br);
  writeFileSync(`${pasta}${nome}.gz`, await encolhe(b, { level: 9 }));
};
// Um arquivo por núcleo da máquina. De uma vez só, a memória subiria com centenas de páginas abertas.
await Promise.all(Array.from({ length: availableParallelism() }, async () => { while (fila.length) await um(fila.pop()); }));
