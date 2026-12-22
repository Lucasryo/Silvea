import type { Dia, Id, Instante } from '../nucleo/tipos';

/** Como o servidor guarda, em `cadastro/src/exames.rs`. `fora` é conta com a faixa do laudo, não opinião. */
export type Fora = 'abaixo' | 'acima' | 'dentro' | null;
export interface Medida { valor: number | null; texto: string | null; faixa_min: number | null; faixa_max: number | null; faixa_texto: string | null; fora: Fora }
export interface Ponto extends Medida { exame_id: Id; feito_em: Dia }
export interface Serie { nome: string; unidade: string | null; pontos: Ponto[] }
export interface Exame {
  id: Id;
  nome: string;
  feito_em: Dia;
  laboratorio: string | null;
  anexo_id: Id | null;
  registrado_por: string;
  registrado_em: Instante;
  retirado_em: Instante | null;
  retirado_motivo: string | null;
  versao: number;
  itens: (Medida & { nome: string; unidade: string | null })[];
}
export type TipoAnexo = 'exame' | 'laudo' | 'foto' | 'documento';
export interface Anexo {
  paciente_id: Id;
  id: Id;
  tipo: TipoAnexo;
  titulo: string;
  feito_em: Dia | null;
  formato: 'pdf' | 'jpg' | 'png' | 'webp';
  tamanho: number;
  enviado_por: Id;
  enviado_por_nome: string;
  enviado_em: Instante;
  excluido_em: Instante | null;
  excluido_motivo: string | null;
  versao: number;
}

/** Uma linha do laudo já separada. Tudo é texto até a pessoa conferir. */
export interface Lido { nome: string; valor: string; texto: string; unidade: string; min: string; max: string; duvida: string }

const N = '\\d{1,3}(?:\\.\\d{3})+(?:,\\d+)?|\\d+(?:[.,]\\d+)?';
/** "5.600" é cinco mil e seiscentos; "5.6" e "5,6" são cinco vírgula seis. */
export function numero(t: string): { v: string; duvida: boolean } {
  const milhar = /^\d{1,3}(\.\d{3})+(,\d+)?$/.test(t);
  return { v: (milhar ? t.replace(/\./g, '') : t).replace(',', '.'), duvida: milhar && !t.includes(',') && t.split('.').length === 2 && t.length === 5 };
}
export const brasileiro = (v: string | number): string => {
  const [i, f] = String(v).split('.');
  return i!.replace(/\B(?=(\d{3})+(?!\d))/g, '.') + (f ? `,${f}` : '');
};
const ENTRE = new RegExp(`(?:de\\s+)?(${N})\\s*(?:a|até|-|–|—)\\s*(${N})`, 'i');
const ATE = new RegExp(`(?:até|<=?|≤|menor(?:\\s+(?:que|do que))?|inferior\\s+a|abaixo\\s+de|máx(?:imo)?\\.?)\\s*(${N})`, 'i');
const DESDE = new RegExp(`(?:>=?|≥|maior(?:\\s+(?:que|do que))?|superior\\s+a|acima\\s+de|desde|mín(?:imo)?\\.?)\\s*(${N})`, 'i');
const UNIDADE = /^\s*(%|[a-zA-Zµμ°º][\wµμ°º³²²]*(?:\/[\wµμ°º³².,²]+)*|(?:mil|milhões)?\s*\/\s*(?:mm³|mm3|µL|uL))/;

const PALAVRA = /^(.{2,60}?)\s*[:\s]\s*((?:não\s+|nao\s+)?(?:reagente|reativo|detectado|detectável|visualizado)|negativo|positivo|normal|ausentes?|presentes?|[ab]{1,2}o?\s*(?:positivo|negativo))\.?$/i;
const emPalavra = (q: RegExpExecArray): Lido => ({ nome: q[1]!.replace(/[\s:]+$/, ''), valor: '', texto: q[2]!.toLowerCase(), unidade: '', min: '', max: '', duvida: '' });
/** "Glicose 98 mg/dL (70 a 99)" vira nome, valor, unidade e faixa. O que não é resultado volta nulo. */
export function leLinha(linha: string): Lido | null {
  const t = linha.replace(/\s+/g, ' ').replace(/\.{3,}|_{3,}/g, ' ').trim();
  if (!t) return null;
  if (/^(jejum|colet|amostra|material|m[eé]todo|data|idade|p[aá]gina|pedido|protocolo|nascimento|nota|obs|crm|telefone|liberado|refer[eê]ncia)/i.test(t)) return null;
  const palavra = PALAVRA.exec(t);
  // "HIV 1 e 2: não reagente": o número é do nome.
  if (palavra && /:\s*$/.test(t.slice(0, t.length - palavra[2]!.length))) return emPalavra(palavra);
  // O primeiro número solto depois do nome é o resultado. "B12" e "T4" são nome.
  const m = new RegExp(`^(.*?[A-Za-zÀ-ú)][\\w)À-ú]*[\\s:;=.-]+)([<>]?)\\s*(${N})(?![\\w])`).exec(t);
  if (m) {
    const nome = m[1]!.replace(/[\s:;=.-]+$/, '').trim();
    let resto = t.slice(m[0].length);
    const u = UNIDADE.exec(resto);
    const solta = u && /^(a|até|de|ref|vr|valor|normal|entre|menor|maior|inferior|superior|acima|abaixo)$/i.test(u[1]!.trim());
    const unidade = u && !solta ? u[1]!.trim() : '';
    if (unidade) resto = resto.slice(u![0].length);
    const entre = ENTRE.exec(resto);
    const ate = entre ? null : ATE.exec(resto);
    const desde = entre || ate ? null : DESDE.exec(resto);
    const r = numero(m[3]!);
    return { nome, valor: m[2] ? '' : r.v, texto: m[2] ? `${m[2] === '<' ? 'menor que' : 'maior que'} ${brasileiro(r.v)}` : '', unidade, min: numero(entre?.[1] ?? desde?.[1] ?? '').v, max: numero(entre?.[2] ?? ate?.[1] ?? '').v, duvida: r.duvida ? `É ${brasileiro(r.v)} mesmo, e não ${m[3]!.replace('.', ',')}?` : '' };
  }
  return palavra ? emPalavra(palavra) : null;
}
/** Primeira linha sem resultado é o nome do exame: "Hemograma". */
export function leLaudo(t: string): { nome: string; itens: Lido[]; sobra: string[] } {
  const itens: Lido[] = [];
  const sobra: string[] = [];
  let nome = '';
  for (const l of t.split('\n')) {
    const x = leLinha(l);
    if (x) itens.push(x);
    else if (l.trim()) {
      if (!nome && !itens.length) nome = l.trim().replace(/[:.]+$/, '').slice(0, 120);
      else sobra.push(l.trim());
    }
  }
  return { nome, itens, sobra };
}

/**
 * Onde o ponto cai na fita: de 0 a 1 é dentro da faixa do laudo, abaixo de 0 e acima de 1 é fora.
 * Cada ponto usa a sua própria faixa, porque muda de um laboratório para outro.
 */
export function naFita(p: Medida): number | null {
  if (p.valor === null) return null;
  const { faixa_min: a, faixa_max: b } = p;
  if (a !== null && b !== null) return b > a ? (p.valor - a) / (b - a) : 0.5;
  if (b !== null) return b ? p.valor / b : 1;
  if (a !== null) return a ? (p.valor - a) / a : 0.5;
  return null;
}
/** Altura do ponto na linha, de 0 (pé) a 100 (topo). A fita ocupa sempre de 30 a 70. Muito longe encosta na borda. */
export function altura(s: Serie): (number | null)[] {
  const f = s.pontos.map(naFita);
  if (f.some((x) => x !== null)) return f.map((x) => (x === null ? null : Math.min(94, Math.max(6, 30 + x * 40))));
  const v = s.pontos.map((p) => p.valor).filter((x) => x !== null);
  const [a, b] = [Math.min(...v), Math.max(...v)];
  return s.pontos.map((p) => (p.valor === null ? null : b > a ? 30 + ((p.valor - a) / (b - a)) * 40 : 50));
}
export const temFaixa = (p: Medida): boolean => p.faixa_min !== null || p.faixa_max !== null;
export function dizFaixa(p: Medida): string {
  if (p.faixa_min !== null && p.faixa_max !== null) return `${brasileiro(p.faixa_min)} a ${brasileiro(p.faixa_max)}`;
  if (p.faixa_max !== null) return `até ${brasileiro(p.faixa_max)}`;
  if (p.faixa_min !== null) return `a partir de ${brasileiro(p.faixa_min)}`;
  return p.faixa_texto ?? '';
}
export const dizValor = (p: Medida): string => (p.valor !== null ? brasileiro(p.valor) : (p.texto ?? ''));

/** O nome do arquivo quase sempre conta o que ele é. "IMG_2034" não conta nada, e volta vazio. */
export function doNome(arquivo: string, imagem: boolean, hoje: Dia): { titulo: string; tipo: TipoAnexo; feito_em: Dia | '' } {
  let t = arquivo.replace(/\.[a-z0-9]{2,5}$/i, '').replace(/[_+]+/g, ' ');
  let feito_em: Dia | '' = '';
  const d = /(\d{4})-(\d{2})-(\d{2})/.exec(t) ?? /(\d{2})[-. ](\d{2})[-. ](\d{4})/.exec(t);
  if (d) {
    const q = d[1]!.length === 4 ? `${d[1]}-${d[2]}-${d[3]}` : `${d[3]}-${d[2]}-${d[1]}`;
    if (!Number.isNaN(Date.parse(q)) && q <= hoje) feito_em = q;
    t = t.replace(d[0], ' ');
  }
  t = t.replace(/\s+/g, ' ').replace(/^[\s-]+|[\s-]+$/g, '');
  if (/^(img|image|foto|photo|scan|digitaliza[cç][aã]o|documento|document|whatsapp image|captura.*|pxl|dsc\w*)?[\s\d().at-]*$/i.test(t)) t = '';
  const tipo = /\b(rg|cnh|cpf|carteir\w*|comprovante|guia|termo|contrato|convenio)\b/i.test(t) ? 'documento' : /laudo|relat[oó]rio|ultrass|resson|tomograf|raio|radiograf/i.test(t) ? 'laudo' : /exame|hemogr|resultado|sangue|urina|glic/i.test(t) || !imagem ? 'exame' : 'foto';
  return { titulo: t ? t[0]!.toUpperCase() + t.slice(1) : '', tipo, feito_em };
}
