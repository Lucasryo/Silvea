// As telas, lidas como texto. Menu, partes da consulta e acesso têm teste ao lado delas; tipo e acessibilidade são do
// svelte-check. Aqui fica o que `docs/IDENTIDADE.md` pede e só o olho via.
import { linhaDe, menos, semComentario } from './arvore.mjs';

const EU = 'ferramentas/ci/telas.mjs';
const FONTE = /^web\/src\/(?!.*\.test\.ts$).*\.(svelte|ts)$/;
const branco = (c) => c.replace(/[^\n]/g, ' ');

// O que o paciente abre no celular, a tela da sala e o site são sempre claros: não têm tela escura.
const SEM_TELA_ESCURA = /^web\/src\/(p|tv|vitrine|abrir)\//;
// Câmera, chamada e exame são escuros nas duas telas. O painel da Silvea só tem a clara.
const SEMPRE_IGUAL = /^web\/src\/(imagens|plataforma)\/|^web\/src\/areas\/fotos\/Camera|^web\/src\/video\/Painel/;
const COR_ESCRITA = {
  'web/src/agenda/Cartao.svelte #4a3a10': 'letra em cima da gota, que é âmbar nas duas telas',
  'web/src/salas/Tipo.svelte #fff': 'certo em cima da cor que a clínica escolheu para o tipo, igual nas duas telas',
  'web/src/pecas/Recados.svelte #fff': 'letra da faixa, que é escura nas duas telas',
  'web/src/clube/Carteirinha.svelte #17181a': 'a carteirinha é um cartão escuro nas duas telas',
  'web/src/clube/Carteirinha.svelte #fff': 'letra da carteirinha',
  'web/src/documentos/Ajuste.svelte #fff': 'é a folha de papel',
  'web/src/areas/nutricao/Regua.svelte #ffd98a': 'gota clara, com a letra que vai em cima da gota',
  'web/src/telas/Retorno.svelte #3b6fb6': 'cor do motivo, só no quadradinho ao lado do nome escrito',
  'web/src/telas/Retorno.svelte #b4532a': 'cor do motivo, só no quadradinho ao lado do nome escrito',
  'web/src/telas/Retorno.svelte #7a5ba8': 'cor do motivo, só no quadradinho ao lado do nome escrito',
  'web/src/telas/Retorno.svelte #8a8375': 'cor do motivo, só no quadradinho ao lado do nome escrito',
};
export const corEscrita = {
  nome: 'Cor escrita à mão',
  conserta: 'use a variável de web/src/app.css (`var(--cartao)`, `var(--tinta)`...), senão a tela escura quebra. Papel, exame e vídeo levam a classe `sempre-claro`',
  roda(a) {
    const achados = [];
    for (const f of a.acha(/^web\/src\/.*\.svelte$/)) {
      if (SEM_TELA_ESCURA.test(f) || SEMPRE_IGUAL.test(f)) continue;
      const t = a.le(f);
      for (const s of t.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)) {
        const comeco = s.index + s[0].indexOf(s[1]);
        // `var(--x, #fff)` é reserva e pode.
        const css = s[1].replace(/\/\*[\s\S]*?\*\//g, branco).replace(/var\([^()]*\)/g, branco);
        for (const m of css.matchAll(/[\w-]+\s*:[^;{}]*?(#[0-9a-fA-F]{3,8}\b|(?<![\w-])(?:white|black)(?![\w-]))/g)) {
          achados.push({ arquivo: f, linha: linhaDe(t, comeco + m.index + m[0].length), chave: `${f} ${m[1].toLowerCase()}`, texto: `\`${m[1]}\` escrito no estilo` });
        }
      }
    }
    return menos(achados, COR_ESCRITA, EU);
  },
};

// Código que lê texto de fora precisa conhecer o travessão para saber tirá-lo.
const LE_DE_FORA = {
  'web/src/cadastro/endereco.ts': 'separa rua e bairro colados de outro lugar',
  'web/src/pacientes/exames.ts': 'lê a faixa do laudo, que vem com travessão',
  'servidor/crates/cadastro/src/importar/mudanca/formas.rs': 'lê o arquivo do sistema de antes',
  'servidor/crates/ia/src/organiza.rs': 'tira o travessão que a IA escreve',
};
export const textoLimpo = {
  nome: 'Travessão e emoji no texto',
  conserta: 'troque o travessão por vírgula, dois pontos ou ponto; emoji não entra em tela nem em papel',
  roda(a) {
    const achados = [];
    const fontes = a.acha(/^(web\/src\/(?!.*\.test\.ts$).*\.(svelte|ts)|web\/[\w./-]+\.html|servidor\/crates\/papel\/modelos\/.*\.typ|servidor\/(crates\/\w+|silvea)\/src\/.*\.rs|banco\/exemplo[\w-]*\.sql)$/);
    for (const f of fontes) {
      const cru = a.le(f);
      if (!/[\u2014\u2013\p{Extended_Pictographic}]/u.test(cru)) continue;
      const t = f.endsWith('.sql') ? cru.replace(/--[^\n]*/g, branco) : semComentario(f.endsWith('.rs') ? cru.split('#[cfg(test)]')[0] : cru);
      for (const m of t.matchAll(/[\u2014\u2013]|(?![©®™\u2194-\u21aa])\p{Extended_Pictographic}/gu)) {
        achados.push({ arquivo: f, linha: linhaDe(t, m.index), chave: f, texto: /[\u2013\u2014]/.test(m[0]) ? 'travessão no texto' : `\`${m[0]}\` no texto` });
      }
    }
    return menos(achados, LE_DE_FORA, EU);
  },
};

export const htmlSolto = {
  nome: 'HTML montado com texto',
  conserta: 'escreva a marcação no próprio Svelte: ele protege o texto que a pessoa digitou',
  roda(a) {
    const achados = [];
    for (const f of a.acha(FONTE)) {
      const t = semComentario(a.le(f));
      for (const m of t.matchAll(/\{@html\b|\.(?:inner|outer)HTML\s*\+?=|insertAdjacentHTML\(|document\.write\(|\bnew Function\(|\beval\(/g)) {
        // Folha própria dentro de uma montagem que não recebe texto de ninguém.
        if (f === 'web/src/vitrine/main.ts') continue;
        achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: `\`${m[0]}\` põe texto na página como marcação` });
      }
    }
    return achados;
  },
};

export const capa = {
  nome: 'Janela de criar sem capa',
  conserta: 'diga a capa, `<Pop capa="..."`, com um nome de web/src/pecas/capas/capas.ts. A regra está em docs/IDENTIDADE.md, em Pop-outs',
  roda(a) {
    const achados = [];
    for (const f of a.acha(/^web\/src\/.*\.svelte$/)) {
      if (SEM_TELA_ESCURA.test(f)) continue;
      const t = a.le(f);
      for (const m of t.matchAll(/<Pop\b/g)) {
        // A etiqueta vai até o `>` que não está dentro de chaves nem de aspas.
        let [i, chaves, aspa] = [m.index, 0, ''];
        for (; i < t.length; i++) {
          const c = t[i];
          if (aspa) aspa = c === aspa ? '' : aspa;
          else if (c === '{') chaves++;
          else if (c === '}') chaves--;
          else if (c === '"' && !chaves) aspa = c;
          else if (c === '>' && !chaves) break;
        }
        const etiqueta = t.slice(m.index, i);
        const titulo = /\btitulo=(?:"([^"{]+)|\{\s*['"`]([^'"`{$]+))/.exec(etiqueta);
        const nome = titulo?.[1] ?? titulo?.[2] ?? '';
        // `limpo` é menu, sem cabeçalho.
        if (/^(Nov[oa]s?|Criar|Cadastrar|Adicionar)\s/.test(nome) && !/\bcapa=|\{capa\}|\blimpo\b/.test(etiqueta)) {
          achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: `a janela "${nome.trim()}" abre sem foto` });
        }
      }
    }
    return achados;
  },
};

const E_DO_MEDICO = {
  'web/src/cadastro/registro.ts': 'as siglas de todos os conselhos, para ler o registro escrito de qualquer jeito',
  'web/src/documentos/texto.ts': 'exemplo do campo "quem pediu" na psicologia',
  'web/src/faz/entende.ts': 'palavra que a pessoa digita, e que não vira motivo',
  'web/src/pacientes/exames.ts': 'pula a linha do laudo que traz o registro',
};
export const palavraDeUma = {
  nome: 'Palavra de médico em tela de todos',
  conserta: 'a palavra que muda por profissão vem de web/src/areas/palavras.svelte.ts',
  roda(a) {
    const achados = [];
    for (const f of a.acha(FONTE)) {
      if (/^web\/src\/(vitrine|plataforma|areas|abrir|receita|corpo|arcada|infusao)\//.test(f)) continue;
      const t = semComentario(a.le(f));
      for (const m of t.matchAll(/(?<![\p{L}])(?:d?[oa]s? médic[oa]s?|consultório|CRM|enfermeir[oa])(?![\p{L}])/giu)) {
        const i = linhaDe(t, m.index);
        // Lista de conselhos, ou frase que já escolhe a palavra pela área.
        if (/\bpal\.|\b(CRO|CRN|CRP|COREN)\b/.test(t.split('\n')[i - 1])) continue;
        achados.push({ arquivo: f, linha: i, chave: f, texto: `"${m[0]}" aparece também para a nutricionista, a psicóloga e as outras` });
      }
    }
    return menos(achados, E_DO_MEDICO, EU);
  },
};

const DIA_DO_APARELHO = {
  'web/src/p/Plano.svelte': 'no celular do paciente, a refeição de agora é a do relógio dele',
};
export const diaDoAparelho = {
  nome: 'Dia tirado do aparelho',
  conserta: 'o dia da clínica é `sessao.hoje`, e a hora de um instante vem de web/src/nucleo/datas.ts',
  roda(a) {
    const achados = [];
    for (const f of a.acha(FONTE)) {
      if (/^web\/src\/(vitrine|plataforma)\//.test(f)) continue;
      const t = semComentario(a.le(f));
      for (const m of t.matchAll(/new Date\(\)\s*\.(?:toLocale(?:Date|Time)?String|toDateString|toTimeString|getDate|getMonth|getFullYear|getDay|getHours|toISOString\(\)\s*\.(?:slice|split|substring))\b/g)) {
        achados.push({ arquivo: f, linha: linhaDe(t, m.index), chave: f, texto: 'usa o relógio e o fuso do aparelho' });
      }
    }
    return menos(achados, DIA_DO_APARELHO, EU);
  },
};

const FALA_DIRETO = {
  'web/src/nucleo/api.ts': 'é a porta de todos',
  'web/src/nucleo/app.svelte.ts': 'pergunta se há versão nova, sem sessão',
  'web/src/nucleo/envio.ts': 'arquivo grande, em partes, e pedaço de som, que tem fila própria',
  'web/src/nucleo/tropeco.ts': 'conta que a tela quebrou, e não pode depender do que quebrou',
  'web/src/plataforma/console.ts': 'arquivo do painel',
  'web/src/corpo/modelo.ts': 'arquivo do próprio site',
  'web/src/areas/nutricao/corpo/modelo.ts': 'arquivo do próprio site',
  'web/src/nucleo/pecaVelha.ts': 'só pergunta se a página do próprio site responde, antes de recarregar',
  'web/src/areas/animal/corpo/modelo.ts': 'arquivo do próprio site',
};
export const pedidoSolto = {
  nome: 'Pedido fora do núcleo das telas',
  conserta: 'use `api` de web/src/nucleo/api.ts: ela tem prazo, repete com o mesmo id e mostra o erro como a pessoa entende',
  roda(a) {
    const achados = [];
    for (const f of a.acha(FONTE)) {
      if (f.startsWith('web/src/vitrine/')) continue;
      const t = semComentario(a.le(f));
      const m = /(?<![\w.])fetch\(|new XMLHttpRequest\b/.exec(t);
      if (m) achados.push({ arquivo: f, linha: linhaDe(t, m.index), chave: f, texto: 'chama o servidor por conta própria' });
    }
    return menos(achados, FALA_DIRETO, EU);
  },
};
