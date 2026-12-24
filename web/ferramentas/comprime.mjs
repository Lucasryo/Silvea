// Deixa .br e .gz prontos ao lado de cada arquivo: o servidor só entrega, não comprime na hora.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

const pasta = fileURLToPath(new URL('../dist/', import.meta.url));
for (const nome of readdirSync(pasta, { recursive: true })) {
  if (!/\.(js|css|html|svg|json|bin|txt)$/.test(nome)) continue;
  const b = readFileSync(pasta + nome);
  // Os quadros do site já chegam comprimidos, um por um.
  if (b.length < 200 || b.subarray(0, 4).toString() === 'SQ01') continue;
  const texto = !nome.endsWith('.bin');
  const br = brotliCompressSync(b, {
    params: {
      [constants.BROTLI_PARAM_QUALITY]: 11,
      [constants.BROTLI_PARAM_LGWIN]: 24,
      [constants.BROTLI_PARAM_SIZE_HINT]: b.length,
      [constants.BROTLI_PARAM_MODE]: texto ? constants.BROTLI_MODE_TEXT : constants.BROTLI_MODE_GENERIC,
    },
  });
  writeFileSync(`${pasta}${nome}.br`, br);
  writeFileSync(`${pasta}${nome}.gz`, gzipSync(b, { level: 9 }));
}
