// Os nomes de remédio que a tela reconhece dentro de uma frase, para separar um remédio do outro.
//   node web/ferramentas/remedios.mjs        escreve web/src/receita/nomes.ts
// De onde vêm: `banco/catalogo/medicamentos.tsv` e `marcas.tsv` (registros da Anvisa, origem em MARCAS-ORIGEM.md) e as
// marcas que o servidor já conhece, em `servidor/crates/clinico/src`. Mudou lá, rode de novo: `nomes.test.ts` cobra.
// Das marcas do registro vêm só as que ficam na farmácia. As outras o servidor reconhece quando a receita nasce.
// Serve só para achar o nome na frase. Não diz dose, uso nem equivalência. Pede leitura de profissional de saúde.
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';

const le = (f) => readFileSync(new URL(`../../${f}`, import.meta.url), 'utf8');
const liso = (t) => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
/** Genéricos de uso corrente que o catálogo não traz. Nomes da Relação Nacional de Medicamentos Essenciais (Rename). Pede leitura de profissional. */
const TAMBEM = 'acido clavulanico,acido tranexamico,albendazol,benserazida,carbidopa,cefazolina,clavulanato,clavulanato de potassio,dexpantenol,escopolamina,fenobarbital,hidralazina,isossorbida,levodopa,litio,melatonina,metamizol,nitrofurantoina,penicilina,periciazina,permanganato de potassio,sais para reidratacao oral,soro fisiologico,sulfametoxazol,trimetoprima,vitamina a,vitamina b12,vitamina c,vitamina d3,vitamina e,complexo b'.split(',');
/** Dois nomes que são um comprimido só. */
const JUNTOS = ['amoxicilina+acido clavulanico', 'amoxicilina+clavulanato de potassio', 'sulfametoxazol+trimetoprima', 'levodopa+benserazida', 'levodopa+carbidopa', 'piperacilina+tazobactam', 'neomicina+bacitracina'];
const DE_TODO_DIA = ['assert', 'calman', 'concerta', 'dual', 'exodus', 'patz'];
/** O que a planta traz depois do nome, em latim ou entre parênteses, ninguém escreve na receita. */
const poda = (t) => t.replace(/\(.*$|\b(?:l|dc|mill|mart|ex|phil|forssk|spreng|aiton|roscoe)\b\.?.*$|\s-.*$|\sa$/g, '').trim();

/** As marcas de uma lista do servidor: o texto entre aspas de `const NOME: ... = &[ ... ];`. */
function daLista(rust, nome, item) {
  const corpo = new RegExp(`const ${nome}: [^=]+= &\\[([^]*?)\\n\\];`).exec(rust)?.[1];
  if (!corpo) throw new Error(`Não achei a lista ${nome} no servidor: o nome dela mudou.`);
  return [...corpo.replace(/\/\/.*$/gm, '').matchAll(item)].map((m) => m[1]);
}

export function nomes() {
  const um = new Set(TAMBEM), dois = new Set(JUNTOS), so = new Set();
  for (const l of le('banco/catalogo/medicamentos.tsv').trim().split('\n')) {
    const base = liso(l.split('\t')[0]).split(/,|\s+\d/)[0].trim();
    const partes = base.split(/ com | \+ | e /).map(poda).filter((x) => x.length > 2);
    for (const p of partes) um.add(p);
    if (partes.length > 1) dois.add(partes.join('+'));
    else if (partes[0]) so.add(partes[0]);
  }
  for (const m of daLista(le('servidor/crates/clinico/src/avisos.rs'), 'APELIDOS', /\("([^"]+)", ?&/g)) um.add(liso(m));
  for (const m of daLista(le('servidor/crates/clinico/src/cuidado.rs'), 'TAMBEM', /"([^"]+)"/g)) um.add(liso(m));
  for (const l of le('banco/catalogo/marcas.tsv').split('\n')) {
    const [marca, , tipo] = l.split('\t');
    if (tipo && tipo !== 'simples' && /^[a-z]{5,}$/.test(marca)) um.add(marca);
  }
  // Também são palavra de todo dia: "constante", "visual". Estas só valem com o tamanho escrito.
  for (const m of [...daLista(le('servidor/crates/clinico/src/marcas.rs'), 'DE_TODO_DIA', /"([^"]+)"/g), ...DE_TODO_DIA]) um.delete(m);
  const ordem = (s) => [...s].filter((x) => /^[a-z][a-z0-9 +-]*$/.test(x)).sort();
  return { um: ordem(um), dois: ordem(dois), nunca: ordem(new Set([...dois].flatMap((x) => x.split('+')).filter((x) => !so.has(x)))) };
}
export function arquivo() {
  const n = nomes();
  const texto = (v) => `'${v.join(',')}'`;
  return `// Escrito por web/ferramentas/remedios.mjs, que diz de onde cada nome vem. Não mexa aqui. Pede leitura de profissional de saúde.
/** Os nomes, sem acento. */
export const UM = ${texto(n.um)};
/** Dois nomes que são um remédio só. */
export const DOIS = ${texto(n.dois)};
/** Destes, os que só existem junto de outro: nunca são um item sozinhos. */
export const NUNCA_SO = ${texto(n.nunca)};
`;
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) writeFileSync(fileURLToPath(new URL('../src/receita/nomes.ts', import.meta.url)), arquivo());
