/** Lê a evolução por regras simples. Não decide nada: só aponta a frase e o que dá para adiantar. */
import { semAcento } from '../nucleo/texto';
import { leFrase, NEGA, RELATO, TIRA, type Lida, type Prova } from '../receita/separa';
import { partesDe, type Achado } from './evolucao';

export { prontos } from '../receita/separa';

const N: Record<string, number> = {
  um: 1, uma: 1, dois: 2, duas: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, dez: 10, quinze: 15, vinte: 20, trinta: 30, sessenta: 60, noventa: 90,
};
const NUM = `(\\d{1,3}|${Object.keys(N).join('|')})`;
const LUGARES: [RegExp, string, boolean][] = [
  [/\bjoelhos?\b/, 'joelho', true], [/\bombros?\b/, 'ombro', true], [/\bquadril\b/, 'quadril', true], [/\bcoxas?\b/, 'coxa', true],
  [/\bpanturrilhas?\b/, 'panturrilha', true], [/\btornozelos?\b/, 'tornozelo', true], [/\bcotovelos?\b/, 'cotovelo', true], [/\bpunhos?\b/, 'punho', true],
  [/\blombar\b/, 'lombar', true], [/\b(nuca|pescoco)\b/, 'nuca', false], [/\bpeito\b/, 'peito', true], [/\b(barriga|abdome)\b/, 'barriga', false], [/\bvirilha\b/, 'virilha', true],
];
/** "Pedir ao marido que venha junto" e "pedir para ligar" são recado, não exame. */
const NAO_E_EXAME = /^(que|retorno|atestado|avaliacao|parecer|encaminhamento|desculpa|ajuda|para|pra|ao|aos)\b|\bque\b/;
/** "Solicito ressonância, e retorno em 90 dias": a lista de exames acaba onde começa a outra decisão. */
const OUTRA_DECISAO = /(?:\s*[,+]\s*(?:e\s+)?|\s+e\s+)(?=(?:retorno|retornar|rto|reavali\w+|revejo|rever|voltar|atestado|afast\w+|encaminh\w+|prescrev\w+|receit\w+|renov\w+|inici\w+|orient\w+|manter|mantenho|suspend\w+)\b)/;
/** "Se piorar, solicitar tomografia" e "talvez pedir ressonância" ainda não são pedido. */
const DUVIDA = /\b(se|caso|talvez|pens\w+|cogit\w+|consider\w+|discut\w+)\b/;
/** Lista do que a pessoa já toma não é receita nova. */
const TOMA = /\b(em uso|faz uso|usa|usava|toma|tomava|medicacao|medicacoes|medicamentos|remedios)\b/;
interface Acima { /** A última linha que termina em dois-pontos: "Suspender:" vale para a lista toda. */ cabeca: string; /** Dá para ler remédio sem verbo aqui. */ solto: boolean }
/**
 * O que está acima da frase, no mesmo bloco. As frases vêm na ordem do texto, e cada pedaço dele é lido uma vez só:
 * reler o bloco a cada frase trava a digitação de quem escreve ou dita muito sem pular linha.
 */
function leAcima(t: string): (de: number) => Acima {
  const partes = partesDe(t);
  let lido = 0, linha = 0, cabeca = '', toma = false;
  return (de) => {
    const bloco = t.slice(lido, de).lastIndexOf('\n\n');
    if (bloco >= 0) {
      lido = linha = lido + bloco + 1;
      cabeca = '';
      toma = false;
    }
    const novo = t.slice(lido, de);
    toma ||= TOMA.test(semAcento(novo));
    // Só a linha que já acabou pode ser cabeça, e ela entra inteira, com as frases que vieram antes.
    const fim = /^[^]*[\n\r\u2028\u2029]/.exec(novo)?.[0].length;
    if (fim) {
      cabeca = [...semAcento(t.slice(linha, lido + fim)).matchAll(/^.*:[ \t]*$/gm)].pop()?.[0] ?? cabeca;
      linha = lido + fim;
    }
    lido = de;
    return { cabeca, solto: partes.length ? partes.some((x) => x.k === 'conduta' && de >= x.corpo && de < x.fim) : !toma };
  };
}
/** "Prescrevo:", "Receita:", "Iniciar:": o que vem embaixo é para tomar. */
const MANDA = /\b(?:prescrev\w+|prescricao|receit\w+|inici(?:o|ar)|renov\w+)\b[^:]*:\s*$/;
/** Frase da consulta. O ponto de "1.000 mg" e o de "1 cp. de manhã" não acabam com ela. */
const FRASE = /(?:[^.;!?\n]|(?<=\d)\.(?=\d)|(?<=\b(?:cp|cps|cpr|comp|caps|gts|amp))\.(?= ))+/g;
/** As frases do texto, cada uma com os remédios que manda tomar. A marca na margem e o item da receita saem daqui, para nunca dizerem coisas diferentes. */
function* frases(t: string): Generator<{ de: number; cru: string; b: string; remedios: Lida }> {
  const acima = leAcima(t);
  let segue = false;
  for (const { index: de, 0: cru } of t.matchAll(FRASE)) {
    const b = semAcento(cru), { cabeca, solto } = acima(de);
    const fora = t[de + cru.length] === '?' || [TIRA, NEGA, RELATO].some((x) => x.test(cabeca));
    // Depois do ponto e vírgula, a lista que se estava ditando continua.
    const prova: Prova = MANDA.test(cabeca) || (segue && t[de - 1] === ';') ? 'sim' : solto ? 'dose' : 'nao';
    const remedios: Lida = fora ? { itens: [], duvida: [], manda: false } : leFrase(cru, prova, b);
    segue = !fora && (remedios.manda || (prova === 'sim' && remedios.itens.length > 0));
    yield { de, cru, b, remedios };
  }
}
/** O que o texto manda tomar, um por um, e o que ficou em dúvida. */
export function leRemedios(t: string): Pick<Lida, 'itens' | 'duvida'> {
  const l = [...frases(t.normalize('NFC'))].map((x) => x.remedios);
  return { itens: l.flatMap((x) => x.itens), duvida: l.flatMap((x) => x.duvida) };
}
/** A parte da frase que é de cada remédio, como foi escrita. */
export const remediosDitos = (t: string): string[] => [...frases(t.normalize('NFC'))].flatMap(({ cru, remedios }) => remedios.itens.map((x) => cru.slice(x.de, x.ate).replace(/^[\s,]+|[\s,;+]+$/g, '')));
const alta = (t: string): string => (t ? t[0]!.toUpperCase() + t.slice(1) : t);
const numero = (t: string): number => N[t] ?? Number(t);

/**
 * Pula frase negada e relato do passado: "nega dor no joelho" e "trouxe exame" não viram pedido.
 * `marcadas` são as regiões que já estão no corpo; `alergias`, as que a ficha já tem.
 */
export function entende(t: string, marcadas: string[] = [], alergias: string[] = []): Achado[] {
  const r: Achado[] = [];
  for (const { de: inicio, cru, b, remedios } of frases(t)) {
    // Letra com acento solto muda o tamanho e tiraria o sublinhado do lugar.
    if (b.length !== cru.length) continue;
    const poe = (m: { index: number; 0: string }, a: Omit<Achado, 'chave' | 'de' | 'ate'>): void => {
      const de = inicio + m.index;
      const x: Achado = { ...a, de, ate: de + m[0].trimEnd().length, chave: `${a.tipo}:${semAcento(a.texto)}` };
      if (!r.some((q) => q.chave === x.chave)) r.push(x);
    };
    const nega = NEGA.test(b);
    let m: RegExpExecArray | null;
    if ((m = /\b(?:alergia|alergic[oa])\s+(?:a|ao|aos|as|à)\s+([a-z][a-z-]{2,}(?:\s+[a-z]{4,})?)/.exec(b)) && !nega) {
      const i = m.index + m[0].length - m[1]!.length;
      const sub = cru.slice(i, i + m[1]!.length).replace(/\s+(desde|quando|com|e|na|no|em|que).*$/i, '');
      m[0] = m[0].slice(0, m[0].length - m[1]!.length + sub.length);
      if (!alergias.some((q) => semAcento(q).includes(semAcento(sub)) || semAcento(sub).includes(semAcento(q)))) {
        poe(m, { tipo: 'alergia', titulo: 'Registrar alergia', texto: alta(sub) });
      }
    }
    if (!nega && !RELATO.test(b)) {
      if ((m = /\b(solicito|solicitar|solicitado|solicitados|peco|pedir|requisito|requisitar)\s+(.+)$/.exec(b)) && !DUVIDA.test(b.slice(0, m.index))) {
        const ini = m.index + m[0].length - m[2]!.length;
        const acaba = OUTRA_DECISAO.exec(m[2]!)?.index ?? m[2]!.length;
        m[0] = m[0].slice(0, m[0].length - m[2]!.length + acaba);
        m[2] = m[2]!.slice(0, acaba);
        const itens: string[] = [];
        let p = 0;
        for (const q of m[2]!.split(/(\s*,\s*|\s*\+\s*|\s+e\s+)/)) {
          if (!/^(\s*,\s*|\s*\+\s*|\s+e\s+)$/.test(q)) {
            const c = /^(?:(?:os|as|o|a|um|uma|novo|nova|exames?(?: de)?)\s+)*(.*?)(?:\s+(?:para|pois|porque|com|em|antes|ate)\b.*)?$/.exec(q)?.[1] ?? '';
            if (c.length > 2 && !NAO_E_EXAME.test(c)) {
              const i = ini + p + q.indexOf(c);
              itens.push(alta(cru.slice(i, i + c.length)));
            }
          }
          p += q.length;
        }
        if (itens.length) poe(m, { tipo: 'exame', titulo: 'Pedir exame', texto: itens.join(', ') });
      }
      if ((m = /\b(?:encaminho|encaminhar|encaminhado|encaminhada)\b.*?\b(?:ao|para o|para a|para|a)\s+([^\s,][^,]*)/.exec(b))) {
        const i = m.index + m[0].length - m[1]!.length;
        poe(m, { tipo: 'encaminha', titulo: 'Encaminhar', texto: alta(cru.slice(i, i + m[1]!.length).trim()) });
      }
      if ((m = new RegExp(`\\b(?:atestado|afastamento|afasto)\\b[^\\d]*?\\b${NUM}\\s+dias?`).exec(b))) {
        const n = numero(m[1]!);
        poe(m, { tipo: 'atestado', titulo: 'Fazer atestado', texto: `De ${n} ${n === 1 ? 'dia' : 'dias'}`, dias: n });
      }
      if ((m = new RegExp(`\\b(?:(?:retorno|retornar|reavaliar|reavalio|reavaliacao|volta|voltar|revejo|rever)\\b.*?\\b(?:em|daqui a)|(?:retorno|rto)\\s*:?)\\s+${NUM}\\s+(dias?|semanas?|mes|meses)`).exec(b))) {
        const n = numero(m[1]!) * (m[2]!.startsWith('sem') ? 7 : m[2]!.startsWith('mes') ? 30 : 1);
        if (n > 0 && n < 400) poe(m, { tipo: 'retorno', titulo: 'Retorno', texto: `Em ${n} ${n === 1 ? 'dia' : 'dias'}`, dias: n });
      }
    }
    for (const x of remedios.itens) poe({ index: x.ini, 0: x.nome.length > x.fim - x.ini ? cru.slice(x.ini, x.fim) : x.nome }, { tipo: 'receita', titulo: 'Abrir a receita', texto: alta(x.nome) });
    if (!nega && /\b(dor|dores|doi|doendo|dolorid[oa])\b/.test(b)) {
      for (const [re, regiao, temLado] of LUGARES) {
        const q = re.exec(b);
        if (!q || marcadas.some((x) => semAcento(x).includes(regiao))) continue;
        const e = /\besquerd/.test(b);
        const lado = !temLado || e === /\bdireit/.test(b) ? null : e ? 'esquerdo' : 'direito';
        poe(q, { tipo: 'corpo', titulo: 'Marcar no corpo', texto: lado ? `${alta(regiao)}, lado ${lado}` : temLado ? `${alta(regiao)}, escolha o lado` : alta(regiao), regiao, lado, semLado: temLado && !lado });
      }
    }
  }
  return r.sort((a, b) => a.de - b.de).filter((x, i, v) => !i || x.de >= v[i - 1]!.ate);
}
