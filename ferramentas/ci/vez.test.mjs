// A fila dos comandos pesados. Rodar: node --test ferramentas/ci/vez.test.mjs
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const VEZ = path.join(path.dirname(fileURLToPath(import.meta.url)), '../agente/vez');
const pasta = mkdtempSync(path.join(tmpdir(), 'vez-'));
after(() => rmSync(pasta, { recursive: true, force: true }));

const semFila = process.platform === 'linux' ? false : 'a fila só existe no Linux';
let n = 0;
/** Cada teste tem a sua fila. */
const fila = (vagas) => ({ env: { ...process.env, VEZ_DENTRO: '', VEZ_VAGAS: String(vagas), VEZ_PASTA: path.join(pasta, `fila${++n}`) }, encoding: 'utf8', timeout: 10000 });
const roda = (op, ...c) => spawnSync(VEZ, c, op);
const sh = (op, c) => spawn(VEZ, ['sh', '-c', c], { ...op, stdio: ['ignore', 'pipe', 'ignore'] });
const vive = (pid) => {
  try {
    // Morto que ninguém recolheu ainda aparece como Z.
    return readFileSync(`/proc/${pid}/stat`, 'utf8').split(') ')[1][0] !== 'Z';
  } catch {
    return false;
  }
};

test('vez: código de saída, entrada e vez dentro de vez', { skip: semFila }, () => {
  const op = fila(1);
  assert.equal(roda(op, 'sh', '-c', 'exit 7').status, 7);
  assert.equal(roda({ ...op, input: 'oi' }, 'cat').stdout, 'oi');
  assert.equal(roda(op, VEZ, 'echo', 'dentro').stdout, 'dentro\n');
  assert.match(roda(op, 'true').stderr, /esperou \d+,\d s, vaga 1 de 1/);
});

test('vez: servidor que fica de pé não segura a vaga', { skip: semFila }, () => {
  const op = fila(1);
  const servidor = Number(roda(op, 'sh', '-c', 'sleep 30 >/dev/null 2>&1 & echo $!').stdout);
  try {
    assert.ok(vive(servidor));
    assert.equal(roda(op, 'true').status, 0);
  } finally {
    process.kill(servidor);
  }
});

test('vez: nunca passa das vagas', { skip: semFila }, async () => {
  const op = fila(2);
  const dentro = path.join(pasta, 'dentro');
  mkdirSync(dentro);
  const todos = Array.from({ length: 6 }, () => sh(op, `touch ${dentro}/$$; ls ${dentro} | wc -l; sleep 0.1; rm ${dentro}/$$`));
  const vistos = await Promise.all(todos.map(async (p) => Number((await p.stdout.toArray()).join(''))));
  assert.ok(vistos.every((v) => v >= 1 && v <= 2), `ao mesmo tempo: ${vistos}`);
});

test('vez: sem memória, espera o outro acabar e entra sozinho', { skip: semFila }, async () => {
  const op = fila(2);
  op.env.VEZ_PESO = '999999999';
  const outro = sh(op, 'echo dentro; sleep 0.5');
  await once(outro.stdout, 'data');
  const r = roda(op, 'true');
  assert.equal(r.status, 0);
  assert.match(r.stderr, /esperando memória/);
});

test('vez: sinal chega ao comando, e dono morto solta a vaga e leva o comando junto', { skip: semFila }, async () => {
  const op = fila(1);
  const ouve = sh(op, 'trap "exit 3" TERM; echo pronto; while :; do sleep 0.05; done');
  await once(ouve.stdout, 'data');
  ouve.kill('SIGTERM');
  // Sem o repasse ele nunca sai: o prazo derruba os dois e o teste acusa, em vez de ficar parado.
  const prazo = setTimeout(() => ouve.kill('SIGKILL'), 10000);
  assert.deepEqual(await once(ouve, 'exit'), [3, null]);
  clearTimeout(prazo);

  const dono = sh(op, 'echo $$; exec sleep 30');
  const comando = Number((await once(dono.stdout, 'data'))[0]);
  dono.kill('SIGKILL');
  assert.equal(roda(op, 'true').status, 0);
  // O sistema abre a vaga um instante antes de avisar o comando.
  for (let i = 0; i < 100 && vive(comando); i++) await new Promise((r) => setTimeout(r, 50));
  assert.ok(!vive(comando));
});
