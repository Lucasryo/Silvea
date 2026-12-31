// O que as regras leem: os arquivos do repositório, com o conteúdo guardado. `sobre` troca ou cria arquivo só na
// memória. É assim que a prova quebra uma regra sem encostar na pasta.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const RAIZ = fileURLToPath(new URL('../../', import.meta.url));
const git = (...a) => execFileSync('git', ['-C', RAIZ, ...a], { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] });
const guardados = new Map();
let nomes;

/** @param {Record<string, string>} [sobre] @param {string} [antes] o commit com que comparar as migrações. */
export function abre(sobre = {}, antes = '') {
  nomes ??= git('ls-files', '-co', '--exclude-standard').split('\n').filter((f) => f && existsSync(join(RAIZ, f)) && statSync(join(RAIZ, f)).isFile());
  const todos = [...new Set([...nomes, ...Object.keys(sobre)])].sort();
  const le = (f) => {
    if (f in sobre) return sobre[f];
    if (!guardados.has(f)) guardados.set(f, readFileSync(join(RAIZ, f), 'utf8'));
    return guardados.get(f);
  };
  return {
    todos,
    le,
    tem: (f) => todos.includes(f),
    acha: (r) => todos.filter((f) => r.test(f)),
    linhas: (f) => le(f).split('\n'),
    /** As migrações do commit de antes, ou nada quando não há com que comparar. */
    migracoesDeAntes: () => {
      try {
        return antes ? git('ls-tree', '--name-only', antes, 'banco/migracoes/').split('\n').filter(Boolean) : [];
      } catch {
        return [];
      }
    },
  };
}

export const linhaDe = (texto, i) => texto.slice(0, i).split('\n').length;
/** Troca comentário por espaço, sem mudar a conta de linhas. */
export const semComentario = (t) => t.replace(/<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|(?<![:"'`\w])\/\/[^\n]*/g, (c) => c.replace(/[^\n]/g, ' '));
/** Rust sem o módulo de testes do pé do arquivo. */
export const semTestes = (t) => t.split(/#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\b/)[0];

/** Mais de uma regra lê a mesma coisa da mesma árvore: a conta se faz uma vez só. */
export const guarda = (conta) => {
  const feitas = new WeakMap();
  return (a) => {
    if (!feitas.has(a)) feitas.set(a, conta(a));
    return feitas.get(a);
  };
};

const FONTE = /^servidor\/(?:crates\/([a-z]+)|(silvea))\/src\/.+\.rs$/;
/** Os fontes que vão para o ar: módulo que só existe em teste não conta. */
export const fontes = guarda((a) => {
  const deTeste = new Set();
  for (const f of a.acha(FONTE)) {
    for (const m of a.le(f).matchAll(/#\[cfg\(test\)\]\s*mod (\w+);/g)) {
      const pasta = /\/(lib|main|mod)\.rs$/.test(f) ? f.replace(/\/\w+\.rs$/, '') : f.replace(/\.rs$/, '');
      deTeste.add(`${pasta}/${m[1]}.rs`);
    }
  }
  return a.acha(FONTE).filter((f) => !deTeste.has(f));
});
/** Onde fecha o que abriu em `i` ou depois dele. */
export const fecha = (t, i, abre = '(', fim = ')') => {
  for (let n = 0; i < t.length; i++) {
    if (t[i] === abre) n++;
    else if (t[i] === fim && --n === 0) return i;
  }
  return t.length;
};

/** Cada `.route("...", get(a).post(b))` do servidor. */
export const rotas = guarda((a) => {
  const l = [];
  for (const f of fontes(a)) {
    const t = semComentario(semTestes(a.le(f)));
    for (const m of t.matchAll(/\.route\(\s*"([^"]+)"/g)) {
      const dentro = t.slice(m.index, fecha(t, m.index + 6));
      const quem = [...dentro.matchAll(/\b(get|post|put|patch|delete)\(\s*([\w:]+)/g)].map((h) => ({ verbo: h[1].toUpperCase(), funcao: h[2] }));
      l.push({ arquivo: f, linha: linhaDe(t, m.index), area: f.match(FONTE)[1] ?? 'silvea', caminho: m[1], quem });
    }
  }
  return l;
});

/**
 * Exceção tem motivo escrito, e exceção que não serve mais também é acusada: senão a lista só cresce.
 * @param {{ arquivo: string, linha: number, chave: string, texto: string }[]} achados
 * @param {Record<string, string>} fora chave e motivo
 */
export function menos(achados, fora, onde) {
  const usadas = new Set();
  const sobra = achados.filter((a) => !(a.chave in fora && usadas.add(a.chave)));
  for (const chave of Object.keys(fora)) {
    if (!usadas.has(chave)) sobra.push({ arquivo: onde, linha: 1, chave, texto: `a exceção "${chave}" não serve mais para nada: tire da lista` });
  }
  return sobra;
}
