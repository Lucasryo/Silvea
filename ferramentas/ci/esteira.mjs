// A própria esteira: um trabalho novo nasce com as mesmas travas dos outros.
import { posix } from 'node:path';
import { linhaDe, semComentario, semTestes } from './arvore.mjs';

const FLUXO = /^\.github\/workflows\/.+\.ya?ml$/;
// Quem publica imagem precisa escrever no depósito, e só nele.
const ESCREVE = { '.github/workflows/entrega.yml': ['packages: write'] };

/** Os trabalhos de um arquivo: nome, texto e linha. Vale para o recuo de dois espaços que usamos. */
function trabalhos(t) {
  const i = t.search(/^jobs:\s*$/m);
  if (i < 0) return [];
  const partes = [...t.slice(i).matchAll(/^ {2}([\w-]+):\s*$/gm)];
  return partes.map((m, n) => ({ nome: m[1], linha: linhaDe(t, i + m.index), texto: t.slice(i + m.index, n + 1 < partes.length ? i + partes[n + 1].index : t.length) }));
}

export const esteira = {
  nome: 'Travas da esteira',
  conserta: 'copie de .github/workflows/ci.yml; o porquê de cada trava está em docs/CONSTRUCAO.md, em CI',
  roda(a) {
    const achados = [];
    for (const f of a.acha(FLUXO)) {
      const t = a.le(f);
      const acusa = (i, texto) => achados.push({ arquivo: f, linha: typeof i === 'number' ? i : linhaDe(t, i.index), texto });
      for (const m of t.matchAll(/\buses:\s*(\S+)([^\n]*)/g)) {
        if (m[1].startsWith('./')) continue;
        if (!/@[0-9a-f]{40}$/.test(m[1])) acusa(m, `\`${m[1]}\` precisa do código do commit: etiqueta muda de lugar`);
        else if (!/#\s*v\d/.test(m[2])) acusa(m, 'diga a versão ao lado do código do commit');
      }
      if (!/^permissions:\n {2}contents: read\n(?! {2}\S)/m.test(t)) acusa(1, 'comece com `permissions: contents: read`, e mais nada');
      for (const m of t.matchAll(/^\s*([\w-]+: write)\b|permissions:\s*write-all/gm)) {
        if (!ESCREVE[f]?.includes(m[1])) acusa(m, `\`${(m[1] ?? m[0]).trim()}\` não é preciso aqui`);
      }
      for (const m of t.matchAll(/^\s*(pull_request_target|issue_comment):|\bsecrets\.(?!GITHUB_TOKEN)|secrets: inherit/gm)) acusa(m, `\`${m[0].trim()}\` põe segredo ao alcance de um pedido de fora`);
      // Texto que vem de quem abriu o pedido só entra por `env`: dentro do comando, ele vira comando.
      for (const m of t.matchAll(/^( *)(?:- )?run:\s*(?:[|>][-+]?\n((?:\1 +[^\n]*\n|\s*\n)+)|([^\n]*))/gm)) {
        const x = /\$\{\{[^}]*\b(github\.event|github\.head_ref|github\.ref_name|github\.actor|inputs)\b[^}]*\}\}/.exec(m[2] ?? m[3]);
        if (x) acusa({ index: m.index + m[0].indexOf(x[0]) }, 'passe por `env:` em vez de escrever dentro do comando');
      }
      for (const m of t.matchAll(/uses: actions\/checkout@[^\n]*\n([^\n]*(?:\n {10,}[^\n]*)*)/g)) if (!/persist-credentials: false/.test(m[1])) acusa(m, 'o checkout deixa a chave do repositório na pasta: `persist-credentials: false`');
      for (const m of t.matchAll(/\bcurl\b[^\n]*\s(?:-\w*[oO]|--output|>)\s[^\n]*/g)) {
        const depois = t.slice(m.index, m.index + 700);
        if (/https:/.test(m[0]) && !/sha(256|512)sum (-c|--check)/.test(depois)) acusa(m, 'arquivo de fora sem conferir a soma');
      }
      for (const m of t.matchAll(/curl[^\n|]*\|\s*(?:sudo )?(?:ba)?sh\b/g)) acusa(m, 'roda o que baixou sem olhar');
      // Quem só chama outro arquivo da casa tem o prazo de lá.
      const js = trabalhos(t);
      for (const j of js) if (!/^ {4}(timeout-minutes:|uses: \.\/)/m.test(j.texto)) acusa(j.linha, `o trabalho \`${j.nome}\` não tem prazo`);
      const verde = js.find((j) => j.nome === 'verde');
      if (f.endsWith('/ci.yml')) {
        if (!verde) acusa(1, 'falta o trabalho `verde`, que protege a main');
        else {
          const espera = (/needs:\s*\[([^\]]*)\]/.exec(verde.texto)?.[1] ?? '').split(',').map((x) => x.trim());
          for (const j of js) if (j !== verde && !espera.includes(j.nome)) acusa(verde.linha, `"Tudo verde" não espera por \`${j.nome}\``);
          if (!/if:\s*always\(\)/.test(verde.texto)) acusa(verde.linha, 'sem `if: always()`, o trabalho pulado passa por verde');
        }
      }
    }
    return achados;
  },
};

export const naImagem = {
  nome: 'Arquivo que vai dentro do programa e não entra na imagem',
  conserta: 'ponha um `COPY` dele ao lado dos outros, na etapa `rust` de entrega/Dockerfile: sem isso a imagem só quebra na hora de publicar',
  roda(a) {
    const etapa = /^FROM \S+ AS rust$([\s\S]*?)^FROM /m.exec(a.le('entrega/Dockerfile'))?.[1] ?? '';
    const vao = [...etapa.matchAll(/^COPY (?!--)(\S+) /gm)].map((m) => m[1]);
    const achados = [];
    for (const f of a.acha(/^servidor\/.+\.rs$/)) {
      // Um arquivo inteiro só de teste é dito por quem o chama: `#[cfg(test)] mod nome;`.
      const mae = ['main.rs', 'lib.rs', 'mod.rs'].map((m) => posix.join(posix.dirname(f), m)).filter((m) => m !== f && a.tem(m));
      if (/\/tests\//.test(f) || mae.some((m) => new RegExp(`#\\[cfg\\(test\\)\\]\\s*(?:#\\[[^\\]]*\\]\\s*)*(?:pub )?mod ${posix.basename(f, '.rs')};`).test(a.le(m)))) continue;
      const t = semComentario(semTestes(a.le(f)));
      for (const m of t.matchAll(/include_(?:str|bytes)!\(\s*"([^"]+)"/g)) {
        const de = posix.join(posix.dirname(f), m[1]);
        if (!vao.some((v) => de === v || de.startsWith(`${v}/`))) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: `\`${de}\` não é copiado para montar o programa` });
      }
    }
    return achados;
  },
};
