/** Lê a evolução por regras simples. Não decide nada: só aponta a frase e o que dá para adiantar. */
import { remedioSolto, semAcento } from '../nucleo/texto';

export type ChaveParte = 'queixa' | 'exame' | 'conduta' | 'orienta';
/** A evolução é texto livre. Os títulos valem para o que já foi escrito com eles e para quem gosta de separar. */
export const PARTES: { k: ChaveParte; nome: string }[] = [
  { k: 'queixa', nome: 'Queixa' },
  { k: 'exame', nome: 'Exame' },
  { k: 'conduta', nome: 'Conduta' },
  { k: 'orienta', nome: 'Orientações' },
];
export const nomeDa = (k: ChaveParte): string => PARTES.find((p) => p.k === k)!.nome;

export interface Parte { k: ChaveParte; ini: number; fimTitulo: number; corpo: number; fim: number }
/** Acha as partes pelos títulos sozinhos na linha. */
export function partesDe(t: string): Parte[] {
  const l: Parte[] = [];
  for (const m of t.matchAll(/^(Queixa|Exame|Conduta|Orientações)[ \t]*$/gm)) {
    const fimTitulo = m.index + m[0].length;
    l.push({ k: PARTES.find((p) => p.nome === m[1])!.k, ini: m.index, fimTitulo, corpo: Math.min(t.length, fimTitulo + 1), fim: t.length });
  }
  l.forEach((p, i) => (p.fim = l[i + 1]?.ini ?? t.length));
  return l;
}

/** O texto de cada parte. O que ficou solto antes do primeiro título é queixa. */
export function conteudo(t: string): Record<ChaveParte, string> {
  const o: Record<ChaveParte, string> = { queixa: '', exame: '', conduta: '', orienta: '' };
  const p = partesDe(t);
  const solto = t.slice(0, p[0]?.ini ?? t.length).trim();
  for (const x of p) o[x.k] = [o[x.k], t.slice(x.corpo, x.fim).trim()].filter(Boolean).join('\n');
  if (solto) o.queixa = [solto, o.queixa].filter(Boolean).join('\n');
  return o;
}

/** Só espaço e título não é evolução. */
const liso = (t: string): string => t.replace(/\s+/g, ' ').trim();
/** Se o bloco inteiro já está escrito, sem contar espaço e linha a mais. */
export const jaEsta = (texto: string, bloco: string): boolean => liso(texto).includes(liso(bloco));
export const vazia = (t: string): boolean => !Object.values(conteudo(t)).some(Boolean);
/** Para ler: um bloco por título. Sem título, o texto inteiro num bloco só. */
export function blocos(t: string): { k: ChaveParte; nome: string; t: string }[] {
  const c = conteudo(t);
  if (!partesDe(t).length) return c.queixa ? [{ k: 'queixa', nome: '', t: c.queixa }] : [];
  return PARTES.filter((p) => c[p.k]).map((p) => ({ ...p, t: c[p.k] }));
}

/** Troca o texto de uma parte sem mexer nas outras. */
export function poeParte(t: string, k: ChaveParte, novo: string): string {
  const p = partesDe(t).find((x) => x.k === k);
  if (!p) return `${t.trimEnd()}${t.trim() ? '\n\n' : ''}${nomeDa(k)}\n${novo}`;
  return `${t.slice(0, p.fimTitulo)}\n${novo}${p.fim < t.length ? '\n\n' : ''}${t.slice(p.fim)}`;
}
/** Texto livre cresce embaixo. Texto com títulos cresce na parte certa. */
export function juntaParte(t: string, k: ChaveParte, mais: string): string {
  if (!partesDe(t).length) return t.trim() ? `${t}${t.endsWith('\n') ? '' : '\n'}${mais}` : mais;
  const a = conteudo(t)[k];
  return poeParte(t, k, a ? `${a}\n${mais}` : mais);
}

export type Trecho = [de: number, ate: number];
export const lacunas = (t: string): Trecho[] => [...t.matchAll(/_{3,}/g)].map((m) => [m.index, m.index + m[0].length]);
/** A próxima lacuna depois do cursor, dando a volta no fim. */
export function proximaLacuna(t: string, cursor: number, volta = false): Trecho | null {
  const l = lacunas(t);
  if (!l.length) return null;
  if (volta) return [...l].reverse().find((x) => x[1] < cursor) ?? l[l.length - 1]!;
  return l.find((x) => x[0] >= cursor && x[1] !== cursor) ?? l[0]!;
}

export type TipoAchado = 'receita' | 'retorno' | 'corpo' | 'alergia' | 'exame' | 'atestado' | 'encaminha' | 'conta';
export interface Achado {
  chave: string;
  tipo: TipoAchado;
  de: number;
  ate: number;
  titulo: string;
  texto: string;
  /** Dias do retorno ou do atestado. */
  dias?: number;
  regiao?: string;
  lado?: string | null;
  /** O texto não disse o lado: quem atende escolhe. */
  semLado?: boolean;
}

const N: Record<string, number> = {
  um: 1, uma: 1, dois: 2, duas: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, dez: 10, quinze: 15, vinte: 20, trinta: 30, sessenta: 60, noventa: 90,
};
const NUM = `(\\d{1,3}|${Object.keys(N).join('|')})`;
const NEGA = /\b(nao|sem|nem|nega|negou|nenhum|nenhuma|dispenso|suspendo|cancelo|recusa|recusou|evitar)\b/;
const RELATO = /\b(veio|trouxe|teve|recebeu|fez|ultimo|ultima|anterior|ja tem|pede|pediu|quer|perguntou|usava|tomava)\b/;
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
const semRotulo = (f: string): string => f.replace(/^\s*(?:conduta|cd|receita|prescrição)\s*:\s*/i, '');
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
const VERBO = /\b(?:renovo|renovar|prescrevo|prescrever|receito|receitar|inicio|iniciar)\s+(?:o |a |uso de )?([a-z][a-z-]{3,}(?:\s+[a-z](?=\s|$))?(?:\s+\d[\d.,]*\s*(?:mg|mcg|ui|ml|g)\b)?)/;
/** Depois da vírgula, "prescrevo" abre uma frase nova: "nega alergias, prescrevo amoxicilina". */
const RECOMECA = /,\s*(?:(?:e|entao|hoje|por isso)\s+)?(?=(?:renovo|prescrevo|receito|inicio)\s)/g;
/** O que tira o remédio da receita, dito antes ou depois dele. */
const TIRA = /\b(nao|nunca|jamais|evit\w*|suspen\w+|cancel\w+|recus\w+|interromp\w+|parar|paro|parou|retir\w+|deix\w+ de|contraindic\w+|dispens\w+)\b/;
/** Ainda não é decisão: quem atende só está pensando, ou depende de outra coisa. */
const TALVEZ = /\b(se|caso|quando|talvez|consider\w+|avali\w+|discut\w+|pens\w+|cogit\w+|possibilidade|orientad[oa] a)\b/;
/** "Não passar de 4 por dia" e "evitar sol" são jeito de tomar, não recusa do remédio. */
const JEITO_DE_TOMAR = /\b(?:nao|nunca|evitar|sem)\s+(?:(?:passar|ultrapassar|exceder|mastigar|partir|abrir|dirigir|beber|pular|misturar|suspender|interromper|parar)\b|(?:tomar|usar)\s+(?:com|junto|em jejum|antes|depois|mais (?:de|que))\b|(?:o |a )?(?:sol|alcool|bebida\w*|leite|jejum|exposicao)\b)/g;
/** Cuidado que se inicia ou se prescreve e não é remédio. */
const NAO_E_REMEDIO = /^(fisio|psico|fono|terapia|exercici|atividade|caminhada|alongamento|repouso|dieta|hidrata|gelo|compressa|curativo|banho|acompanhamento|tratamento|desmame|investigacao|reabilitacao|oculos|lente|palmilha|receita|atestado|pedido|orientac|medicac|medicament|uso )/;
/** Tudo se inicia, até dor: com esse verbo, só com dose, forma ou hora de tomar. */
const DE_REMEDIO = /\d\s*(?:mg|mcg|ui|ml|g)\b|\b(?:comprimid|capsul|gota|jato|sache|ampola|dragea|pomada|colirio)|\d+ em \d+ h|\d+\/\d+ ?h/;

/** O jeito de tomar acaba onde começa o pedido de exame, o retorno ou o papel: a folha que a pessoa leva não diz "solicito hemograma". */
const FORA_DA_RECEITA = /(?:\s*[,+]\s*(?:e\s+)?|\s+e\s+)(?=(?:solicit\w+|peco|requisit\w+|retorno|retornar|rto|reavali\w+|revejo|encaminh\w+|atestado|afast\w+)\b)/;
const soORemedio = (cru: string): string => cru.slice(0, FORA_DA_RECEITA.exec(semAcento(cru))?.index ?? cru.length);

/** O remédio que a frase manda tomar. A marca no texto e o item da receita saem daqui, para nunca dizerem coisas diferentes. Na dúvida, não vira item. */
function prescrito(t: string, de: number, cru: string, { cabeca, solto: semVerbo }: Acima): { nome: string; ini: number; frase: string } | null {
  if (t[de + cru.length] === '?') return null;
  if (TIRA.test(cabeca) || NEGA.test(cabeca) || RELATO.test(cabeca)) return null;
  const b = semAcento(cru);
  if (b.length !== cru.length) return null;
  for (const ini of [0, ...[...b.matchAll(RECOMECA)].map((m) => m.index + m[0].length)]) {
    const c = b.slice(ini);
    const m = VERBO.exec(c);
    if (!m) continue;
    const antes = c.slice(0, m.index), depois = c.slice(m.index + m[0].length);
    if ([NEGA, TIRA, RELATO, TALVEZ].some((x) => x.test(antes)) || TIRA.test(depois.replace(JEITO_DE_TOMAR, ' '))) continue;
    if (NAO_E_REMEDIO.test(m[1]!) || (m[0].startsWith('inici') && !DE_REMEDIO.test(c.slice(m.index)))) continue;
    const onde = ini + m.index + m[0].length - m[1]!.length;
    return { nome: cru.slice(onde, onde + m[1]!.length).trim(), ini: onde, frase: semRotulo(soORemedio(cru.slice(ini))).trim() };
  }
  // "Ibuprofeno 400 mg de 8 em 8 horas" na linha já é prescrever, mesmo sem o verbo. Com títulos, só na conduta.
  const solto = semVerbo ? remedioSolto(semRotulo(cru)) : null;
  if (solto && VERBO.test(semAcento(solto.nome))) return null;
  const resto = b.replace(JEITO_DE_TOMAR, ' ');
  return solto && !NEGA.test(resto) && !TIRA.test(resto) && !RELATO.test(resto) ? { nome: solto.nome, ini: cru.indexOf(solto.nome), frase: semRotulo(soORemedio(cru)).trim() } : null;
}
/** As frases que viram item quando a receita abre. */
export function remediosDitos(t: string): string[] {
  const n = t.normalize('NFC');
  const acima = leAcima(n);
  return [...n.matchAll(/[^.;!?\n]+/g)].flatMap((f) => prescrito(n, f.index, f[0], acima(f.index))?.frase ?? []);
}
const alta = (t: string): string => (t ? t[0]!.toUpperCase() + t.slice(1) : t);
const numero = (t: string): number => N[t] ?? Number(t);

/**
 * Pula frase negada e relato do passado: "nega dor no joelho" e "trouxe exame" não viram pedido.
 * `marcadas` são as regiões que já estão no corpo; `alergias`, as que a ficha já tem.
 */
export function entende(t: string, marcadas: string[] = [], alergias: string[] = []): Achado[] {
  const r: Achado[] = [];
  const acima = leAcima(t);
  for (const f of t.matchAll(/[^.;!?\n]+/g)) {
    const cru = f[0];
    const b = semAcento(cru);
    // Letra com acento solto muda o tamanho e tiraria o sublinhado do lugar.
    if (b.length !== cru.length) continue;
    const poe = (m: { index: number; 0: string }, a: Omit<Achado, 'chave' | 'de' | 'ate'>): void => {
      const de = f.index + m.index;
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
    const remedio = prescrito(t, f.index, cru, acima(f.index));
    if (remedio) poe({ index: remedio.ini, 0: remedio.nome }, { tipo: 'receita', titulo: 'Abrir a receita', texto: alta(remedio.nome) });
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

export interface Pedaco { t: string; tom: 'texto' | 'titulo' | 'lacuna' | 'achado' | 'feito' }
/** O espelho do texto: corta em título, lacuna, frase entendida e texto corrido. */
export function pedacos(t: string, achados: (Achado & { feito?: boolean })[]): Pedaco[] {
  const v: { de: number; ate: number; tom: Pedaco['tom'] }[] = partesDe(t).map((p) => ({ de: p.ini, ate: p.fimTitulo, tom: 'titulo' }));
  for (const [de, ate] of lacunas(t)) v.push({ de, ate, tom: 'lacuna' });
  for (const a of achados) v.push({ de: a.de, ate: a.ate, tom: a.feito ? 'feito' : 'achado' });
  v.sort((x, y) => x.de - y.de);
  const o: Pedaco[] = [];
  let p = 0;
  for (const x of v) {
    if (x.de < p) continue;
    if (x.de > p) o.push({ t: t.slice(p, x.de), tom: 'texto' });
    o.push({ t: t.slice(x.de, x.ate), tom: x.tom });
    p = x.ate;
  }
  // Sem este espaço invisível a última linha vazia não ganha altura.
  o.push({ t: `${t.slice(p)}\u200b`, tom: 'texto' });
  return o;
}

/** A barra que a pessoa abriu com `/`: onde começa e o que já digitou. */
export function barraEm(t: string, cursor: number): { de: number; ate: number; busca: string } | null {
  const m = /(^|\s)\/([^\s/]*)$/.exec(t.slice(0, cursor));
  return m ? { de: cursor - m[2]!.length - 1, ate: cursor, busca: m[2]! } : null;
}

const PEDIDO: Partial<Record<Achado['tipo'], string>> = { retorno: 'Retorno', atestado: 'Atestado', receita: 'Receita de', exame: 'Pedido de', alergia: 'Registrar alergia a' };
const emFalta = (a: Achado): string => `${PEDIDO[a.tipo] ?? `${a.titulo}:`} ${a.texto[0]!.toLowerCase()}${a.texto.slice(1)}`;
export interface Falta { tipo: 'lacuna' | 'texto' | 'receita' | 'achado' | 'ficha' | 'ia'; texto: string; acao: string; impede: boolean; /** Por que segura, ou o que ainda falta nela. */ porque?: string; /** Qual ficha, quando é uma. */ id?: string }
/** O que falta para encerrar, na ordem em que importa. Impedem a folha vazia e a ficha preenchida que ninguém guardou: depois de encerrar ela se perderia. */
export function faltas(t: string, pendentes: Achado[], rascunhos = 0, folha = 'Receita', fichas: { id: string; nome: string; falta: string }[] = [], semContar = false): Falta[] {
  const l: Falta[] = [];
  const n = lacunas(t).length;
  if (vazia(t)) l.push({ tipo: 'texto', texto: 'Evolução em branco', acao: 'Escrever', impede: true, porque: 'Sem ela não dá para encerrar' });
  for (const x of fichas) l.push({ tipo: 'ficha', id: x.id, texto: `${x.nome} sem guardar`, acao: x.falta ? 'Abrir' : 'Guardar', impede: true, porque: x.falta || 'Preenchida, e ainda fora do prontuário' });
  if (n) l.push({ tipo: 'lacuna', texto: n === 1 ? '1 lacuna no texto' : `${n} lacunas no texto`, acao: 'Completar', impede: false });
  if (rascunhos) l.push({ tipo: 'receita', texto: `${folha} sem assinar`, acao: 'Abrir', impede: false });
  const a = pendentes.filter((x) => x.tipo !== 'corpo' && x.tipo !== 'conta');
  if (a.length) l.push({ tipo: 'achado', texto: a.length === 1 ? emFalta(a[0]!) : `${a.length} pedidos escritos e não preparados`, acao: 'Ver', impede: false });
  if (semContar) l.push({ tipo: 'ia', texto: 'Contar que a IA ajudou', acao: 'Contei', impede: false, porque: 'O Conselho Federal de Medicina pede que o paciente saiba' });
  return l;
}
