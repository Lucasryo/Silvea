import { semAcento } from '../nucleo/texto';

/** Como se escreve com pressa: "1cp 8/8h 7d" vira a frase que a receita sabe ler. Só muda a grafia, e nunca o que foi dito. */
const QUANTO = '(\\d+(?:[.,]\\d+)?|uma?|dois|duas|tr[eê]s|quatro|meio|meia)';
const CURTAS: [string, string][] = [['cps?|cprs?|comps?', 'comprimido'], ['caps?|c[aá]ps?', 'cápsula'], ['gts?', 'gota'], ['amps?', 'ampola']];
const ABREVIADAS = CURTAS.map(([de, para]): [RegExp, string] => [new RegExp(`(?<![\\p{L}\\d.,/])${QUANTO} ?(?:${de})(?![\\p{L}\\d])\\.?`, 'giu'), para]);
const INTEIRAS = 'comprimidos?|c[aá]psulas?|gotas?|ampolas?|sach[eê]s?|adesivos?|suposit[oó]rios?|unidades?|ml|dr[aá]geas?|aplica(?:ç[aã]o|ções)|jatos?|colher(?:es)?';
/** "1/2", "1 e 1/2" e "1/4" antes do que se toma são pedaço dele. "1 1/2" fica como está: pode ser um e meio ou outra coisa. */
const PEDACO = new RegExp(`(?<![\\d.,/])(?<!\\d )(?:(\\d{1,2}) e )?([13])/([24]) ?(?:de (?:um )?)?(${INTEIRAS}|${CURTAS.map(([de]) => de).join('|')})(?![\\p{L}\\d])\\.?`, 'giu');
const POR_INTEIRO = (u: string): string => CURTAS.find(([de]) => new RegExp(`^(?:${de})$`, 'i').test(u))?.[1] ?? u.toLowerCase();
const DE_MULHER = /^(?:c[aá]psula|gota|ampola|unidade|dr[aá]gea|aplica|colher)/i;

/** As horas que dividem o dia em partes iguais. Só elas são intervalo. */
export const divideODia = (n: number): boolean => n >= 1 && n <= 24 && 24 % n === 0;
/** O que vem antes de uma data ou de uma medida: depois disto, "12/12" e "8/8" não são de quantas em quantas horas. */
const NAO_E_HORA = /(?:\b(?:a partir(?: d[eoa])?|desde|ate|dias?|data|em|inici\w*|comec\w*|retorn\w*|volt\w*|exames?|validade|p\.?a\.?|pas|pad|pressao|meta|alvo|mmhg|glicemia|acima de|abaixo de|maior (?:que|do que)|menor (?:que|do que)|passar de)|[<>=≥≤])\s*(?:em|d[eo]|no dia|dia|para|[:=])?\s*$/;
function barra(tudo: string, a: string, b: string, h: string | undefined, onde: number, texto: string): string {
  const n = Number(a), antes = semAcento(texto.slice(0, onde)), depois = texto.slice(onde + tudo.length);
  if (n !== Number(b) || /^\s?\/|^[,.]?\d/.test(depois) || /[\d,./-]$/.test(antes)) return tudo;
  // Com as horas escritas, 48 e 72 também são ritmo. Sem elas, zero na frente é jeito de escrever data.
  if (h ? !(divideODia(n) || n === 48 || n === 72) : !divideODia(n) || n === 1 || a[0] === '0' || b[0] === '0' || NAO_E_HORA.test(antes)) return tudo;
  return h || !/^ ?(?:dias?|semanas?|m[eê]s|meses|min|mg|mcg|ml|gotas?|ui|comprimidos?|%|mmhg)\b|^ ?(?:a|at[eé]) ?\d{1,2}\/\d/i.test(depois) ? `de ${n} em ${n} horas` : tudo;
}
const HORAS = 'h(?:s|rs?|oras?)?';
const BARRA = new RegExp(`(?<![\\d/.,])(?:\\bde )?(\\d{1,2}) ?(?:${HORAS})? ?/ ?(\\d{1,2})(?!\\d)(?: ?(${HORAS})\\b)?`, 'gi');

/** "8/8h", "2 cp", "3x dia": o jeito curto de escrever vira a frase que a receita já sabe ler. */
export function comoSeEscreve(t: string): string {
  let r = t.replace(/ ?([½¼¾])/g, (_, x: string, n: number) => `${/\d$/.test(t.slice(0, n)) ? ' e ' : n ? ' ' : ''}${{ '½': '1/2', '¼': '1/4', '¾': '3/4' }[x]}`)
    .replace(PEDACO, (tudo, mais: string | undefined, a: string, b: string, u: string) => {
      if (a === '3' && b === '2') return tudo;
      const un = POR_INTEIRO(u), meio = b === '2' ? (DE_MULHER.test(un) ? 'meia' : 'meio') : '';
      return meio ? (mais ? `${mais} ${un} e ${meio}` : `${meio} ${un}`) : `${mais ? `${mais} e ` : ''}${a}/4 de ${un}`;
    });
  for (const [de, para] of ABREVIADAS) r = r.replace(de, (_, n: string) => `${n} ${para}${/^(?:1|uma?|mei[oa]|0[.,]\d+)$/i.test(n) ? '' : 's'}`);
  return r
    .replace(BARRA, barra)
    .replace(/\b(?:de )?(\d{1,2}) (em|a cada) (\d{1,2})(?! ?(?:h|dias?|semanas?|mes|gotas?|mg|mcg|ml|ui|min|comprimidos?)|[\d,./])/gi, (tudo, a: string, liga: string, b: string) => (liga === 'em' ? (a === b && divideODia(Number(a)) ? `de ${a} em ${a} horas` : tudo) : divideODia(Number(b)) ? `${tudo} horas` : tudo))
    .replace(/\b(\d{1,2}) em (\d{1,2}) ?hs?\b/gi, '$1 em $2 horas')
    .replace(/(?<![\d/.,-])(\d{1,2}) ?h(?:s|rs?)?\b(?! ?\/)/gi, (_, n: string) => `${n} hora${Number(n) === 1 ? '' : 's'}`)
    .replace(/\bcaps\b\.?/gi, 'cápsulas').replace(/(\d)\.(\d{1,2}) ?(ml|comprimidos?)\b/gi, '$1,$2 $3')
    .replace(/(?<![\d/.,])(\d{1,2}) ?x ?(?:ao |por |no |\/ ?)?d(?:ia)?\b/gi, (_, n: string) => `${n} ${n === '1' ? 'vez' : 'vezes'} por dia`).replace(/\b(\d{1,2}) ?x ?\/ ?sem(?:ana)?\b\.?/gi, (_, n: string) => `${n} ${n === '1' ? 'vez' : 'vezes'} por semana`)
    .replace(/(comprimidos?|c[aá]psulas?|gotas?|ampolas?|ml|mg|mcg|ui|unidades?|jatos?|sach[eê]s?) ?\/ ?d(?:ia)?\b/gi, '$1 por dia').replace(/(?<=\d)(mg|mcg)(?= por dia)/gi, ' $1')
    .replace(/(?<![\d/.,])(\d{1,3}) ?d\b(?!['’])/gi, (_, n: string) => `${n} dia${n === '1' ? '' : 's'}`).replace(/\b(?:s\/n|sn|sos)\b/gi, 'se necessário')
    .replace(/(?<=\d)(ui)\b/gi, ' $1')
    .replace(/(comprimidos?|c[aá]psulas?|gotas?|unidades?|ui|ml|jatos?|ampolas?|dr[aá]geas?) (manh[aã]|tarde|noite|jejum)(?![\p{L}])/giu, (_, u: string, q: string) => `${u} ${{ m: 'de', t: 'à', n: 'à', j: 'em' }[q[0]!.toLowerCase()]} ${q}`)
    .replace(/\s+/g, ' ').trim();
}
