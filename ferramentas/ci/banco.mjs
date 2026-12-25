// Migração: o que a skill de migração e a de entrega pedem, e que os testes de Rust não veem.
import { linhaDe } from './arvore.mjs';

const PASTA = 'banco/migracoes/';
const numero = (f) => Number(f.slice(PASTA.length, PASTA.length + 4));
const semNota = (t) => t.replace(/--[^\n]*/g, (c) => ' '.repeat(c.length));

export const nomeDeMigracao = {
  nome: 'Número da migração',
  conserta: 'chame de NNNN_o_que_faz.sql, com o número seguinte ao da última que já está na main',
  roda(a) {
    const achados = [];
    const antes = a.migracoesDeAntes();
    const ultima = Math.max(-1, ...antes.map(numero));
    for (const f of a.todos.filter((x) => x.startsWith(PASTA))) {
      if (!/^\d{4}_[a-z0-9_]+\.sql$/.test(f.slice(PASTA.length))) achados.push({ arquivo: f, linha: 1, texto: 'o nome foge do padrão' });
      else if (antes.length && !antes.includes(f) && numero(f) <= ultima) {
        // Num banco que já passou da última, ela entraria fora da ordem em que foi testada.
        achados.push({ arquivo: f, linha: 1, texto: `é nova, mas tem número menor que a ${String(ultima).padStart(4, '0')}, que já estava lá` });
      }
    }
    return achados;
  },
};

/** Só vale depois da última que já foi para um servidor (`banco/no-ar`): antes disso não há tabela cheia. */
export const migracaoNoAr = {
  nome: 'Migração com gente usando',
  conserta: 'índice: `create index concurrently`, sozinho num arquivo que começa com `-- no-transaction`. Tirar ou trocar nome: só quando nenhuma versão no ar usa, com a linha `-- ninguém usa mais: motivo`',
  roda(a) {
    const noAr = Number(a.le('banco/no-ar').trim());
    if (!noAr) return [];
    const achados = [];
    const novas = a.todos.filter((f) => f.startsWith(PASTA) && numero(f) > noAr);
    for (const f of novas) {
      const inteiro = a.le(f);
      const t = semNota(inteiro).toLowerCase();
      const nascem = new Set([...t.matchAll(/create table (?:if not exists )?(\w+)/g)].map((m) => m[1]));
      for (const m of t.matchAll(/create (?:unique )?index (concurrently )?[^;]*? on (?:only )?(\w+)/g)) {
        if (nascem.has(m[2])) continue;
        if (!m[1]) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: `índice em ${m[2]} trava a tabela enquanto é feito` });
        else if (!inteiro.startsWith('-- no-transaction')) achados.push({ arquivo: f, linha: 1, texto: '`concurrently` não roda dentro de transação' });
      }
      if (/^-- ninguém usa mais: \S/m.test(inteiro)) continue;
      for (const m of t.matchAll(/\bdrop (?:column|table) (?:if exists )?(\w+)|\brename (?:column \w+ )?to \w+/g)) {
        if (!nascem.has(m[1])) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: 'a versão que está no ar ainda pode usar isto durante a troca' });
      }
    }
    return achados;
  },
};

// `valor` e `total` sozinhos ficam de fora: temperatura, exame e carga de treino também se chamam assim.
const DINHEIRO = '(?:preco|custo|desconto|saldo|repasse|parcela|centavos|pago|recebido|devolvido|comissao|valor_(?=\\w))';
export const dinheiroQuebrado = {
  nome: 'Dinheiro em número quebrado',
  conserta: 'dinheiro é centavo inteiro: `bigint` no banco, `i64` no Rust, `Centavos` na tela',
  roda(a) {
    const achados = [];
    const sql = new RegExp(`\\b(${DINHEIRO}\\w*)\\s+(real|double precision|float\\d?|numeric|decimal|money)\\b`, 'gi');
    const rust = new RegExp(`\\b(${DINHEIRO}\\w*)\\s*:\\s*(?:Option<\\s*)?f(?:32|64)\\b`, 'g');
    for (const f of a.todos.filter((x) => x.startsWith(PASTA) || (/^servidor\/crates\/(financeiro|recibos|comercial|estoque|relatorios|plataforma|agenda)\/src\//.test(x) && x.endsWith('.rs')))) {
      const t = f.endsWith('.sql') ? semNota(a.le(f)) : a.le(f);
      for (const m of t.matchAll(f.endsWith('.sql') ? sql : rust)) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: `\`${m[1]}\` é ${m[2] ?? 'f64'}` });
    }
    return achados;
  },
};
