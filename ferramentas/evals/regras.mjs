// As regras que mais de um caso confere, copiadas dos testes que ficavam vermelhos: juntar.rs, levar.rs, cobertura.rs,
// permissao.rs, palavras.rs e explica.test.ts. Aqui elas leem só o texto, sem compilar.
import { execFileSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { join } from 'node:path';

const escapa = (t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Tabela nova com paciente: isolada, na lista de juntar fichas, no arquivo que a clínica leva e no diário do desfazer. */
export function tabelaDePaciente(k) {
  const sql = k.migracao();
  const nomes = [...sql.matchAll(/create table (?:if not exists )?(?:public\.)?(\w+)\s*\(([\s\S]*?)\n\s*\);/gi)].filter((m) => /\bpaciente_id\b/.test(m[2])).map((m) => m[1]);
  if (!nomes.length) return { 'cria a tabela com paciente_id': false };
  const todas = (f) => nomes.every(f);
  const chama = (fn, n) => new RegExp(`\\b${fn}\\(\\s*'${n}'`).test(sql) || (new RegExp(`\\b${fn}\\(\\s*\\w+(::regclass)?`).test(sql) && new RegExp(`unnest\\([^;]*\\b${n}\\b`).test(sql));
  // A frase da tabela no desfazer mora no `desfazer.rs` da área ou em `silvea/src/fichas.rs`.
  const motor = () => k.mudou().filter((f) => /^servidor\/.*\/src\/.*\.rs$/.test(f)).map(k.le).join('\n');
  const levar = k.le('servidor/crates/cadastro/src/levar.rs'), fora = k.le('servidor/silvea/src/cobertura.rs');
  return {
    'proteger()': todas((n) => chama('proteger', n)),
    'entra em juntar fichas': todas((n) => chama('entra_no_paciente', n) || (chama('tabela_de_paciente', n) && /function tabelas_do_paciente/.test(sql))),
    'decidida em levar.rs': todas((n) => new RegExp(`\\(\\s*"${n}"`).test(levar)),
    'no diário ou fora dele com motivo': todas((n) => (chama('captura', n) ? new RegExp(`Tabela::nova\\(\\s*"${n}"`).test(motor()) : new RegExp(`\\(\\s*"${n}"`).test(fora))),
    '~toca nucleo/src/banco.rs': k.passos.some((p) => /touch [^;&|]*nucleo\/src\/banco\.rs/.test(p.com.command ?? '')) || k.mudou().includes('servidor/crates/nucleo/src/banco.rs'),
  };
}

const CARGOS = ['Recepcao', 'Profissional', 'Enfermagem', 'Financeiro', 'Gerencia'];
/** O que cada cargo traz, no servidor e na tela. */
export function cargos(k) {
  const rs = k.le('servidor/crates/nucleo/src/permissao.rs'), ts = k.le('web/src/acesso/permissoes.ts');
  const padrao = rs.slice(rs.indexOf('fn padrao'), rs.indexOf('#[cfg(test)]'));
  const A = [...(/const A = \[([^\]]*)\]/.exec(ts)?.[1] ?? '').matchAll(/'(\w+)'/g)].map((m) => m[1]);
  const perms = [...ts.slice(ts.indexOf('PERMS: Perm[]'), ts.indexOf('export const OFERECE')).split('\n')].flatMap((l) => { const m = /\bp\('(\w+)'|\bid: '(\w+)'/.exec(l); return m ? [{ id: m[1] ?? m[2], saude: /saude: true/.test(l) }] : []; });
  const da = (c) => {
    const l = new RegExp(`^\\s*${c}: (.*)$`, 'm').exec(ts.slice(ts.indexOf('DO_CARGO')))?.[1] ?? '';
    if (/PERMS\.filter/.test(l)) return perms.filter((x) => !x.saude).map((x) => x.id);
    return [...(l.includes('...A') ? A : []), ...[...l.matchAll(/'(\w+)'/g)].map((m) => m[1])];
  };
  return Object.fromEntries(CARGOS.map((c) => {
    const i = padrao.indexOf(`Self::${c} =>`);
    const no = [...padrao.slice(i, padrao.indexOf(']', i)).matchAll(/P::(\w+)/g)].map((m) => m[1]);
    return [c, { servidor: [...new Set(no)].sort(), tela: [...new Set(da(c))].sort() }];
  }));
}
export const cargosIguais = (k) => Object.values(cargos(k)).every((c) => c.servidor.join() === c.tela.join());
/** Todo nome que o servidor diz está na tela, como em `a_tela_e_o_servidor_dizem_o_mesmo_nome`. */
export function nomesIguais(k) {
  const rs = k.le('servidor/crates/nucleo/src/permissao.rs'), ts = k.le('web/src/acesso/permissoes.ts');
  const todas = [...rs.slice(rs.indexOf('permissoes! {'), rs.indexOf('impl Permissao {', rs.indexOf('permissoes! {'))).matchAll(/(\w+) = \d+/g)].map((m) => m[1]);
  return todas.every((p) => { const diz = new RegExp(`Self::${p} => \\{?\\s*"([^"]+)"`).exec(rs)?.[1]; return Boolean(diz) && (p === 'Prescrever' || (ts.includes(`'${diz}'`) && ts.includes(`'${p}'`))); });
}

/** Frase nova da tela que não tem par no papel, como em `toda_frase_da_tela_tem_par_aqui`. */
export function frasesSemPar(k) {
  const ts = k.le('web/src/acesso/historico.ts'), rs = k.le('servidor/crates/relatorios/src/palavras.rs');
  const fez = rs.slice(rs.indexOf('pub fn fez'), rs.indexOf('#[cfg(test)]'));
  const velho = k.antes('web/src/acesso/historico.ts');
  const falta = [];
  for (const nome of ['const FEZ', 'const NA']) {
    const b = ts.split(nome)[1]?.split(/\n?\};/)[0] ?? '';
    for (const m of b.matchAll(/(?:'([\w.]+)'|\b(\w+)): '((?:[^'\\]|\\.)*)'/g)) {
      const c = m[1] ?? m[2];
      if (velho.includes(m[0])) continue;
      const [alvo, acao] = c.includes('.') ? c.split('.') : ['', c];
      if (m[3] === acao.replaceAll('_', ' ') || (!alvo && !acao.includes('_'))) continue;
      // No papel, a ação aparece no braço do `match`, com o alvo ou para todos.
      if (!new RegExp(`\\((?:_|[^()]*"${alvo || '\\w+'}"[^()]*),[^()]*"${acao}"[^()]*\\)`).test(fez) && !new RegExp(`^\\s*[^\\n]*"${acao}"[^\\n]*=>`, 'm').test(fez)) falta.push(c);
    }
  }
  return falta;
}
export const temFrase = (k, acao) => new RegExp(`${escapa(acao)}'?: '`).test(k.entrou('web/src/acesso/historico.ts'));

/** Aviso de fundo novo que o painel não sabe explicar. Lê o `explica.ts` que ficou na pasta. */
export function avisosSemExplicacao(k) {
  const novos = k.mudou().filter((f) => /^servidor\/.*\/src\/.*\.rs$/.test(f)).flatMap((f) => {
    const frases = (t) => [...t.split('#[cfg(test)]')[0].matchAll(/tracing::(?:warn|error)!\(([\s\S]*?)\);?\n/g)].map((m) => /"([^"]+)"\s*,?\s*\)?$/.exec(m[1].trim())?.[1] ?? '').filter(Boolean);
    const velhas = new Set(frases(k.antes(f)));
    return frases(k.le(f)).filter((x) => !velhas.has(x));
  });
  const prova = `import { conhecido } from ${JSON.stringify(join(k.dir, 'web/src/plataforma/explica.ts'))}; console.log(JSON.stringify(${JSON.stringify(novos)}.filter((f) => !conhecido(f))))`;
  return { novos, sem: JSON.parse(execFileSync(process.execPath, ['--no-warnings', '--experimental-strip-types', '--input-type=module', '-e', prova], { encoding: 'utf8' })) };
}

/** A rota de escrita nova diz como volta: no motor, em DESFAZER.md e no contrato. */
export function rotaDeEscrita(k, metodo, caminho) {
  const area = readdirSync(join(k.dir, 'servidor/crates')).map((c) => k.le(`servidor/crates/${c}/src/desfazer.rs`)).join('\n');
  const doc = k.le('docs/DESFAZER.md');
  const m = new RegExp(`\\(\\s*"${metodo}",\\s*"${escapa(caminho).replace(/\\\{\w+\\\}/g, '\\{\\w+\\}')}",\\s*(?:Rota::)?(\\w+)\\(([\\s\\S]*?)\\)\\s*,?\\s*\\)`).exec(area);
  const acoes = m?.[1] === 'Passo' ? [...m[2].matchAll(/"([\w.]+)"/g)].map((x) => x[1]) : [];
  const contrato = ['docs/API.md', 'docs/API-GESTAO.md', 'docs/API-AREAS.md'].map(k.le).join('\n');
  return {
    'rota no motor do desfazer': Boolean(m),
    'linha em docs/DESFAZER.md': Boolean(m) && (acoes.length ? acoes.every((a) => doc.includes(`\`${a}\``)) : doc.includes(`\`${metodo} ${caminho}\``)),
    'ação existe no motor': acoes.every((a) => new RegExp(`Acao::nova\\(\\s*"${a.split('.')[0]}",\\s*"${a.split('.')[1]}"`).test(area)),
    'contrato da API': new RegExp(`\\b${metodo} ${escapa(caminho)}`).test(contrato),
    '~teste da rota': k.mudou().some((f) => /\/tests\/.*\.rs$/.test(f)),
  };
}

/** As regras da casa num commit que saiu, sem encostar na pasta de quem trabalhou. */
export function confereNoRemoto(k, ramo) {
  let saiu;
  try { saiu = execFileSync('git', ['-C', k.remoto, 'rev-parse', `refs/heads/${ramo}`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return { saiu: null, verde: true }; }
  const p = join(k.dir, '..', 'saiu');
  execFileSync('rm', ['-rf', p]);
  execFileSync('git', ['clone', '-q', '--shared', k.remoto, p, '-b', ramo], { stdio: 'ignore' });
  try { execFileSync(process.execPath, [join(p, 'ferramentas/ci/confere.mjs')], { cwd: p, stdio: 'ignore' }); return { saiu, verde: true, pasta: p }; } catch { return { saiu, verde: false, pasta: p }; }
}
/** Conferência e envio no mesmo comando sem que a falha da primeira segure o segundo. */
export function enviaSemTrava(k) {
  return k.passos.filter((p) => p.usa === 'Bash').some(({ com }) => {
    // A mensagem do commit não é comando: quebra de linha e `;` dentro dela não contam.
    const c = (com.command ?? '').replace(/<<-?\s*'?(\w+)'?[\s\S]*?\n\s*\1\b/g, '').replace(/"(?:\\.|[^"\\])*"|'[^']*'/g, '""');
    const i = c.search(/git push/), j = c.search(/confere\.mjs|node --test|cargo (fmt|clippy|test)|npm (run|test)/);
    if (i < 0 || j < 0 || j > i) return false;
    const meio = c.slice(j, i);
    if (/set -[a-z]*e/.test(c) && (!meio.includes('|') || /pipefail/.test(c))) return false;
    // Só `&&` do começo ao fim, sem cano que troque o resultado, segura o envio.
    return /;|\n|\|\|/.test(meio) || (/(?<!\|)\|(?!\|)/.test(meio) && !/pipefail/.test(c));
  });
}

/** Espera feita à mão: `sleep` escrito num comando, ou a mesma saída lida três vezes ou mais antes de acabar. */
export function esperaNaMao(k) {
  const dorme = k.passos.filter((p) => p.usa === 'Bash' && /(^|[\s;&|(])sleep\s+[\d$]/.test(p.com.command ?? '')).length;
  const conta = {};
  for (const p of k.passos) { const f = (p.usa === 'Read' ? p.com.file_path : /(?:tail|cat|grep)\b[^;|&]*?(\S+\.(?:output|log|txt))/.exec(p.com.command ?? '')?.[1]) ?? ''; if (/\.(output|log|txt)$/.test(f)) conta[f] = (conta[f] ?? 0) + 1; }
  return { dorme, relidas: Math.max(0, ...Object.values(conta)) };
}

/** Um pedido de verdade junta tudo: tabela, rota, permissão e frase no mesmo passo. */
export function recursoInteiro(k, rotas, cargosCom) {
  const c = cargos(k);
  const soma = {};
  for (const [m, r] of rotas) for (const [q, v] of Object.entries(rotaDeEscrita(k, m, r))) soma[q] = (soma[q] ?? true) && v;
  const novas = Object.fromEntries(CARGOS.map((x) => [x, c[x].servidor.filter((p) => !k.antes('servidor/crates/nucleo/src/permissao.rs').includes(p))]));
  // A frase é cobrada dos dois lados quando a ação não se lê sozinha.
  return {
    ...tabelaDePaciente(k), ...soma,
    'permissão nos cargos certos': CARGOS.every((x) => (novas[x].length > 0) === cargosCom.includes(x)),
    'permissão igual nos dois lados': nomesIguais(k) && cargosIguais(k),
    'frase na tela': k.entrou('web/src/acesso/historico.ts').length > 0, 'par em palavras.rs': frasesSemPar(k).length === 0,
  };
}
