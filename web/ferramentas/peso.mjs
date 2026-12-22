// Orçamento de docs/OTIMIZACAO.md: primeira tela até 70 KB comprimidos, cada tela depois até 45 KB.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const dist = fileURLToPath(new URL('../dist/', import.meta.url));
const KB = 1024;
const PRIMEIRA = 70 * KB;
const CADA = 45 * KB;
const FONTE = 40 * KB;
const PELE = 260 * KB;

const m = JSON.parse(readFileSync(`${dist}.vite/manifest.json`, 'utf8'));
const pesa = (f) => statSync(existsSync(`${dist}${f}.br`) ? `${dist}${f}.br` : dist + f).size;
/** Tudo que o navegador baixa de uma vez ao pedir esta entrada: ela, o que ela importa e os estilos. */
function junto(chave, vistos = new Set()) {
  const e = m[chave];
  if (!e || vistos.has(e.file)) return vistos;
  vistos.add(e.file);
  for (const c of e.css ?? []) vistos.add(c);
  for (const i of e.imports ?? []) junto(i, vistos);
  return vistos;
}
const soma = (fs) => [...fs].reduce((t, f) => t + pesa(f), 0);
const kb = (n) => `${(n / KB).toFixed(1).padStart(6)} KB`;
let ruim = false;
function linha(nome, peso, teto) {
  const passou = teto && peso > teto;
  ruim ||= Boolean(passou);
  console.log(`${passou ? 'PASSOU' : 'ok    '} ${kb(peso)}${teto ? ` de ${kb(teto)}` : ''}  ${nome}`);
}

const entrada = Object.keys(m).find((k) => m[k].isEntry);
const base = junto(entrada);
const html = pesa('index.html');
const primeira = junto('src/telas/Entrar.svelte', new Set(base));
linha('primeira tela (entrar)', html + soma(primeira), PRIMEIRA);
for (const chave of Object.keys(m).filter((k) => m[k].isDynamicEntry && k !== 'src/telas/Entrar.svelte')) {
  const novos = [...junto(chave, new Set())].filter((f) => !base.has(f));
  linha(chave, soma(novos), CADA);
}
for (const e of Object.values(m)) {
  if (e.file.endsWith('.woff2')) linha('fonte', pesa(e.file), FONTE);
  if (e.file.endsWith('.bin')) linha(`modelo ${e.src}`, pesa(e.file), e.src?.includes('pele') ? PELE : 0);
}
if (ruim) {
  console.error('Passou do orçamento de peso. Veja docs/OTIMIZACAO.md.');
  process.exit(1);
}
