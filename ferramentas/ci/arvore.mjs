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
