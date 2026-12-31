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
/** Peça que só abre de dentro de uma tela não baixa de novo o que ela já trouxe, nem o que trouxe quem a abriu. */
function antesDe(chave, caminho = []) {
  const donas = Object.keys(m).filter((k) => m[k].dynamicImports?.includes(chave) && !caminho.includes(k));
  if (!donas.length) return base;
  return donas.map((k) => (k === entrada ? casa : junto(k)).union(antesDe(k, [...caminho, chave]))).reduce((a, b) => a.intersection(b));
}
const soma = (fs) => [...fs].reduce((t, f) => t + pesa(f), 0);
const kb = (n) => `${(n / KB).toFixed(1).padStart(6)} KB`;
let ruim = false;
function linha(nome, peso, teto) {
  const passou = teto && peso > teto;
  ruim ||= Boolean(passou);
  console.log(`${passou ? 'PASSOU' : 'ok    '} ${kb(peso)}${teto ? ` de ${kb(teto)}` : ''}  ${nome}`);
}

const entrada = 'index.html';
const base = junto(entrada);
// Nenhuma tela abre antes do menu: ele vem logo depois da porta, com o seu próprio teto.
const casa = junto('src/Moldura.svelte', new Set(base));
const html = pesa('index.html') + pesa('tela.js') + pesa('chega.js');
const primeira = junto('src/telas/Entrar.svelte', new Set(base));
linha('primeira tela (entrar)', html + soma(primeira), PRIMEIRA);
linha('src/Moldura.svelte', soma([...casa].filter((f) => !base.has(f))), CADA);
for (const chave of Object.keys(m).filter((k) => m[k].isDynamicEntry && !['src/telas/Entrar.svelte', 'src/Moldura.svelte'].includes(k))) {
  const jaVeio = antesDe(chave);
  const novos = [...junto(chave, new Set())].filter((f) => !base.has(f) && !jaVeio.has(f));
  linha(chave, soma(novos), CADA);
}
linha('celular do paciente, inteiro', pesa('p/index.html') + soma(junto('p/index.html')), CADA);
linha('televisão da sala, inteira', pesa('tv/index.html') + soma(junto('tv/index.html')), CADA);
linha('plataforma, inteira', pesa('plataforma/index.html') + soma(junto('plataforma/index.html')), CADA);
linha('abertura, inteira', pesa('abrir/index.html') + soma(junto('abrir/index.html')), CADA);
// O site abre leve; as peças filmadas vêm depois, uma clínica de cada vez, no tamanho da tela.
// As páginas do site dividem o mesmo código, e o manifesto junta todas numa só: quem diz o que a inicial baixa é o HTML dela.
const vitrine = new Set([...readFileSync(`${dist}vitrine/index.html`, 'utf8').matchAll(/(?:src|href)="\/(pecas\/[^"]+\.(?:js|css))"/g)].map((x) => x[1]));
if (!vitrine.size) throw new Error('O HTML do site não aponta código nem estilo: o peso dele não foi medido.');
linha('vitrine, para abrir', pesa('vitrine/index.html') + soma(vitrine), 25 * KB);
linha('vitrine, a paisagem mais pesada em tela larga', Math.max(...Object.values(m).filter((e) => e.src?.startsWith('src/vitrine/fotos/') && e.src.endsWith('-2000.avif')).map((e) => pesa(e.file))), 380 * KB);
linha('vitrine, a foto de profissão mais pesada', Math.max(...Object.values(m).filter((e) => e.src?.startsWith('src/vitrine/oficios/')).map((e) => pesa(e.file))), 130 * KB);
linha('vitrine, a foto de guia mais pesada', Math.max(...Object.values(m).filter((e) => e.src?.startsWith('src/vitrine/guias/')).map((e) => pesa(e.file))), 60 * KB);
linha('vitrine, a paisagem de artigo mais pesada', Math.max(...Object.values(m).filter((e) => e.src?.startsWith('src/vitrine/artigos/')).map((e) => pesa(e.file))), 60 * KB);
for (const e of Object.values(m)) {
  if (e.file.endsWith('.woff2')) linha('fonte', pesa(e.file), FONTE);
  if (e.file.endsWith('.bin') && !e.src?.startsWith('src/vitrine/')) linha(`modelo ${e.src}`, pesa(e.file), e.src?.includes('pele') ? PELE : 0);
}
if (ruim) {
  console.error('Passou do orçamento de peso. Veja docs/OTIMIZACAO.md.');
  process.exit(1);
}
