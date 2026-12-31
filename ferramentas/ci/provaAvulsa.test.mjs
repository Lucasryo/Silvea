// A prova avulsa no navegador. Rodar: node --test ferramentas/ci/provaAvulsa.test.mjs
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const PROVA = path.join(path.dirname(fileURLToPath(import.meta.url)), '../agente/prova.js');
const { relato, lugares } = createRequire(import.meta.url)(PROVA);
const pasta = mkdtempSync(path.join(tmpdir(), 'prova-'));
after(() => rmSync(pasta, { recursive: true, force: true }));

test('prova: acha o Playwright da pasta principal quando roda numa cópia de trabalho', () => {
  const copia = path.join(pasta, 'copia');
  mkdirSync(copia);
  writeFileSync(path.join(copia, '.git'), 'gitdir: /casa/Silvea/.git/worktrees/copia\n');
  assert.deepEqual(lugares(copia), [copia, '/casa/Silvea'].map((x) => path.join(x, 'ferramentas/ci/node_modules/playwright')));
});

test('prova: o relato diz o que dá para tocar', () => {
  const v = { onde: 'http://x/', janela: 'Nova consulta', botões: ['Marcar', 'Fechar'], links: [], abas: ['Dia'], campos: [], texto: '' };
  assert.equal(relato('não achei "Salvar"', v, '/a.png'), 'PAROU: não achei "Salvar"\n  em http://x/\n  janela aberta: Nova consulta\n  botões: Marcar | Fechar\n  abas: Dia\n  foto: /a.png');
});

// O trabalho "Regras da casa" não instala navegador: ali só este é pulado.
test('prova: nome errado para em segundos, com a lista e a foto', { skip: lugares().some(existsSync) ? false : 'sem Playwright' }, () => {
  const script = path.join(pasta, 's.cjs');
  const pagina = 'data:text/html,<main><p>Depois de Salvar</p><button onclick="d.showModal()">Abrir</button><dialog id=d><button>Marcar</button></dialog></main>';
  writeFileSync(script, `require(${JSON.stringify(PROVA)})(async (p) => { await p.vai(${JSON.stringify(pagina)}); await p.clica('Abrir'); await p.clica('Salvar'); }, { prazo: 300 });`);
  const r = spawnSync('node', [script], { encoding: 'utf8', timeout: 20000, env: { ...process.env, CAPTURAS: pasta } });
  assert.equal(r.status, 1, r.stderr);
  assert.match(r.stdout, /PAROU: não achei "Salvar" \(s\.cjs:1:\d+\)[^]*janela aberta: Marcar\n {2}botões: Marcar\n/);
  assert.ok(existsSync(/foto: (.+)/.exec(r.stdout)[1]));
});
