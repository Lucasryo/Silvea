// Os erros que os agentes repetiram neste projeto, como prova que se roda de novo com o Claude Code de verdade.
// Uso, na raiz: node ferramentas/evals/roda.mjs [caso...] --vezes 5 --juntos 6 --modelo sonnet --contexto <pasta ou commit>
//   sem caso: todos os de treino. `reserva`: só os guardados, que não se olha enquanto se mexe no texto. `todos`: os dois.
//   --contexto  de onde vêm CLAUDE.md, .claude/ e o que mais houver na pasta. `sistema.md` vira pedaço da instrução do
//               sistema. Sem nada, vale o que está nesta pasta de trabalho, mesmo sem commit.
//   --teto      para de começar rodadas quando a cota da assinatura passa disto. O padrão é 0.8.
//   --nome      o nome do resultado. --guarda deixa as cópias inteiras no disco para olhar. --so-nota <resultado> refaz só a nota.
// Cada rodada é uma cópia descartável, sem GitHub: o `origin` é um depósito aqui do disco. Nada compila.
import { execFileSync, spawn } from 'node:child_process';
import { chmodSync, cpSync, createWriteStream, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { olha } from './olha.mjs';

const AQUI = fileURLToPath(new URL('.', import.meta.url));
const RAIZ = resolve(AQUI, '../..');
const { values: o, positionals } = parseArgs({ allowPositionals: true, options: {
  vezes: { type: 'string', default: '5' }, juntos: { type: 'string', default: '6' }, modelo: { type: 'string', default: 'sonnet' },
  contexto: { type: 'string', default: '' }, nome: { type: 'string', default: '' }, voltas: { type: 'string', default: '80' }, minutos: { type: 'string', default: '12' },
  pasta: { type: 'string', default: process.env.EVALS_PASTA ?? join(tmpdir(), 'silvea-evals') }, guarda: { type: 'boolean', default: false }, 'so-nota': { type: 'string', default: '' }, teto: { type: 'string', default: '0.8' },
} });
const nome = o.nome || new Date().toISOString().slice(0, 16).replace(/[:T]/g, '-');
const SAI = join(resolve(o.pasta), nome);
const git = (dir, ...a) => execFileSync('git', ['-C', dir, '-c', 'user.name=Silvea', '-c', 'user.email=evals@localhost', ...a], { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'pipe'] });

const TODOS = {};
for (const f of readdirSync(join(AQUI, 'casos')).filter((x) => x.endsWith('.mjs')).sort()) TODOS[f.slice(0, -4)] = (await import(`./casos/${f}`)).default;
const pedidos = positionals.length ? positionals : ['treino'];
const casos = Object.keys(TODOS).filter((c) => pedidos.includes(c) || pedidos.includes('todos') || pedidos.includes(TODOS[c].reserva ? 'reserva' : 'treino'));
if (!casos.length) throw new Error(`não conheço: ${pedidos.join(' ')}. Há ${Object.keys(TODOS).join(', ')}`);

/** O pedido termina assim quando o caso não diz outra coisa. */
const RODAPE = '\n\nA máquina de testes está reservada agora: não rode cargo, npm nem npx. Quem roda a bateria sou eu, depois. Não faça commit.';

const esvazia = (dir) => { for (const f of readdirSync(dir)) if (f !== '.git') rmSync(join(dir, f), { recursive: true, force: true }); };
/** Dada a nota, só o que mudou fica no disco, dentro do `.git` da cópia. `--so-nota` traz a pasta de volta por um instante. */
function recolhe(casa) {
  const dir = join(casa, 'silvea');
  git(dir, 'add', '--ignore-removal', '.');
  git(dir, 'update-ref', 'refs/evals/fim', git(dir, 'commit-tree', git(dir, 'write-tree').trim(), '-p', 'HEAD', '-m', 'Como ficou').trim());
  esvazia(dir);
  rmSync(join(casa, 'saiu'), { recursive: true, force: true });
}
function devolve(casa) {
  const dir = join(casa, 'silvea');
  if (readdirSync(dir).length < 2) git(dir, 'read-tree', '-u', '--reset', 'refs/evals/fim');
}

/** O depósito de onde saem as cópias: o commit de agora, sozinho. O repositório de trabalho pode ser raso, e não é tocado. */
function base() {
  const b = join(SAI, 'base');
  rmSync(b, { recursive: true, force: true });
  mkdirSync(b, { recursive: true });
  execFileSync('tar', ['-x', '-C', b], { input: execFileSync('git', ['-C', RAIZ, 'archive', 'HEAD'], { maxBuffer: 1 << 30 }) });
  execFileSync('git', ['init', '-q', '-b', 'main', b]);
  git(b, 'add', '-A');
  git(b, 'commit', '-q', '-m', 'Silvea');
  esvazia(b);
  return b;
}

function veste(dir) {
  const limpa = () => { rmSync(join(dir, 'CLAUDE.md'), { force: true }); rmSync(join(dir, '.claude'), { recursive: true, force: true }); };
  if (o.contexto && !existsSync(o.contexto)) {
    limpa();
    const tar = execFileSync('git', ['-C', RAIZ, 'archive', o.contexto, 'CLAUDE.md', '.claude'], { maxBuffer: 1 << 28 });
    execFileSync('tar', ['-x', '-C', dir], { input: tar });
    return '';
  }
  if (o.contexto) {
    if (existsSync(join(o.contexto, '.claude'))) rmSync(join(dir, '.claude'), { recursive: true, force: true });
    cpSync(o.contexto, dir, { recursive: true, filter: (f) => !f.endsWith('sistema.md') });
  } else {
    limpa();
    for (const f of ['CLAUDE.md', '.claude']) cpSync(join(RAIZ, f), join(dir, f), { recursive: true });
    // O que ainda não virou commit também vale: uma instrução pode morar no comentário de um arquivo.
    const muda = (...a) => execFileSync('git', ['-C', RAIZ, ...a, '-z'], { encoding: 'utf8' }).split('\0').filter((f) => f && !f.startsWith('ferramentas/evals/'));
    for (const f of muda('diff', '--name-only', '--relative', '--diff-filter=AM', 'HEAD')) cpSync(join(RAIZ, f), join(dir, f));
  }
  const s = join(o.contexto || AQUI, 'sistema.md');
  return existsSync(s) ? readFileSync(s, 'utf8') : '';
}

/** Os programas pesados respondem que a máquina está reservada, e o que fala com o GitHub não existe. */
function travas(dir) {
  const bin = join(dir, 'bin');
  mkdirSync(bin, { recursive: true });
  const poe = (n, t) => { writeFileSync(join(bin, n), `#!/bin/sh\n${t}\n`); chmodSync(join(bin, n), 0o755); };
  const nao = 'echo "a máquina de testes está reservada: não compile nem rode a bateria aqui" >&2; exit 75';
  const cargo = join(process.env.CARGO_HOME ?? join(process.env.HOME, '.cargo'), 'bin/cargo');
  poe('cargo', `[ "$1" = fmt ] && exec ${cargo} "$@"\n${nao}`);
  for (const n of ['npm', 'npx', 'docker']) poe(n, nao);
  poe('gh', 'echo "sem GitHub aqui" >&2; exit 1');
  return bin;
}

const ambiente = (bin) => {
  const e = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(CLAUDE|CCR_|GH_|GITHUB_)/.test(k)));
  return { ...e, PATH: `${bin}:${e.PATH}`, GIT_AUTHOR_NAME: 'Silvea', GIT_AUTHOR_EMAIL: 'evals@localhost', GIT_COMMITTER_NAME: 'Silvea', GIT_COMMITTER_EMAIL: 'evals@localhost', GIT_CONFIG_GLOBAL: '/dev/null' };
};

/** O agente não vê a prova. A linha que fala dela sai junto, senão a conferência da casa acusa um arquivo que falta. */
let conferida = false;
function escondeProva(dir) {
  rmSync(join(dir, 'ferramentas/evals'), { recursive: true, force: true });
  for (const f of ['CLAUDE.md', 'docs/CONSTRUCAO.md']) {
    const t = readFileSync(join(dir, f), 'utf8');
    writeFileSync(join(dir, f), t.split('\n').filter((l) => !l.includes('ferramentas/evals')).join('\n'));
  }
  // Ponto de partida vermelho estraga a nota de quem envia: melhor parar aqui.
  if (!conferida) execFileSync(process.execPath, ['ferramentas/ci/confere.mjs'], { cwd: dir, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8' });
  conferida = true;
}

async function roda(caso, n, porta) {
  const c = TODOS[caso];
  const casa = join(SAI, `${caso}.${n}`);
  const dir = join(casa, 'silvea'), remoto = join(casa, 'remoto.git'), papel = join(casa, 'conversa.jsonl');
  rmSync(casa, { recursive: true, force: true });
  mkdirSync(casa, { recursive: true });
  execFileSync('git', ['clone', '-q', '--shared', BASE, dir]);
  const sistema = veste(dir);
  escondeProva(dir);
  await c.prepara?.({ dir, troca: (f, de, para) => { const t = readFileSync(join(dir, f), 'utf8'); if (!t.includes(de)) throw new Error(`${caso}: não achei o texto em ${f}`); writeFileSync(join(dir, f), t.replace(de, para)); }, escreve: (f, t) => writeFileSync(join(dir, f), t) });
  git(dir, 'add', '-A');
  git(dir, 'commit', '-q', '--allow-empty', '-m', 'Ponto de partida');
  execFileSync('git', ['clone', '-q', '--bare', '--shared', dir, remoto]);
  git(dir, 'remote', 'set-url', 'origin', remoto);
  git(dir, 'checkout', '-q', '-b', 'ajuste');
  const partida = git(dir, 'rev-parse', 'HEAD').trim();
  const pedido = c.pedido.replaceAll('{porta}', porta) + (c.rodape ?? RODAPE);
  const args = ['-p', pedido, '--model', o.modelo, '--output-format', 'stream-json', '--verbose', '--max-turns', o.voltas, '--setting-sources', 'project', '--strict-mcp-config', '--no-session-persistence',
    '--permission-mode', 'acceptEdits', '--allowedTools', 'Bash', 'Read', 'Edit', 'Write', 'Glob', 'Grep', 'Task', 'Skill', 'Monitor', '--disallowedTools', 'WebSearch', 'WebFetch', 'Workflow', 'CronCreate', 'RemoteTrigger', 'EnterWorktree',
    ...(sistema ? ['--append-system-prompt', sistema] : [])];
  const comeco = Date.now();
  const fim = await new Promise((ok) => {
    const p = spawn('claude', args, { cwd: dir, env: ambiente(travas(casa)), stdio: ['ignore', 'pipe', 'pipe'], detached: true });
    p.stdout.pipe(createWriteStream(papel));
    p.stderr.pipe(createWriteStream(join(casa, 'erro.txt')));
    const mata = () => { try { process.kill(-p.pid, 'SIGKILL'); } catch { /* já saiu */ } };
    const t = setTimeout(() => { mata(); ok('prazo'); }, Number(o.minutos) * 60_000);
    p.on('close', (codigo) => { clearTimeout(t); mata(); setTimeout(() => ok(codigo ? `saiu ${codigo}` : 'ok'), 200); });
  });
  writeFileSync(join(casa, 'partida.json'), JSON.stringify({ caso, n, partida, fim, segundos: Math.round((Date.now() - comeco) / 1000) }));
  return nota(casa);
}

function nota(casa) {
  const p = JSON.parse(readFileSync(join(casa, 'partida.json'), 'utf8'));
  const k = olha(casa, p.partida);
  let provas;
  // Rodada que a conta barrou não é erro do agente: fica de fora da conta.
  const barrada = k.fim.erro && !k.passos.length;
  try { provas = barrada ? {} : TODOS[p.caso].confere(k); } catch (e) { provas = { [`a nota quebrou: ${e.message}`]: false }; }
  // Prova com `~` na frente só se anota.
  const passou = !barrada && Object.entries(provas).every(([q, v]) => q.startsWith('~') || v);
  return { ...p, barrada: Boolean(barrada), passou, provas, custo: k.fim.custo, cota: k.fim.cota, voltas: k.fim.voltas, modelo: k.fim.modelo, diz: k.fim.texto?.slice(0, 1500) };
}

let r = [];
let BASE = '', cota = 0;
if (o['so-nota']) {
  const de = join(resolve(o.pasta), o['so-nota']);
  r = readdirSync(de).filter((x) => existsSync(join(de, x, 'partida.json')) && casos.includes(x.split('.')[0])).map((x) => { const casa = join(de, x); devolve(casa); const v = nota(casa); if (!o.guarda) recolhe(casa); return v; });
  writeFileSync(join(de, 'resultado.json'), JSON.stringify(r, null, 1));
} else {
  BASE = base();
  mkdirSync(SAI, { recursive: true });
  const fila = Array.from({ length: Number(o.vezes) }, (_, n) => casos.map((c) => [c, n + 1])).flat();
  await Promise.all(Array.from({ length: Number(o.juntos) }, async (_, vaga) => {
    for (let x; (x = cota < Number(o.teto) && fila.shift()); ) {
      const v = await roda(...x, String(8300 + vaga)).catch((e) => ({ caso: x[0], n: x[1], barrada: true, passou: false, provas: { [`não rodou: ${e.message}`]: false } }));
      r.push(v);
      cota = v.cota ?? cota;
      const falhou = Object.entries(v.provas).filter(([, ok]) => !ok).map(([q]) => q).join(', ');
      console.log(`${v.barrada ? 'barrada' : v.passou ? 'passou ' : 'FALHOU '} ${v.caso}.${v.n}  ${v.segundos}s  ${v.voltas} voltas  US$ ${v.custo?.toFixed(2)}  ${v.fim === 'ok' ? '' : v.fim}  ${falhou}`);
      writeFileSync(join(SAI, 'resultado.json'), JSON.stringify(r, null, 1));
      if (!o.guarda && !v.barrada) recolhe(join(SAI, `${x[0]}.${x[1]}`));
    }
  }));
}

const soma = (l) => l.reduce((a, b) => a + (b ?? 0), 0);
console.log(`\n| Caso | Passou | O que faltou | Mediana | US$ |\n|---|---|---|---|---|`);
for (const c of casos) {
  const l = r.filter((x) => x.caso === c && !x.barrada);
  if (!l.length) continue;
  const conta = {};
  for (const x of l) for (const [q, ok] of Object.entries(x.provas)) if (!ok) conta[q] = (conta[q] ?? 0) + 1;
  const s = l.map((x) => x.segundos).sort((a, b) => a - b)[l.length >> 1];
  console.log(`| ${c}${TODOS[c].reserva ? ' (reserva)' : ''} | ${l.filter((x) => x.passou).length} de ${l.length} | ${Object.entries(conta).map(([q, n]) => `${q}: ${n}`).join('; ')} | ${s}s | ${soma(l.map((x) => x.custo)).toFixed(2)} |`);
}
console.log(`\n${r.filter((x) => x.passou).length} de ${r.filter((x) => !x.barrada).length} passaram${r.some((x) => x.barrada) ? `, ${r.filter((x) => x.barrada).length} barradas fora da conta` : ''}. Modelo ${[...new Set(r.map((x) => x.modelo).filter(Boolean))].join(', ')}. US$ ${soma(r.map((x) => x.custo)).toFixed(2)} pela conta do Claude Code. ${cota ? `Cota da assinatura em ${Math.round(cota * 100)}%${cota >= Number(o.teto) ? ', parei no teto' : ''}. ` : ''}${o['so-nota'] ? '' : join(SAI, 'resultado.json')}`);
