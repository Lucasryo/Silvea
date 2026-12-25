// Documento que aponta para o que não existe mais engana quem segue o passo a passo.
import { posix } from 'node:path';
import { menos } from './arvore.mjs';

const EU = 'ferramentas/ci/documentos.mjs';
// As skills vieram de fora e citam o que não trouxemos. O protótipo é o desenho de antes.
const DOCUMENTO = /^(?!\.claude\/skills\/(?!ORIGEM)|prototipo\/).*\.md$/;
const EXTENSAO = /\.(js|mjs|cjs|py|sh|sql|rs|svelte|ts|md|yml|yaml|css|kt|json|toml|conf|html|typ|tsv|bin|woff2|webp)$/;

const NAO_E_ARQUIVO = {
  'LICENSE.md': 'nome do arquivo no lugar de onde a malha veio',
  'agents/openai.yaml': 'o que saiu da cópia das skills',
  'lista.json': 'arquivo que a ponte escreve na máquina da clínica',
};
const pastas = (a) => {
  const s = new Set(a.todos);
  for (const f of a.todos) for (let d = posix.dirname(f); d !== '.' && !s.has(d); d = posix.dirname(d)) s.add(d);
  return s;
};
const molde = (p) => new RegExp(`(^|/)${p.replace(/[.+^$()|[\]\\?]/g, '\\$&').replace(/\{([^}]+)\}/g, (_, x) => `(${x.split(',').join('|')})`).replace(/\*+/g, '[^ ]*')}(/|$)`);

export const caminho = {
  nome: 'Caminho nos documentos',
  conserta: 'corrija o caminho, ou tire a frase se a coisa saiu do sistema',
  roda(a) {
    const [existe, achados] = [pastas(a), []];
    const topo = new Set(a.todos.map((f) => f.split('/')[0]));
    const nomes = new Set([...existe].map((f) => posix.basename(f)));
    const todos = [...existe];
    for (const d of a.acha(DOCUMENTO)) {
      a.linhas(d).forEach((l, i) => {
        const acusa = (p) => achados.push({ arquivo: d, linha: i + 1, chave: p, texto: `\`${p}\` não existe` });
        for (const [, p] of l.matchAll(/\]\(([^)#\s]+)(?:#[^)]*)?\)/g)) {
          if (!/^(https?|mailto|data):/.test(p) && !existe.has(posix.normalize(posix.join(posix.dirname(d), decodeURI(p))).replace(/\/$/, ''))) acusa(p);
        }
        for (const [, cru] of l.matchAll(/`([^`\s]+)`/g)) {
          const p = cru.replace(/[.,;:]+$/, '').replace(/:\d+$/, '').replace(/^\.\//, '').replace(/\/$/, '');
          if (/^[/~]|[<>$=@]|:\/\//.test(p)) continue;
          if (!p.includes('/')) {
            if (EXTENSAO.test(p) && /^[\w-]+\.\w+$/.test(p) && !nomes.has(p)) acusa(p);
          } else if ((topo.has(p.split('/')[0]) || EXTENSAO.test(p)) && !existe.has(p) && !existe.has(posix.join(posix.dirname(d), p))) {
            // `acha/{a,b}.rs`, `x*` e o caminho dito só pelo fim também valem.
            const r = molde(p);
            if (!todos.some((t) => r.test(t))) acusa(p);
          }
        }
      });
    }
    return menos(achados, NAO_E_ARQUIVO, EU);
  },
};

export const comando = {
  nome: 'Comando nos documentos',
  conserta: 'escreva o comando de hoje: os do npm estão em web/package.json, os do cargo em servidor/Cargo.toml',
  roda(a) {
    const npm = JSON.parse(a.le('web/package.json')).scripts;
    const cargo = new Set(a.acha(/^servidor\/.*Cargo\.toml$/).flatMap((f) => [...a.le(f).matchAll(/^name = "([\w-]+)"/gm)].map((m) => m[1])));
    const achados = [];
    for (const d of [...a.acha(DOCUMENTO), ...a.acha(/^\.github\/.*\.(yml|sh)$/)]) {
      a.linhas(d).forEach((l, i) => {
        const acusa = (c) => achados.push({ arquivo: d, linha: i + 1, texto: `\`${c}\` não existe` });
        for (const [c, n] of l.matchAll(/npm run ([\w:-]+)/g)) if (!(n in npm)) acusa(c);
        for (const [c, n] of l.matchAll(/cargo (?:run|test|build)(?: --?[a-z]+)* -p ([\w-]+)/g)) if (!cargo.has(n) && !/^[A-Z]+$/.test(n)) acusa(c);
        for (const [c, n] of l.matchAll(/\b(?:node|bash|python3?(?: -I)?) ((?:\.\.\/)*(?:ferramentas|entrega|web|banco|\.github)\/[\w./-]+\.(?:m?js|py|sh))/g)) if (!a.tem(n.replace(/^(\.\.\/)+/, ''))) acusa(c);
      });
    }
    return achados;
  },
};

export const prova = {
  nome: 'Prova da auditoria',
  conserta: 'docs/AUDITORIA.md diz que este teste prova o conserto: escreva o nome de hoje, ou devolva o teste',
  roda(a) {
    const testes = new Set(a.acha(/^servidor\/.*\.rs$/).flatMap((f) => [...a.le(f).matchAll(/\bfn (\w+)/g)].map((m) => m[1])));
    const [achados, d] = [[], 'docs/AUDITORIA.md'];
    a.linhas(d).forEach((l, i) => {
      // Só a coluna da prova, nas linhas de tabela: "`area`: `nome_do_teste`".
      if (!l.startsWith('|')) return;
      const coluna = l.split('|').at(-2) ?? '';
      for (const [, n] of coluna.matchAll(/`([a-z][a-z0-9]*(?:_[a-z0-9]+){2,})`/g)) if (!testes.has(n)) achados.push({ arquivo: d, linha: i + 1, texto: `não há teste \`${n}\`` });
    });
    return achados;
  },
};
