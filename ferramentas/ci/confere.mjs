// Regras da casa: o que as skills de auditoria ensinam a procurar e uma máquina sabe conferir. Leva um segundo.
// Uso, na raiz: node ferramentas/ci/confere.mjs. Com ANTES=<commit>, confere também o número das migrações novas.
// Cada regra é uma função pequena em um dos arquivos ao lado, com a exceção e o motivo dela escritos ali.
// Regra nova só entra com a prova de que pega, em prova.test.mjs, e de que não acusa o que está certo.
import { fileURLToPath } from 'node:url';
import { abre } from './arvore.mjs';
import * as banco from './banco.mjs';
import * as documentos from './documentos.mjs';
import * as esteira from './esteira.mjs';
import * as pares from './pares.mjs';
import * as servidor from './servidor.mjs';
import * as telas from './telas.mjs';

export const REGRAS = [banco, servidor, telas, documentos, esteira, pares].flatMap((m) => Object.values(m));

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const comeco = performance.now();
  const a = abre({}, process.env.ANTES);
  let n = 0;
  for (const r of REGRAS) {
    const achados = r.roda(a);
    if (!achados.length) continue;
    n += achados.length;
    console.log(`\n${r.nome}`);
    for (const x of achados) {
      console.log(`  ${x.arquivo}:${x.linha}  ${x.texto}`);
      if (process.env.GITHUB_ACTIONS) console.log(`::error file=${x.arquivo},line=${x.linha},title=${r.nome}::${x.texto}. Como consertar: ${r.conserta}`);
    }
    console.log(`  Como consertar: ${r.conserta}.`);
  }
  console.log(`${n ? `\n${n} para consertar` : 'Tudo certo'}: ${REGRAS.length} regras em ${a.todos.length} arquivos, ${Math.round(performance.now() - comeco)} ms.`);
  process.exitCode = n ? 1 : 0;
}
