/**
 * Onde começa cada remédio no texto da consulta. Não escolhe palavra: do começo de um até o começo do próximo é tudo dele,
 * letra por letra, também depois do ponto e do ponto e vírgula. O que fala de remédio e não é para tomar sai com o motivo
 * (já usa, parou, é da mãe), e o que tem duas leituras sai como pergunta. A mesma conta mora no servidor, em `cobre.rs`, com
 * as mesmas palavras (`cobre.json`): quem muda uma muda a outra, e `cobre.exemplos.json` confere as duas.
 */
import L from './cobre.json';

export interface Nomes { tem: (nome: string) => boolean; junto: (nomes: string[]) => boolean; nuncaSo: (nome: string) => boolean }
export type Classe = 'usa' | 'parou' | 'nega' | 'outro' | 'alergia' | 'exame' | 'conta' | 'pensou' | 'cita' | 'cuidado' | 'muda' | 'assunto';
export type Porque = 'nao_sei' | 'corrige' | 'de_quem' | 'todos' | 'ou';
export interface Lugar { de: number; ate: number }
export interface Corte extends Lugar { /** Onde o nome está: é o que a consulta sublinha. */ ini: number; fim: number; nome: string; /** O que o papel leva. */ como: string; /** O pedaço inteiro, de `de` até `ate`. */ trecho: string; /** De onde a onde `como` foi copiado. */ leva: Lugar[] }
export interface Fora extends Lugar { classe: Classe; trecho: string; itens: Corte[] }
/** Uma leitura possível: o que entra na receita se a pessoa tocar nela. */
export interface Leitura { rotulo: string; itens: Corte[] }
export interface Pergunta extends Lugar { porque: Porque; trecho: string; itens: Corte[]; leituras: Leitura[] }
export interface Cortado { itens: Corte[]; fora: Fora[]; perguntas: Pergunta[]; /** Começos e fins de pedaço: a receita presa a um deles continua presa. */ cortes: number[]; palavras: Palavra[] }

/* ---------- as palavras ---------- */
type Lista = (w: string) => boolean;
const lista = (v: string[]): Lista => {
  const s = new Set(v.filter((x) => !x.endsWith('*'))), r = v.filter((x) => x.endsWith('*')).map((x) => x.slice(0, -1));
  return (w) => s.has(w) || r.some((x) => w.startsWith(x));
};
const P = Object.fromEntries(Object.entries(L).filter(([, v]) => Array.isArray(v)).map(([k, v]) => [k, lista(v as string[])])) as Record<Exclude<keyof typeof L, '_' | 'troca_palavra'>, Lista>;
const TROCA: Record<string, string> = L.troca_palavra;
const NUMERO: Record<string, number> = {
  um: 1, uma: 1, dois: 2, duas: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, nove: 9, dez: 10, doze: 12, quinze: 15, vinte: 20, trinta: 30, quarenta: 40, cinquenta: 50, sessenta: 60,
  setenta: 70, oitenta: 80, noventa: 90, cem: 100, cento: 100, duzentos: 200, duzentas: 200, trezentos: 300, quatrocentos: 400, quinhentos: 500, quinhentas: 500, seiscentos: 600, setecentos: 700, oitocentos: 800, novecentos: 900, mil: 1000,
};
/** "Dip 1 g" é dipirona; "DIP leve" é doença. "Vit D" e "ac fólico" vêm antes do resto do nome. */
const CURTO = (w: string): boolean => w.length === 3 && w !== 'vit';
const FRACAO: Record<string, string> = { '½': '0.5', '¼': '0.25', '¾': '0.75' };

/** Uma palavra, um número ou um sinal que muda o sentido. */
export interface Palavra extends Lugar {
  t: string; num: boolean; /** O que há entre a de antes e esta, sem os espaços. */ s: string;
  /** Começa frase, linha, bloco. */ fr: boolean; li: boolean; bl: boolean;
  /** Rótulo ou marca de lista: não é de remédio nenhum. */ rot: boolean; /** Escrita com maiúscula. */ alta: boolean;
}
const plano = (c: string): string => (c < '\u0080' ? c.toLowerCase() : c.toLowerCase().normalize('NFD')[0]!);
export const numero = (t: string): string => {
  const x = (/^\d{1,3}(?:\.\d{3})+(?:,\d+)?$/.test(t) ? t.replace(/\./g, '') : t).replace(/,/g, '.').replace(/^0+(?=\d)/, '');
  return x.includes('.') ? x.replace(/0+$/, '').replace(/\.$/, '') : x;
};
export function palavras(t: string): Palavra[] {
  const r: Palavra[] = [];
  let sep = '';
  for (let i = 0; i < t.length; ) {
    const c = t[i]!, de = i;
    if (/\p{L}/u.test(c)) {
      while (i < t.length && /[\p{L}\p{M}]/u.test(t[i]!)) i++;
      r.push(nova(t, de, i, [...t.slice(de, i)].map(plano).join('').replace(/[\u0300-\u036f]/g, ''), false, sep, r));
    } else if (/[0-9]/.test(c)) {
      while (i < t.length && (/[0-9]/.test(t[i]!) || (/[.,]/.test(t[i]!) && /[0-9]/.test(t[i + 1] ?? '')))) i++;
      r.push(nova(t, de, i, numero(t.slice(de, i)), true, sep, r));
    } else if (/[½¼¾%<>≤≥]/.test(c)) {
      i++;
      r.push(nova(t, de, i, FRACAO[c] ?? c, c in FRACAO, sep, r));
    } else {
      i++;
      // O traço com espaço dos dois lados separa; o de "10-20" não.
      sep += /[-\u2013\u2014]/.test(c) && /\s/.test(t[i - 2] ?? ' ') && /\s/.test(t[i] ?? ' ') ? '\u2014' : c;
      continue;
    }
    sep = '';
  }
  return r;
}
/** "5-FU", "5-ASA": o número é do nome, não da lista. */
const CINCO = (w: string): boolean => w === 'fu' || w === 'asa';
function nova(t: string, de: number, ate: number, w: string, num: boolean, sep: string, antes: Palavra[]): Palavra {
  sep = sep.replace(/\r\n?|[\u2028\u2029]/g, '\n');
  const a = antes.at(-1), linhas = (sep.match(/\n/g) ?? []).length, alta = /\p{Lu}/u.test(t[de]!), s = sep.replace(/[^\S\n]+/g, '');
  // "1. Dipirona", "2) Losartana": o número é da lista.
  const marca = Boolean(a?.num && (a.li || !antes[1] || /[:;.(]/.test(a.s) || (/^[.)]/.test(s) && antes.some((x) => x.rot && x.num && Number(x.t) === Number(a.t) - 1))) && /^[.)º°-]/.test(s) && !/^-\d/.test(s + w) && Number(a.t) < 31 && Number.isInteger(Number(a.t)) && !num && !(a.t === '5' && s === '-' && CINCO(w)));
  if (marca) a!.rot = true;
  const ponto = s.includes('.') && !(s === '.' && a && P.abrevia(a.t) && !alta && !linhas) && !(s === '.' && sep === '.' && !alta && !P.condicoes(w) && (w.length < 3 || /^[a-cefi-z]?$/.test(a?.t ?? '')));
  return { t: w, num, de, ate, s, fr: !a || linhas > 0 || /[;!?]/.test(s) || ponto || marca, li: !a || linhas > 0 || (marca && a.li), bl: linhas > 1, rot: false, alta };
}

/* ---------- os rótulos ---------- */
type Parte = 'solta' | 'conduta' | 'orienta' | 'usa' | 'conta' | 'alergia' | 'parou' | 'nega' | 'exame' | 'pensou' | 'outro';
const ROTULO: [Parte, string][] = [
  ['usa', 'medicamentos em uso|medicacoes em uso|medicacao em uso|remedios em uso|remedio em uso|meds em uso|med em uso|muc|mua|em uso|em uso de|uso atual|uso previo|usos|em uso continuo|medicacao de uso continuo|medicacoes de uso continuo|medicamentos de uso continuo|remedios de uso continuo|uso cronico|faz uso|faz uso de|medicacao atual|medicacoes atuais|medicacao habitual|medicacao previa|medicacoes previas|remedios que toma|o que toma|ja usa|ja toma|toma|usa|manter|mantenho|mantidos|mantido|sem mudancas|sem mudanca|sem alteracoes|sem alteracao|mesma medicacao em uso'],
  ['conta', 'hma|hda|qp|qpd|hpp|hp|ap|am|hf|hfam|af|ef|exame fisico|exame|exames|lab|labs|laboratorio|s|o|a|subjetivo|objetivo|avaliacao|hd|id|impressao|hipotese|hipoteses|hipotese diagnostica|historia|antecedentes|antecedentes pessoais|ros|anamnese|evolucao|resultados|ja usou|usou|tratamento previo|tratamentos previos|queixa'],
  ['outro', 'medicacoes da familia|medicacao da familia|medicamentos da familia|remedios da familia|medicacoes da mae|medicacoes do pai'],
  ['alergia', 'alergia|alergias|ram|rams|alergico a|alergica a|alergias medicamentosas|reacoes adversas|reacao adversa'],
  ['conduta', 'cd|cds|conduta|condutas|plano|p|receita|receituario|rx|rp|prescricao|prescrevo|prescrito|uso oral|uso interno|uso externo|uso topico|uso ocular|uso nasal|uso inalatorio|uso injetavel|uso vaginal|mesma medicacao|mesmas medicacoes|mesma receita|repito receita|repito a receita|repito|renovo|renovo receita|renovo a receita|renovacao|renovacao de receita|iniciar|inicio|tratamento|orientacoes|conduta e orientacoes'],
];
const ROTULOS = new Map<string, Parte>(ROTULO.flatMap(([k, v]) => v.split('|').map((x): [string, Parte] => [x, k])));
/** Sozinho na linha, ou com o texto logo depois, também é rótulo. */
const SEM_DOIS = new Set(['cd', 'rx', 'rp', 'conduta', 'receita', 'muc', 'prescricao', 'receituario']);
/** Os títulos das notas antigas, sozinhos na linha. */
const TITULO: Record<string, Parte> = { queixa: 'conta', exame: 'conta', orientacoes: 'orienta' };
/** De que parte da consulta é cada palavra. */
function partes(T: Palavra[]): { parte: Parte[]; conduta: number } {
  const parte: Parte[] = [];
  let base: Parte = 'solta', agora: Parte = 'solta', soNaLinha = false, conduta = -1, cabeca = -1;
  for (let i = 0; i < T.length; i++) {
    const x = T[i]!;
    if (x.li && soNaLinha) [agora, soNaLinha] = [base, false];
    // A linha em branco acaba com a lista, menos a que vem logo depois da cabeça.
    if (x.bl && agora !== base && i !== cabeca) agora = base;
    let k = 0, qual: Parte | undefined;
    const uma = x.t.length === 1 && x.alta && T[i + 1]?.s.startsWith(':');
    if (x.fr || uma || T[i - 1]?.rot) for (k = 5; k > 0; k--) {
      const v = T.slice(i, i + k), d = T[i + k];
      if (v.length < k || v.some((y, n) => n > 0 && (y.fr || /[,:(]/.test(y.s)))) continue;
      const nome = v.map((y) => y.t).join(' ');
      qual = ROTULOS.get(nome);
      // Uma letra só é parte do SOAP, e vem em maiúscula.
      if (qual && nome.length === 1 && !x.alta) qual = undefined;
      const so = x.li && (!d || d.li), dois = d?.s.startsWith(':');
      if (!dois && so && TITULO[nome]) { qual = TITULO[nome]; break; }
      if (qual && (dois || (SEM_DOIS.has(nome) && x.li && (!d || !d.fr || d.li)) || (k > 1 && so))) break;
      qual = undefined;
    }
    if (qual) {
      for (let n = i; n < i + k; n++) [T[n]!.rot, parte[n]] = [true, qual];
      const d = T[i + k], naLinha = Boolean(d && !d.li);
      if (d) d.fr = true;
      cabeca = i + k;
      if (qual === 'conduta') [base, agora, soNaLinha] = ['conduta', 'conduta', false];
      else [agora, soNaLinha] = [qual, naLinha];
      if (qual === 'conduta' && conduta < 0) conduta = i;
      i += k - 1;
      continue;
    }
    parte[i] = agora;
    // "Suspender:" e a lista embaixo.
    const d = T[i + 1];
    if (d?.li && d.s.startsWith(':')) {
      let [st] = anda(T, comecoDaFrase(T, i), i + 1, 'solta');
      // "Suspender hoje. Estes dois:": a cabeça é a linha inteira.
      if (st === 'solta') { let h = i; while (h > 0 && !T[h]!.li) h--; const [l] = anda(T, h, i + 1, 'solta'); if (l === 'parou' || l === 'nega') st = l; }
      if (st !== 'solta') [agora, soNaLinha, cabeca] = [st === 'manda' || st === 'fraco' ? 'conduta' : (st as Parte), false, i + 1];
    }
  }
  return { parte, conduta };
}
const comecoDaFrase = (T: Palavra[], i: number): number => { while (i > 0 && !T[i]!.fr) i--; return i; };

/* ---------- o que a frase vem dizendo ---------- */
type Fala = Parte | 'manda' | 'fraco' | 'troca';
/** Anda da palavra `a` até antes de `b`. Devolve o que se vem dizendo, onde se disse, e se é de outra pessoa. */
function anda(T: Palavra[], a: number, b: number, de: Fala, onde = -1, parente = false): [Fala, number, boolean] {
  let st = de;
  for (let j = a; j < b; j++) {
    const w = T[j]!.t, p = T[j - 1]?.t ?? '', pp = T[j - 2]?.t ?? '', livre = !T[j]!.fr;
    if (T[j]!.num || T[j]!.rot) continue;
    const nega = livre && (P.nega(p) || (P.nega(pp) && !T[j - 1]!.fr && !P.manda(p) && /^(?:foi|vou|quero|e|se|me|deve|devo|pode|precisa|necessario|ha|houve|iniciei|achei|faz|fez|esta|mais|quis|quer|aceita|aceitou|deseja|consegue|conseguiu)$/.test(p)));
    const poe = (x: Fala): void => { st = x; onde = j; };
    if (P.parente(w) && !P.parente_conta(T[j + 1]?.t ?? '') && !/^(?:para|pra|a|oriento|orientei)$/.test(p)) { parente = true; continue; }
    if (nega && P.nao_deu(w)) poe('parou');
    else if (nega && (P.manda(w) || P.usa(w) || P.conta(w) || w === 'uso' || w === 'necessario')) poe('nega');
    else if (P.nega_verbo(w)) poe('nega');
    else if (P.alergia(w) || (/^reac(?:ao|oes)$/.test(w) && /^(?:a|ao|aos|alergic[ao]s?|advers[ao]s?|com)$/.test(T[j + 1]?.t ?? ''))) poe('alergia');
    else if (P.troca(w)) poe('troca');
    else if (st === 'troca' && P.por(w)) poe('manda');
    else if (/^(?:lugar|vez)$/.test(w) && /^(?:no|em)$/.test(p) && /^d[eoa]s?$/.test(T[j + 1]?.t ?? '')) poe('parou');
    // "Suspender se a pressão cair" é jeito de tomar, não é parar agora.
    else if (P.para(w)) poe(/(?:er|ar|pare|am|a)$/.test(w) && !/[ao]d[ao]$/.test(w) && (/^(?:se|caso|depois|apos|ate|quando)$/.test(p) && st !== 'solta' || P.condicoes(T[j + 1]?.t ?? '') || /^(?:em|apos|depois|ao|antes)$/.test(T[j + 1]?.t ?? '')) ? st : 'parou');
    else if (w === 'uso') { if (/^(?:em|faz|fazendo|continua|segue|fazia|fez)$/.test(p) || (T[j + 1]?.t === 'continuo' && T[j + 2]?.t === 'de' && livre === (p === 'em'))) poe(/^f(?:azia|ez)$/.test(p) ? 'conta' : 'usa'); }
    else if (P.usa(w)) { if (!(w === 'continuo' || w === 'continua') || (p !== 'uso' && T[j + 1] && !T[j + 1]!.fr && !/[,;)]/.test(T[j + 1]!.s))) poe(p === 'parar' || p === 'de' && /^par/.test(pp) ? 'parou' : 'usa'); }
    else if (/^(?:tomar|usar|uso)$/.test(w) && (/^(?:apos|ao)$/.test(p) || (p === 'de' && /^(?:depois|antes)$/.test(pp)))) poe('conta');
    else if (P.manda(w) && !(livre && /^receitas?$/.test(w))) {
      const fraco = P.manda_fraco(w), antes = st;
      // "Talvez iniciar", "não usar": quem decide é a palavra de antes. "Mantenho X e inicio Y": são duas decisões.
      if (/(?:ar|er|ir)$/.test(w) && (antes === 'pensou' || (antes === 'nega' && onde >= j - 3))) continue;
      if (/(?:ad|id|it)[oa]s?$/.test(w) && antes === 'conta' && onde >= j - 2) continue;
      poe(fraco ? 'fraco' : 'manda');
    } else if (P.pensou(w)) poe('pensou');
    else if (P.exame(w)) poe('exame');
    else if (P.conta(w)) { if (!(w === 'apos' && /^(?:manda|fraco|solta|usa)$/.test(st))) poe('conta'); }
    else if (w === 'sem' && !T[j]!.fr) poe('nega');
    else if (w === 'em' && T[j + 1]?.t === 'uso') continue;
  }
  return [st, onde, parente];
}

/* ---------- o que se mede ---------- */
const Vazia: Palavra = { t: '', num: false, s: '\n', fr: true, li: true, bl: true, rot: false, alta: false, de: 0, ate: 0 };
class Regua {
  constructor(readonly T: Palavra[], readonly n: Nomes) {}
  /** Números e sinais de `a` até antes de `b`. */
  escrito(a: number, b: number): string { return this.T.slice(a, b).map((x) => x.s + x.t).join(''); }
  w(i: number): string { return this.T[i]?.t ?? ''; }
  x(i: number): Palavra { return this.T[i] ?? Vazia; }
  /** O número que começa aqui, escrito em algarismo ou por extenso. Devolve onde acaba. */
  valor(i: number): number {
    if (this.x(i).num) return i + 1;
    let j = i;
    while (this.w(j) in NUMERO && (j === i || !this.x(j).fr)) j += this.w(j + 1) === 'e' && this.w(j + 2) in NUMERO && NUMERO[this.w(j)]! >= 20 && NUMERO[this.w(j)]! > NUMERO[this.w(j + 2)]! ? 2 : 1;
    return j > i ? j : 0;
  }
  quanto(i: number): number { return this.x(i).num ? Number(this.w(i)) : (NUMERO[this.w(i)] ?? 0); }
  /** "500 mg", "875/125 mg", "1,2 milhão UI", "250 mg/5 ml", "50": o tamanho. 0 se não há. `-1`: é por quilo ou por dia. */
  tamanho(i: number, insulina: boolean): number {
    let j = i + (this.w(i) === 'de' ? 1 : 0);
    if (this.x(j).fr && j > 0 && !this.T[j - 1]?.rot) return 0;
    if (/[,;(]/.test(this.x(j).s) && !(this.x(j).s === ',' && P.massas(this.w(j + 1)) && !P.doses(this.w(j + 1)))) return 0;
    const v = this.valor(j);
    if (!v) return 0;
    const extenso = !this.x(j).num;
    let k = v, milhar = false;
    if (P.milhares(this.w(k)) && !this.x(k).s) { k++; milhar = true; }
    if (this.w(k) === 'de' && milhar) k++;
    if (P.massas(this.w(k)) && !/[,;/]/.test(this.x(k).s) && !(extenso && this.w(k).length < 4)) {
      if (insulina && /^(?:ui)$/.test(this.w(k))) return 0;
      const d = this.x(k + 1);
      if (d.s === '/' && /^(?:kg|m|dia|d|dl|sem|semana|h|hora)$/.test(d.t)) return -1;
      if (d.s === '/' && d.num && /^(?:ml|g|dose|gota|jato|l)$/.test(this.w(k + 2))) return k + 3;
      if (d.s === '/' && /^(?:ml|g|dose|gota|jato|l)$/.test(d.t)) return k + 2;
      if (/^[/+]$/.test(d.s) && d.num) {
        const f = P.massas(this.w(k + 2)) ? k + 3 : k + 2;
        return this.x(f).s === '/' && this.w(f + 1) === 'ml' ? f + 2 : f;
      }
      return k + 1;
    }
    if (milhar) return k;
    const a = this.quanto(j), d = this.x(v);
    if (!extenso && (d.s === '/' || d.s === '+') && d.num) {
      const b = Number(d.t), fim = P.massas(this.w(v + 1)) && !this.x(v + 1).s ? v + 2 : v + 1;
      if (d.s === '+' || (a !== b && (P.massas(this.w(v + 1)) && !this.x(v + 1).s || this.dose(v + 1) > 0 || a >= 32 || b >= 32 || d.t.includes('.') || this.w(j).includes('.')) && !/^(?:h|hs|x)$/.test(this.w(v + 1)) && this.x(v + 1).s !== '/')) return fim;
      return 0;
    }
    if (d.s === '/' || (d.s === '-' && d.num) || (P.doses(d.t) && !(d.t === 'dose' && this.w(v + 1) === 'unica')) || (P.tempos(d.t) && !(d.t === 'noite' && Number(this.w(j)) > 1)) || /^(?:x|vez|vezes|cada|de|kg|cm|bpm|mmhg|anos?|litros?|l|pontos|aninhos)$/.test(d.t) || (d.t === 'em' && this.valor(v + 1) > 0) || (d.t === 'a' && /^(?:cada|\d+)$/.test(this.w(v + 1)))) return 0;
    if (extenso) return a >= 25 && !d.fr && (d.t in NUMERO || d.num || /^(?:a|ao|pela|de)$/.test(d.t)) ? v : 0;
    return a >= 10 || this.w(j).includes('.') ? v : 0;
  }
  /** De quanto em quanto tempo. */
  ritmo(i: number): number {
    const a = this.x(i), b = this.x(i + 1), c = this.x(i + 2);
    if (a.num && b.s === '/' && b.num && Number(a.t) <= 24 && (a.t === b.t || (/^(?:h|hs)$/.test(c.t) && Number(b.t) <= 24))) return /^(?:h|hs|hr|hrs|horas)$/.test(c.t) ? i + 3 : i + 2;
    if (a.num && /^(?:h|hs|horas)$/.test(b.t) && c.s === '/' && c.num) return i + (/^(?:h|hs|horas)$/.test(this.w(i + 3)) ? 4 : 3);
    if (a.num && b.num && b.s === '-' && c.num && c.s === '-' && Number(a.t) <= 4 && Number(b.t) <= 4 && Number(c.t) <= 4) return i + 3;
    const v = this.valor(i);
    if (v && this.w(v) === 'em' && this.valor(v + 1) && P.tempos(this.w(this.valor(v + 1)))) return this.valor(v + 1) + 1;
    if (v && this.w(v) === 'em' && this.valor(v + 1) && this.w(v + 1) === this.w(i)) return this.valor(v + 1);
    if (v && /^(?:x|vez|vezes)$/.test(this.w(v)) && !(this.w(v) === 'x' && this.x(v + 1).num && this.x(v).ate === this.x(v + 1).de)) {
      let k = v + 1;
      if (/^(?:ao|por|na|no|a|p|cada)$/.test(this.w(k)) && !this.x(k).fr) k++;
      return P.tempos(this.w(k)) && !this.x(k).fr ? k + 1 : v + 1;
    }
    if (a.t === 'cada') { const u = this.valor(i + 1) || i + 1; if (P.tempos(this.w(u)) || P.momentos(this.w(u))) return u + 1; }
    if (/^(?:por|ao|a)$/.test(a.t) && /^(?:dia|semana|mes)$/.test(b.t) && !b.fr) return i + 2;
    if (a.s.endsWith('/') && /^(?:dia|d|sem|semana|mes)$/.test(a.t)) return i + 1;
    return 0;
  }
  /** "1 comprimido", "meio cp", "2 jatos", "dose única". */
  dose(i: number): number {
    const a = this.x(i), b = this.x(i + 1);
    if (a.t === 'du' || (a.t === 'dose' && /^unica?$/.test(b.t))) return a.t === 'du' ? i + 1 : i + 2;
    if (/^(?:meio|meia|metade)$/.test(a.t)) return P.doses(b.t) ? i + 2 : 0;
    if (a.num && b.s === '/' && b.num && Number(b.t) <= 4 && Number(a.t) < Number(b.t)) return P.doses(this.w(i + 2)) ? i + 3 : 0;
    const v = this.valor(i);
    return v && P.doses(this.w(v)) && !this.x(v).fr && !/[,;:]/.test(this.x(v).s) ? v + 1 : 0;
  }
  /** "por 7 dias", "14 dias", "uso contínuo". */
  prazo(i: number): number {
    if (this.w(i) === 'uso' && this.w(i + 1) === 'continuo') return i + 2;
    const v = this.valor(i);
    if (!v || !P.prazos(this.w(v)) || this.x(v).fr || this.x(v).s) return 0;
    return /^(?:ha|a|faz|aos|ultimos|dos|cada|em|apos|daqui|dia|dias)$/.test(this.w(i - 1)) || this.x(i).s === '/' ? 0 : v + 1;
  }
  tem(a: number, b: number): { dose: boolean; ritmo: boolean; prazo: boolean; quando: boolean; cond: boolean; algo: boolean } {
    const r = { dose: false, ritmo: false, prazo: false, quando: false, cond: false, algo: false };
    for (let i = a; i < b; i++) {
      const livre = !P.sais(this.w(i));
      if (!r.ritmo && this.ritmo(i)) r.ritmo = true;
      if (!r.dose && this.dose(i)) r.dose = true;
      if (!r.prazo && this.prazo(i)) r.prazo = true;
      if (this.w(i) === 'conforme') r.quando = true;
      if (livre && P.momentos(this.w(i)) && !/^contin/.test(this.w(i))) r.quando = true;
      if (/^(?:as|a)$/.test(this.w(i)) && this.x(i + 1).num && /^(?:h|hs|horas)$/.test(this.w(i + 2))) r.quando = true;
      if (P.condicoes(this.w(i))) r.cond = true;
    }
    r.algo = r.dose || r.ritmo || r.prazo || r.quando || r.cond;
    return r;
  }
  /** O nome conhecido mais comprido que começa aqui. */
  sabido(i: number): number {
    const a = this.x(i);
    if ((a.num && !(a.t === '5' && this.x(i + 1).s === '-' && CINCO(this.w(i + 1)))) || a.rot || !a.t) return 0;
    let fim = 0, um = '', dois = '';
    for (let k = i; k < i + 6; k++) {
      const x = this.x(k);
      if (k > i && (x.fr || x.rot || !/^(?:|-|\+|\.)$/.test(x.s))) break;
      const t = TROCA[x.t] && k === i && this.x(k + 1).t && !this.x(k + 1).fr && CURTO(x.t) === this.x(k + 1).num ? TROCA[x.t]! : x.t, junto = k > i && this.x(k - 1).ate === x.de;
      um += k === i ? t : junto ? t : (/[-+]/.test(x.s) ? x.s : ' ') + t;
      dois += k === i ? t : junto ? t : ` ${t}`;
      if ([um, dois].some((n) => (this.n.tem(n) || P.nomes(n) || (P.insulinas(n) && (n !== 'regular' || a.alta))) && n.length > 2)) fim = k + 1;
    }
    return fim;
  }
}

/* ---------- o remédio no texto ---------- */
interface Nome { /** Com o que vem antes: "1 comprimido de", "pomada de". */ q: number; i: number; /** Fim do nome. */ n: number; /** Fim do nome com o tamanho. */ f: number; sabe: boolean; tam: boolean; /** "de 50 para 75": o que era. */ muda: [number, number] | null; comida: boolean; nomes: string[] }
const entre = (r: Regua, i: number, n: number): string => { let t = ''; for (let k = i; k < n; k++) t += (k > i && r.x(k - 1).ate !== r.x(k).de ? ' ' : '') + (k === i ? (TROCA[r.w(k)] ?? r.w(k)) : r.w(k)); return t; };
function qualifica(r: Regua, j: number, ate = 9): number {
  for (let n = 0; n < ate; n++) {
    const x = r.x(j);
    // "Puran T4", "Vitamina D3": a letra e o número são do nome.
    if (x.num && j > 0 && r.x(j - 1).ate === x.de && r.w(j - 1).length < 3 && !P.massas(r.w(j - 1))) { j++; continue; }
    if (x.t.length === 1 && !x.fr && !x.s && r.x(j + 1).num && r.x(j + 1).de === x.ate && !P.vias(x.t) && !/^(?:x|a|e|o|h|d)$/.test(x.t)) { j += 2; continue; }
    if (x.fr || x.num || (x.s && x.s !== '-')) break;
    if (x.t === 'de' && P.sais(r.w(j + 1)) && !r.x(j + 1).s) { j += 2; continue; }
    if (P.sais(x.t) || (P.marcas_de(x.t) && (x.t.length > 2 || x.alta || r.x(j + 1).num) && !(P.doses(x.t) && r.dose(j - 1)))) { j++; continue; }
    // "Puran T4", "Vitamina D3", "Ômega 3".
    break;
  }
  return j;
}
/** O tamanho depois do nome, também quando muda: "de 50 para 75 mcg". */
function comTamanho(r: Regua, j: number, ins: boolean): { f: number; tam: boolean; muda: [number, number] | null } {
  const para = (k: number): number => (/^(?:para|pra)$/.test(r.w(k)) ? k + 1 : r.w(k) === 'p' && r.x(k + 1).s === '/' ? k + 1 : 0);
  if (r.w(j) === 'de' && r.valor(j + 1)) {
    let k = r.valor(j + 1);
    if (P.massas(r.w(k))) k++;
    const p = para(k), t = p ? r.tamanho(p, ins) : 0;
    if (t > 0) return { f: t, tam: true, muda: [j, p] };
  }
  const p = para(j), d = p ? r.tamanho(p, ins) : 0;
  if (d > 0) return { f: d, tam: true, muda: [j, p] };
  const t = r.tamanho(j, ins);
  return t > 0 ? { f: t, tam: true, muda: null } : { f: j, tam: false, muda: null };
}
function acha(r: Regua, i: number): Nome | null {
  let p = i;
  const v = r.valor(i);
  const u = r.w(i) === 'metade' && r.w(i + 1) === 'de' ? r.valor(i + 2) : /^(?:meio|meia)$/.test(r.w(i)) ? i + 1 : v;
  if (u && (P.doses(r.w(u)) || P.massas(r.w(u)))) { const k = r.w(u + 1) === 'e' && /^mei[oa]$/.test(r.w(u + 2)) ? u + 3 : u + 1; if (/^d[eo]$/.test(r.w(k))) p = k + 1; }
  if (p === i && r.x(i).num && !r.sabido(i)) return null;
  if (P.sais(r.w(p)) && /^d[eo]$/.test(r.w(p + 1)) && r.sabido(p + 2)) p += r.sabido(p) ? 0 : 2;
  let n = r.sabido(p);
  if (!n && P.formas_de(r.w(p))) {
    const k = p + (/^d[eoa]$/.test(r.w(p + 1)) ? 2 : 1);
    if ((n = r.sabido(k)) && !r.x(k).fr && !r.x(k).s) p = k; else n = 0;
  }
  // "Se vit D < 20": é o que se mediu.
  if (!n || /^[<>≤≥]$/.test(r.w(n))) return null;
  const so = n - p === 1 && P.comida(r.w(p)), ins = P.insulinas(r.w(p));
  let j = qualifica(r, n), nomes = [entre(r, p, n)];
  let m = comTamanho(r, j, ins);
  for (;;) {
    // Dois num remédio só: "losartana + hctz 50/12,5", "amoxicilina com clavulanato".
    const x = r.x(m.f), sinal = /^[+/]$/.test(x.s) || (x.s === '-' && x.de === r.x(m.f - 1).ate + 1 && !r.x(m.f - 1).num && r.sabido(m.f) > 0), cola = !x.s && !x.num && !m.tam && m.f === j, palavra = !sinal && (!x.s && /^(?:com|e)$/.test(x.t));
    // "Formoterol budesonida 12/400", "Diosmina hesperidina 450/50": dois nomes seguidos são um remédio só.
    if (!x.fr && cola && !palavra) {
      const o = r.sabido(m.f), u = o || (QUALQUER(x.t) || x.t.length < 4 ? 0 : m.f + 1), t = u ? comTamanho(r, qualifica(r, u), false) : null;
      if (!t || (!o && !t.tam && !(x.alta && (r.dose(u) || r.ritmo(u))))) break;
      nomes = [...nomes, entre(r, m.f, u)];
      [j, m] = [u, t];
      continue;
    }
    if (x.fr || !(sinal || palavra)) break;
    let k = m.f + (palavra ? 1 : 0);
    if (P.sais(r.w(k)) && /^d[eo]$/.test(r.w(k + 1))) k += 2;
    const o = r.sabido(k);
    if (o) {
      const nome = entre(r, k, o), par = r.n.junto([...nomes, nome]), jj = qualifica(r, o), t = comTamanho(r, jj, false), dual = t.tam && r.x(t.f - 1).num ? /[/+]/.test(r.x(t.f - 1).s) : t.tam && /^[/+]$/.test(r.x(t.f - 2).s);
      const junta = x.t === 'e' && palavra ? par && !m.tam && ([...nomes, nome].some((y) => r.n.nuncaSo(y)) || dual) : palavra ? par && !(m.tam && !t.tam) : !m.tam || (par && t.tam);
      if (!junta) break;
      nomes = [...nomes, nome];
      [j, m] = [jj, { ...t, tam: t.tam || m.tam, muda: t.muda ?? m.muda }];
      continue;
    }
    if (!sinal || m.tam || x.num || x.t.length < 3 && !/^[a-z]$/.test(x.t)) break;
    // "Amoxi+clav 875/125", "dimenidrinato+piridoxina 50/10": o segundo a lista não traz.
    const t = comTamanho(r, qualifica(r, m.f + 1), false);
    if (!t.tam && x.t.length > 1) break;
    nomes = [...nomes, x.t];
    [j, m] = [m.f + 1, t];
  }
  // "Ureia 40" é exame. "Cálcio 500 mg" e "soro 200 ml" são para tomar.
  const comida = so && nomes.length === 1;
  const par = /^\+$/.test(r.x(m.f).s) && r.sabido(m.f);
  if (comida && !par && !(m.tam && !P.massas(r.w(m.f - 1)) === false && (r.w(m.f - 1) !== '%' || P.formas_de(r.w(m.f)) || r.tem(m.f, m.f + 3).ritmo)) && !r.dose(m.f)) return null;
  return { q: i, i: p - (p > i + 1 && /^d[eo]$/.test(r.w(p - 1)) && P.sais(r.w(p - 2)) ? 2 : 0), n: j, f: m.f, sabe: true, tam: m.tam, muda: m.muda, comida, nomes };
}
const QUALQUER = (w: string): boolean => [P.nao_nome, P.cuidado, P.sinais, P.queixas, P.outro, P.manda, P.usa, P.conta, P.para, P.troca, P.nega, P.nega_verbo, P.alergia, P.pensou, P.exame, P.parente, P.corrige, P.cola, P.doses, P.massas, P.vias, P.momentos, P.condicoes, P.acao, P.cronico, P.tempos, P.segue, P.segue_fraco, P.corpo, P.comeca, P.junto_de, P.alheio].some((f) => f(w)) || w in NUMERO;
/** O nome que a lista não tem. Só no começo do pedaço, e com o tamanho ou o jeito de tomar logo depois. */
function novo(r: Regua, i: number, ate: number, mandado: 'nao' | 'fraco' | 'forte'): Nome | null {
  const dentro = P.formas_de(r.w(i)) ? i + (/^d[eo]$/.test(r.w(i + 1)) ? 2 : 1) : i;
  if (dentro > i && !r.x(dentro).fr && !r.x(dentro).s) { const m = novo(r, dentro, ate, mandado); return m && { ...m, q: i }; }
  const a = r.x(i), via = (j: number, e: number): boolean => [...Array(e - j).keys()].some((k) => P.vias(r.w(j + k)) || r.w(j + k) === 'unica');
  if (a.num || a.t.length < 4 && !(a.alta && a.t.length > 2) || QUALQUER(a.t) || P.formas_de(a.t) || (P.comida(a.t) && !r.tem(i + 1, ate).algo)) return null;
  for (let j = i + 1; j <= ate && j - i < 6; j++) {
    const m = comTamanho(r, qualifica(r, j), P.insulinas(a.t)), t = m.tam ? m.f : 0, x = r.x(j);
    const o = r.sabido(j);
    if (o) {
      // "Sacubitril/valsartana 49/51": a lista só conhece o segundo.
      const c = comTamanho(r, qualifica(r, o), false);
      return j === i + 1 && c.tam && (/^[/+]$/.test(x.s) || (!x.s && /\d\/\d/.test(r.escrito(o, c.f)))) ? { q: i, i, n: c.f, f: c.f, sabe: false, tam: true, muda: null, comida: false, nomes: [entre(r, i, j), entre(r, j, o)] } : null;
    }
    if (t > 0) {
      const un = P.massas(r.w(t - 1)) || t - j > 1;
      const q = r.tem(t, Math.min(ate, t + 4));
      return un || m.muda || q.ritmo || q.quando || q.dose ? { q: i, i, n: j, f: t, sabe: false, tam: true, muda: m.muda, comida: false, nomes: [entre(r, i, j)] } : null;
    }
    const d = r.dose(j) || r.ritmo(j) || (x.t === 'de' && (r.dose(j + 1) || r.ritmo(j + 1)));
    // "Vou passar Davi para a Dra. Marina": é gente.
    if (j === i + 1 && mandado !== 'nao' && /^(?:para|pra|pro|ao?)$/.test(x.t) && !r.tem(j, ate).algo) return null;
    if (d && j < ate) {
      const p = r.tem(j, ate);
      return (p.dose && (p.ritmo || p.quando || p.prazo || p.cond || via(j, ate))) || (mandado !== 'nao' && p.algo) || (P.marcas_de(r.w(j - 1)) && p.ritmo) ? { q: i, i, n: j, f: j, sabe: false, tam: false, muda: null, comida: false, nomes: [entre(r, i, j)] } : null;
    }
    if (j >= ate || x.fr || x.num || (x.s && !/^[-+/]$/.test(x.s)) || (x.t.length > 1 && QUALQUER(x.t) && !P.marcas_de(x.t) && x.t !== 'de')) {
      const p = r.tem(j, ate);
      if (!(P.forte(x.t) && a.alta && p.ritmo && p.prazo) && (mandado === 'nao' || (mandado === 'fraco' && !a.alta && !(P.forte(x.t) || p.ritmo)))) return null;
      const n = Math.min(j, i + 2), so = j - i === 1 || P.marcas_de(r.w(i + 1)) ? n : i + 1;
      return { q: i, i, n: so, f: so, sabe: false, tam: false, muda: null, comida: false, nomes: [entre(r, i, so)] };
    }
  }
  return null;
}

/* ---------- o corte ---------- */
type Destino = 'item' | 'ref' | 'pergunta' | Classe;
interface Dito extends Nome { a: number; /** A frase dele. */ b: number; st: Fala; onde: number; parente: boolean; lista: boolean; /** Colado no remédio de antes, e ninguém conhece. */ lado: boolean; /** Onde o pedaço dele começa e acaba. */ de: number; ate: number; desde: number; /** Onde começa o que vai para o papel antes do nome, ou o próprio nome. */ antes: number; destino: Destino; duvida: { porque: Porque; em: number; fim: number } | null; rabo: [number, number] | null }

/** Palavra de outro assunto: exame, sintoma, retorno, história. */
const alheia = (w: string): boolean => [P.alheio, P.sinais, P.queixas, P.outro, P.corta_dentro, P.cuidado, P.exame, P.parente, P.cronico, P.conta, P.alergia, P.pensou, P.nega_verbo].some((f) => f(w));
/** A frase abre com outro assunto: "Retorno em 30 dias", "Sem febre". Palavra alheia no meio não esconde a frase. */
export const deOutro = (v: Palavra[]): boolean => {
  const i = v.findIndex((x) => !P.cola(x.t) && !/^(?:sem|com|em)$/.test(x.t)), w = v[i]?.t ?? '';
  if (P.cuidado(w)) return !v.slice(i + 1).some((x) => P.acao(x.t) || (P.segue(x.t) && !P.condicoes(x.t)));
  return /^neg(?:a|ou|ado)$/.test(w) || (!w.startsWith('efeito') && [P.alheio, P.sinais, P.queixas, P.outro, P.corta_dentro, P.exame, P.parente, P.cronico, P.conta, P.alergia, P.pensou].some((f) => f(w)));
};
/** Começa outra coisa aqui: vírgula, parêntese, "e", "mais". */
const pedaco = (x: Palavra): boolean => x.fr || /[,;:(+•|\u2014]/.test(x.s) || P.liga(x.t);

export function corta(texto: string, n: Nomes): Cortado {
  const t = texto, T = palavras(t), r = new Regua(T, n), { parte, conduta } = partes(T);
  const corrige = (i: number): number => (P.corrige(r.w(i)) ? i + 1 : P.corrige_dois(`${r.w(i)} ${r.w(i + 1)}`) && !r.x(i + 1).fr ? i + 2 : 0);
  const frases: [number, number][] = [];
  for (let i = 0; i < T.length; i++) if (i === 0 || T[i]!.fr) { if (frases.length) frases.at(-1)![1] = i; frases.push([i, T.length]); }
  const semCola = (c: number, e: number): number => { while (c < e && (T[c]!.rot || P.cola(r.w(c)) || P.liga(r.w(c)) || P.manda(r.w(c)) || P.troca(r.w(c)) || P.por(r.w(c)) || (P.liga_dose(r.w(c)) && P.cola(r.w(c + 1))))) c++; return c; };

  /* onde um acaba e o outro começa */
  const outroAssunto = (c: number, e: number, dentro: boolean): '' | 'outro' | 'cuidado' => {
    const h = semCola(c, e);
    if (h >= e) return '';
    const w = r.w(h), resto = (f: Lista): boolean => { for (let k = h; k < e; k++) if (f(r.w(k))) return true; return false; };
    if (P.acao(w) && !P.condicoes(w) && P.outro(r.w(h + 1))) return 'outro';
    if (dentro && !P.cuidado(w)) return P.corta_dentro(w) || P.corta_dentro(r.w(c)) ? 'outro' : '';
    if (P.condicoes(w)) return resto(P.acao) || r.tem(h + 1, e).dose ? '' : resto(P.cuidado) && !dentro ? 'cuidado' : resto(P.outro) ? 'outro' : '';
    if (/^orient/.test(r.w(c)) && /^(?:tomar|usar|aplicar|passar|nao|sobre)$/.test(r.w(c + 1)) && resto(P.momentos)) return '';
    if (/^repet/.test(w) && (P.sinais(r.w(h + 1)) || P.exame(r.w(h + 1)) || P.outro(r.w(h + 1)))) return 'outro';
    if (P.cuidado(w) && !(dentro && !r.tem(h, e).algo && !/^(?:lavag|gelo|compress|diet|fisio|exerc|hidrat)/.test(w))) return 'cuidado';
    if (P.outro(w) || P.exame(w)) return 'outro';
    if (P.sinais(w)) { for (let k = h + 1; k < e; k++) if (r.x(k).num) return 'outro'; }
    return !dentro && P.queixas(w) ? 'outro' : '';
  };
  /** "Início amanhã", "De estômago vazio", "Guardar na geladeira": é o modo de tomar, sem dose nem horário. */
  const modo = (a: number, b: number): boolean => {
    const v = T.slice(a, b), w = r.w(a);
    if (T[a]!.bl || T[a]!.rot || b - a < 2 || b - a > 14 || v.slice(P.comeca(w) ? 1 : 0).some((x) => alheia(x.t) && !P.junto_de(x.t) && x.t !== 'apos')) return false;
    // "Inicio se insônia, naproxeno": aí é o verbo do próximo.
    return (P.comeca(w) && !P.condicoes(r.w(a + 1))) || (/^(?:com|de|em|na|no|ao|sem|sempre|longe|junto)$/.test(w) && v.some((x) => P.junto_de(x.t)));
  };
  /** A frase seguinte ainda fala do mesmo remédio. */
  const continua = (a: number, b: number): boolean => {
    if (modo(a, b)) return true;
    if (T[a]!.bl || T[a]!.rot || b - a > 40 || outroAssunto(a, b, false)) return false;
    if (corrige(a)) return true;
    const w = r.w(a), p = r.tem(a, b), algum = (f: Lista): boolean => { for (let k = a; k < b; k++) if (f(r.w(k))) return true; return false; };
    if (r.dose(a) || r.ritmo(a) || r.prazo(a) || P.vias(w)) return true;
    // "…; ter, qui, sáb, dom meio comprimido": são os outros dias do mesmo remédio.
    if (/^(?:seg|ter|qua|qui|sex|sab|dom|segunda|terca|quarta|quinta|sexta|sabado|domingo)s?$/.test(w) && (p.dose || (a + 1 < b && r.x(a + 1).s === ','))) return true;
    if (P.segue(w)) return P.condicoes(w) ? algum(P.acao) || p.dose || p.ritmo || p.quando || p.prazo || (b - a < 7 && !algum(P.outro)) : p.algo || algum(P.acao) || algum((x) => /^(?:alimento|agua|leite|comida|estomago|sol|alcool|dirigir|rosto|olhos?|intervalo)/.test(x)) || b - a < 5;
    return P.segue_fraco(w) && (p.dose || p.ritmo || p.quando || p.prazo) && !algum(P.sinais) && !algum(P.queixas) && !algum(P.conta);
  };
  /** "Não tomar com álcool e azitromicina…": o começo da frase ainda é do remédio de antes. */
  const cauda = (a: number, c: number): boolean => {
    const w = r.w(a), p = r.tem(a, c), age = [...Array(c - a).keys()].some((k) => P.acao(r.w(a + k)));
    if (T[a]!.bl || T[a]!.rot || outroAssunto(a, c, false)) return false;
    if (modo(a, c)) return true;
    if (!P.segue(w)) return P.segue_fraco(w) && p.dose && (p.ritmo || p.quando || p.prazo);
    return P.condicoes(w) ? age || p.dose : p.algo || (age && c - a > 1) || (/^max/.test(w) && c - a > 1);
  };
  /** Os começos de pedaço entre `a` e `b`. */
  const pedacos = (a: number, b: number): number[] => { const v: number[] = []; for (let k = a; k <= b && k < T.length; k++) if (pedaco(T[k]!) && !(k > a && P.liga(r.w(k - 1)) && !/[,;(]/.test(T[k]!.s))) v.push(k); return v; };
  /* quem está em cada frase, e o que ela vem dizendo */
  const ditos: Dito[] = [];
  let mandava = false;
  for (const [a, b] of frases) {
    const pg = (() => { const d = T[b]; return Boolean(d?.s.startsWith('?')) || (!d && /\?\s*$/.test(t)); })();
    let st: Fala = /^(?:conduta|orienta)$/.test(parte[a]!) ? 'solta' : (parte[a] ?? 'solta'), onde = -1, parente = false, achou = 0;
    const herda: boolean = /;/.test(T[a]!.s) && mandava;
    let noNome: [Fala, number] = [st, onde], ultimo = -1;
    for (let i = a; i < b; ) {
      if (T[i]!.rot) { i++; continue; }
      // "…, não tomar com álcool, e prednisolona": o aviso de um não governa o próximo.
      if (ultimo < 0 && i > a && ditos.length && pedaco(T[i]!) && cauda(a, i)) [st, onde, parente, noNome] = ['solta', -1, false, ['solta', -1]];
      if (ultimo >= 0 && onde >= ultimo && i > onde + 1 && pedaco(T[i]!) && /^(?:nega|parou)$/.test(st)) [st, onde] = noNome;
      const limpo = i === semCola(comecoDoPedaco(T, i, a), b);
      const uso = achou > 0 && P.forte(r.w(onde));
      const forca = onde >= 0 && onde < i && !uso && (st === 'manda' || st === 'fraco' || (st === 'parou' && onde === i - 1) || (/^(?:usa|conta|alergia)$/.test(st) && T[i]!.alta)) && semCola(onde + 1, i) === i ? (/^(?:manda|parou)$/.test(st) && !/^(?:trat|inici)/.test(r.w(onde)) ? 'forte' : 'fraco') : 'nao';
      // "AAS e fulanol por 12 meses": o nome que ninguém conhece, colado no que se conhece, não entra na frase dele.
      const lado = ultimo >= 0 && (i === ultimo ? /[,+]/.test(T[i]!.s) : i === ultimo + 1 && P.liga(r.w(ultimo))) && /^(?:solta|manda|fraco)$/.test(st) && !/(?:[aei]r|[aei]u|ou|ndo)$/.test(r.w(i)) && !T[i]!.fr;
      const m = acha(r, i) ?? (lado ? novo(r, i, b, 'forte') : null) ?? (limpo || forca !== 'nao' ? novo(r, i, b, (parte[i] === 'conduta' || herda) && forca === 'nao' ? 'fraco' : forca) : null);
      if (m && m.f <= b) {
        ditos.push({ ...m, a, b, st: pg ? 'pensou' : st, onde, parente, lista: achou > 0, lado: lado && !m.sabe, de: 0, ate: 0, desde: 0, antes: m.q, destino: 'item', duvida: null, rabo: null });
        achou++;
        [noNome, ultimo] = [[st, onde], m.f];
        i = m.f;
      } else {
        [st, onde, parente] = anda(T, i, i + 1, st, onde, parente);
        i++;
      }
    }
    // "MUC: losartana. Prescrevo amoxicilina…": mandou, a lista do que já toma acabou.
    if (achou && onde >= 0 && P.manda(r.w(onde)) && !P.manda_fraco(r.w(onde))) for (let x = b; x < T.length && !T[x]!.bl && !T[x]!.rot && /^(?:usa|conta)$/.test(parte[x]!); x++) parte[x] = 'conduta';
    mandava = herda || st === 'manda' || st === 'fraco';
  }

  /* até onde vai cada um */
  const governa = (w: string): boolean => [P.manda, P.usa, P.conta, P.para, P.troca, P.nega_verbo, P.alergia, P.pensou, P.exame, P.parente].some((f) => f(w));
  const temNome = (a: number, b: number): boolean => ditos.some((d) => d.i >= a && d.i < b && d.destino !== 'ref');
  /** Onde `n` começa, sabendo que `de` é o primeiro lugar possível. */
  const comeco = (n: Dito, de: number, depoisDeOutro: boolean): void => {
    const ps = pedacos(de, n.q).filter((k) => k >= de), c = ps.at(-1) ?? n.q;
    let corte = c, papel = semCola(c, n.q);
    const verbo = n.onde >= c && n.onde < n.q && semCola(n.onde, n.q) >= n.q && ![...Array(n.onde - c).keys()].some((k) => P.condicoes(r.w(c + k))) && !r.tem(c, n.q).algo;
    const so = papel >= n.q || verbo;
    if (so) {
      papel = n.q;
      // "…, se dor, dipirona": a condição está entre dois remédios.
      const y = ps.filter((k) => k < n.q && semCola(k, n.q) < n.q).at(-1), h = y === undefined ? n.q : semCola(y, n.q);
      if (y !== undefined && (P.condicoes(r.w(h)) || /^(?:para|em)$/.test(r.w(y)) && /^(?:dor|febre|caso|crise|crises)$/.test(r.w(y + 1))) && !r.tem(h + 1, n.q).dose && !r.tem(h, n.q).ritmo && ![...Array(n.q - h).keys()].some((k) => P.acao(r.w(h + k)) && !P.manda(r.w(h + k)))) {
        const anterior = T[y]!, e = P.liga(r.w(y)) || P.liga(r.w(y - 1)), manda = (() => { for (let k = h + 1; k < n.q; k++) if (/[,:]/.test(r.x(k).s) && k < n.q && P.manda(r.w(k))) return true; return false; })();
        const inicio = P.liga(r.w(y - 1)) && y - 1 >= de ? y - 1 : y;
        papel = P.condicoes(r.w(h)) ? h : y;
        corte = inicio;
        if (depoisDeOutro && !anterior.fr && !e && !manda) n.duvida = { porque: 'de_quem', em: papel, fim: n.q };
      }
    }
    // "Tomar às oito e às vinte horas enalapril": o jeito de tomar veio antes do nome.
    if (!depoisDeOutro && n.onde >= de && P.forte(r.w(n.onde)) && semCola(n.onde + 1, n.q) < papel && (r.tem(n.onde + 1, n.q).algo || [...Array(n.q - n.onde).keys()].some((k) => r.valor(n.onde + k))) && ![...Array(n.onde - de).keys()].some((k) => P.condicoes(r.w(de + k)))) papel = n.onde + 1;
    n.de = Math.max(de, Math.min(corte, papel));
    n.desde = depoisDeOutro ? n.de : de;
    n.antes = papel;
  };
  /** Nada separa o remédio da frase que começa em `a`. */
  const ligado = (d: Dito, a: number): boolean => { let e = d.b; for (const [x, y] of frases) if (x === e && e < a) { if (temNome(x, y) || !continua(x, y)) return false; e = y; } return e === a; };
  const fila: Dito[] = [];
  for (const d of ditos) {
    const ant = fila.at(-1);
    const mesma = ant && ant.a === d.a;
    // "Não tomar junto com ibuprofeno": o nome é aviso do remédio de antes.
    if (!mesma && ant && ant.b <= d.a && !T[d.a]!.bl && !d.tam && /^(?:com|junto|misturar|associar|enquanto|o|a)$/.test(r.w(d.q - 1)) && [...Array(d.q - d.a).keys()].every((k) => P.nega(r.w(d.a + k)) || P.acao(r.w(d.a + k)) || /^(?:com|junto|ao|mesmo|tempo|misturar|associar|combinar|enquanto|usar|o|a)$/.test(r.w(d.a + k))) && [...Array(d.q - d.a).keys()].some((k) => /^(?:com|junto|misturar|associar|combinar|enquanto)$/.test(r.w(d.a + k)))) { d.destino = 'ref'; continue; }
    if (mesma) {
      const ps = pedacos(ant.f, d.q).filter((k) => k > ant.f || pedaco(T[k]!)), c = ps.at(-1), tem = d.tam || r.tem(d.f, fimDoPedaco(T, d.f, d.b)).algo;
      const h = c === undefined ? ant.f : semCola(c, d.q), dependente = P.condicoes(r.w(h)) || /^(?:enquanto|antes|depois|apos|durante|junto|longe|intervalo|dias?|horas?|nao)$/.test(r.w(h)) || /^(?:antes|depois|apos|longe|junto)$/.test(r.w(/^(?:d?[oae]|ao|com)$/.test(r.w(d.q - 1)) ? d.q - 2 : d.q - 1));
      // "Enquanto usar o naproxeno", "2 dias após parar varfarina": o nome é parte do jeito de tomar do outro.
      if (!tem && ((c === undefined && semCola(ant.f, d.q) < d.q) || (c !== undefined && h < d.q && dependente && d.st !== 'nega' && !/^(?:parou|alergia)$/.test(d.st)))) { d.destino = 'ref'; continue; }
      comeco(d, c === undefined ? d.q : ant.f, true);
      // Sem nada que separe, a ligação é do segundo: "intercalar com cetoprofeno".
      if (c === undefined) { let k = d.q; while (k > ant.f && (P.cola(r.w(k - 1)) || governa(r.w(k - 1)) || /^(?:junto|associad|intercal|altern|lugar|vez$|em$|no$|sem$)/.test(r.w(k - 1)))) k--; d.de = k; d.antes = Math.max(k, Math.min(semCola(k, d.q), d.q)); }
      if (d.de < ant.f) d.de = ant.f;
      ant.ate = d.de;
    } else {
      // O começo desta frase ainda é do remédio de antes?
      const c = ant && ligado(ant, d.a) ? pedacos(d.a + 1, d.q).find((k) => cauda(d.a, k)) : undefined;
      if (ant && c !== undefined) {
        comeco(d, c, true);
        ant.ate = ant.b = d.de;
      } else comeco(d, d.a, false);
    }
    d.ate = d.b;
    fila.push(d);
  }
  /* as frases que continuam, e o assunto que muda dentro da frase */
  for (let k = 0; k < fila.length; k++) {
    const d = fila[k]!, prox = fila[k + 1], limite = prox && prox.a === d.a ? d.ate : (prox?.a ?? T.length);
    // "Dipirona 500 mg e repouso": o cuidado não é jeito de tomar.
    if (d.f < d.ate && pedaco(T[d.f]!) && outroAssunto(d.f, fimDoPedaco(T, d.f + 1, d.ate), false) === 'cuidado') d.ate = d.f;
    else for (const c of pedacos(d.f, d.ate - 1)) if (c > d.f && outroAssunto(c, fimDoPedaco(T, c + 1, d.ate), true)) { d.ate = c; break; }
    if (d.ate < d.b || (prox && prox.a === d.a)) continue;
    for (const [a, b] of frases) {
      if (a < d.b || a >= limite || a !== d.ate) continue;
      if (temNome(a, b) || !continua(a, b)) break;
      d.ate = b;
    }
    // A frase do próximo começa falando deste: "Suspender se FC baixa e iniciar losartana".
  }

  /* o que cada um é */
  const fimDe = (d: Dito): number => d.ate;
  for (const d of fila) {
    d.destino = decide(d);
    // O que não vai ao papel aparece com a palavra que diz por quê: "não tomar mais omeprazol".
    if (d.destino !== 'item') d.de = Math.min(d.de, d.desde);
  }
  function decide(d: Dito): Destino {
    const p = r.tem(d.f, fimDe(d)), q = r.tem(d.de, d.q), rabo = (f: Lista): number => { for (let k = d.f; k < Math.min(d.ate, d.b); k++) if (f(r.w(k))) return k; return -1; };
    const narra = ((): boolean => { const c = comecoDoPedaco(T, d.q, d.de), h = semCola(c, d.q); return h < d.q && !P.condicoes(r.w(h)) && !P.liga_dose(r.w(h)) && !P.liga_tempo(r.w(h)) && d.antes < d.q && !/^(?:para|em)$/.test(r.w(d.antes)); })();
    const preso = p.prazo && !p.cond;
    let st: Fala = d.st;
    if (d.lado && !(d.tam && p.algo)) return 'pergunta';
    // "Xarelto 20 com o jantar": parece remédio, e a lista não conhece.
    if (!d.sabe && !d.muda && !P.massas(r.w(d.f - 1)) && !p.dose && !p.ritmo && !p.prazo && d.tam && parte[d.i] !== 'conduta') return 'pergunta';
    const separado = d.onde >= 0 && (d.lista || [...Array(Math.max(0, d.q - d.onde - 1)).keys()].some((k) => /[,:]/.test(r.x(d.onde + 1 + k).s)));
    if (d.parente && /^(?:usa|conta|solta)$/.test(st) && !(st === 'solta' && p.prazo)) return 'outro';
    // "Receitado amoxicilina… pela UPA": não é de hoje.
    if (d.onde >= 0 && /(?:ad|it)[oa]s?$/.test(r.w(d.onde)) && rabo((w) => P.fora_daqui(w)) > 0 && /^(?:pel[oa]|n[oa]|d[oa])$/.test(r.w(rabo((w) => P.fora_daqui(w)) - 1))) return 'conta';
    // "…1 comprimido à noite, suspender", "…não usar mais": a última palavra manda.
    const fimF = Math.min(d.ate, d.b), ult = (() => { let k = fimF - 1; while (k > d.f && (!pedaco(T[k]!) || (r.w(k) === 'mais' && !T[k]!.s))) k--; return k; })(), u = semCola(ult, fimF);
    if (ult > d.f && /^(?:solta|usa|fraco|manda)$/.test(st)) {
      const uw = P.nega(r.w(ult)) ? ult : u;
      // "…20 mg por 3 dias e parar" é o fim do esquema.
      if (uw === fimF - 1 && P.para(r.w(uw)) && !P.liga(r.w(ult)) && !r.tem(d.f, ult).prazo) return 'parou';
      if (P.nega(r.w(uw)) && fimF - uw < 4 && /^(?:usar|tomar|iniciar)$/.test(r.w(uw + 1)) && (uw + 2 === fimF || /^(?:mais|hoje|ainda|agora)$/.test(r.w(uw + 2)))) return 'nega';
    }
    { const e = rabo((w) => P.nega(w)); if (e >= 0 && /^(?:indicad|recomendad|necessari)/.test(r.w(e + 1 + Number(/^(?:e|esta|foi|ha)$/.test(r.w(e + 1))))) && !r.tem(d.f, e).cond) return 'nega'; }
    const k = rabo((w) => P.para(w) || P.nega(w) || P.conta(w) || w === 'sem' || P.usa(w));
    if (k >= 0 && /^(?:solta|usa|fraco)$/.test(st)) {
      const w = r.w(k), antesDisso = r.tem(d.f, k);
      const cond = [...Array(k - d.f).keys()].some((x) => P.condicoes(r.w(d.f + x))) || P.condicoes(r.w(k + 1)) || /^(?:em|e|ate|depois)$/.test(r.w(k - 1)) || (r.x(k + 1).num && P.para(w));
      if (P.para(w) && !cond && !antesDisso.algo) st = 'parou';
      else if (P.nega(w) && !antesDisso.algo && !cond && !/^(?:tomar|usar|passar|ultrapass|exced|mastig|part|abr|dirig|beb|misturar|suspend|interromp|parar|repet|engol|deitar|pular)/.test(r.w(k + 1))) st = 'nega';
      else if (w === 'sem' && /^(?:melhora|resposta|sucesso|efeito|resultado|alivio|controle)$/.test(r.w(k + 1))) st = 'conta';
      else if (P.conta(w) && !/^(?:apos|risco|melhora|ultim|historia|efeito|dado|feit|upa)/.test(w) && !(antesDisso.ritmo && antesDisso.prazo && /^piora$/.test(w))) st = 'conta';
      else if (w !== 'continuo' && w !== 'continua' && P.usa(w) && !antesDisso.algo) st = 'usa';
      else if (r.w(k - 1) === 'em' && w === 'uso') st = 'usa';
    }
    if (rabo((w) => w === 'uso') >= 0 && r.w(rabo((w) => w === 'uso') - 1) === 'em') st = 'usa';
    if (rabo((w) => w === 'ontem' || w === 'passada' || w === 'passado') >= 0 && /^(?:solta|usa)$/.test(st)) st = 'conta';
    // "Se não melhorar, trocar por azitromicina": é plano para depois, quem diz se entra é a pessoa.
    if (st === 'manda' && d.onde > d.de && P.por(r.w(d.onde)) && [0, 1].some((x) => d.antes + x < d.q && P.condicoes(r.w(d.antes + x)))) return 'pergunta';
    switch (st) {
      case 'usa': return preso ? 'pergunta' : 'usa';
      case 'parou': case 'troca': return separado && preso ? 'pergunta' : 'parou';
      case 'nega': case 'alergia': case 'exame': case 'conta': case 'pensou': return (separado && (preso || (p.ritmo && st !== 'conta'))) || (d.onde < 0 && preso) ? 'pergunta' : st;
      case 'outro': return 'outro';
      case 'manda': case 'fraco': if (st === 'fraco' || (P.condicoes(r.w(d.antes)) && [...Array(d.q - d.antes).keys()].some((k) => P.laboratorio(r.w(d.antes + k))))) return d.antes < d.q && P.condicoes(r.w(d.antes)) && [...Array(d.q - d.antes).keys()].some((k) => P.laboratorio(r.w(d.antes + k))) && !(p.ritmo && (p.dose || p.prazo)) ? 'pergunta' : d.tam || p.algo || q.dose ? 'item' : 'pergunta'; return d.sabe || d.tam || p.algo || !narra ? 'item' : 'pergunta';
      default: {
        const toma = p.dose || p.ritmo || p.quando || p.prazo || q.dose || (p.cond && d.tam);
        if (d.comida && !toma) return 'exame';
        if (parte[d.i] !== 'conduta' && conduta > d.i && !p.prazo) return toma || d.tam ? 'usa' : 'cita';
        if (narra) return toma ? 'pergunta' : d.tam ? 'usa' : 'cita';
        if (parte[d.i] === 'orienta') return 'pergunta';
        if (parte[d.i] === 'conduta') return 'item';
        if ([...Array(Math.max(0, d.q - d.a)).keys()].some((x) => P.cronico(r.w(d.a + x))) && !p.prazo && !p.cond) return toma || d.tam ? 'usa' : 'cita';
        if (!toma && !d.tam && !(p.cond && d.sabe)) return P.em_exame(TROCA[r.w(d.i)] ?? r.w(d.i)) && r.x(d.f).num ? 'exame' : d.antes === d.q && d.f >= d.b && d.q === d.a && T[d.a]!.li ? 'pergunta' : 'cita';
        if (d.tam && !toma && P.em_exame(TROCA[r.w(d.i)] ?? r.w(d.i)) && !P.massas(r.w(d.f - 1))) return 'exame';
        return 'item';
      }
    }
  }

  // "AAS e clopidogrel por 12 meses": o primeiro não é só citado, e quem diz se o jeito vale para os dois é a pessoa.
  for (let k = fila.length - 1; k > 0; k--) { const a = fila[k - 1]!, d = fila[k]!; if (a.destino === 'cita' && d.destino === 'item' && a.a === d.a && a.ate === d.de && d.antes === d.q && semCola(d.de, d.q) === d.q && parte[a.i] === parte[d.i]) a.destino = 'item'; }
  // "Trocar por venlafaxina. Venlafaxina 75 mg cedo": o primeiro só anuncia o segundo.
  for (const d of fila) if (d.destino === 'item' && !r.tem(d.de, d.ate).algo && fila.some((o) => o !== d && o.i > d.i && o.destino === 'item' && o.nomes[0] === d.nomes[0] && r.tem(o.f, o.ate).algo)) d.destino = 'cita';

  /* as palavras viram pedaços do texto */
  const texto1 = (a: number, b: number): Lugar | null => {
    while (b > a && ((P.liga(r.w(b - 1)) && !(r.w(b - 1) === 'mais' && P.forte(r.w(b - 2)))) || T[b - 1]!.rot)) b--;
    return b > a ? { de: T[a]!.de, ate: T[b - 1]!.ate } : null;
  };
  /** Fecha o parêntese que abriu dentro do pedaço. */
  const fecha = (l: Lugar): Lugar => { const s = t.slice(l.de, l.ate), d = /^[ \t]*\)/.exec(t.slice(l.ate)); return d && s.split('(').length > s.split(')').length ? { de: l.de, ate: l.ate + d[0].length } : l; };
  const junta = (v: (Lugar | null)[]): string => v.flatMap((l) => (l && l.ate > l.de ? [t.slice(l.de, l.ate).replace(/([\p{L}\d)])\s*\n\s*(?=[\p{Lu}\d])/gu, '$1. ').replace(/\s+/g, ' ').trim()] : [])).reduce((a, x, k) => (k === 0 ? x : `${a}${/[.;]$/.test(a) ? '' : /,\s*$/.test(t.slice(0, v[k]!.de)) ? ',' : '.'} ${x}`), '');
  /** "…com placas e febre vou prescrever amoxicilina": o que se contou antes do verbo não é do remédio, e fica para a conta do fim. */
  const inicio = (d: Dito, antes: number): number => {
    let c = antes;
    while (c > d.de && (P.cola(r.w(c - 1)) || P.liga(r.w(c - 1)) || P.nega(r.w(c - 1)) || governa(r.w(c - 1)))) c--;
    const p = r.tem(d.de, c), v = T.slice(d.de, c), alheio = v.some((x) => P.queixas(x.t) || P.sinais(x.t) || P.exame(x.t));
    return c > d.de && !p.dose && !p.ritmo && !p.quando && !p.cond && (alheio || !v.some((x) => x.num)) ? c : Math.min(d.de, antes);
  };
  const faz = (d: Dito, mais: { antes?: number; ate?: number; rabo?: [number, number] | null } = {}): Corte => {
    const antes = mais.antes ?? d.antes, ate = mais.ate ?? d.ate, rabo = mais.rabo === undefined ? d.rabo : mais.rabo;
    const forma = antes === d.q && d.q < d.i && P.formas_de(r.w(d.q)), a0 = forma ? d.q : d.i;
    // "Clonazepam 2 mg para meio comprimido": o papel diz quanto tomar.
    const f = /^(?:para|pra)$/.test(r.w(d.f)) && r.dose(d.f + 1) ? d.f + 1 : d.f;
    const corpo = texto1(antes < d.i && !forma ? antes : f, ate), antigo = corpo && d.muda && antes < d.i && !forma ? texto1(antes, d.muda[0]) : null, novo = antigo && texto1(d.muda![1], ate), leva = [antigo, novo ?? (corpo && fecha(corpo)), rabo && texto1(...rabo)].filter((x) => x !== null);
    const tira = d.muda, nome = tira ? `${t.slice(T[a0]!.de, T[tira[0] - 1]!.ate)} ${t.slice(T[tira[1]]!.de, T[d.f - 1]!.ate)}` : t.slice(T[a0]!.de, T[d.f - 1]!.ate);
    const de = T[d.destino === 'item' ? inicio(d, antes) : Math.min(d.de, antes)]!.de, fim = T[Math.max(d.ate, ate, rabo?.[1] ?? 0) - 1]!;
    const l = fecha({ de, ate: fim.ate });
    return { ...l, ini: T[a0]!.de, fim: T[d.f - 1]!.ate, nome: nome.replace(/\s+/g, ' '), como: antigo && novo ? `${junta([antigo])} ${junta(leva.slice(1))}` : junta(leva), trecho: t.slice(l.de, l.ate), leva };
  };

  /* o que vale para mais de um, a correção e a escolha */
  const perguntas: Pergunta[] = [];
  const poe = (porque: Porque, l: Dito[], leituras: Leitura[], de = l[0]!.de, ate = l.at(-1)!.ate): void => {
    const p = fecha({ de: T[de]!.de, ate: T[ate - 1]!.ate });
    perguntas.push({ ...p, porque, trecho: t.slice(p.de, p.ate), itens: l.map((d) => faz(d)), leituras });
  };
  const itens = (): Dito[] => fila.filter((d) => d.destino === 'item');
  const presos = new Set<Dito>();
  for (const d of itens()) {
    const k = fila.indexOf(d), antes = fila[k - 1];
    // "Ampicilina, digo, amoxicilina": o que vale é um dos dois.
    const c = [...Array(Math.max(0, d.q - d.desde)).keys()].map((x) => d.desde + x).find((x) => corrige(x)) ?? (antes && antes.ate === d.de ? [1, 2, 3].map((x) => d.q - x).find((x) => x >= antes.f && corrige(x)) : undefined);
    if (c !== undefined && antes && antes.destino === 'item' && !presos.has(antes)) {
      poe('corrige', [antes, d], [{ rotulo: '', itens: [faz(antes, { ate: Math.min(antes.ate, c) })] }, { rotulo: '', itens: [faz(d, { antes: d.q })] }]);
      presos.add(antes).add(d);
      continue;
    }
    for (let x = d.f; x < d.ate; x++) {
      const dep = corrige(x);
      if (!dep) continue;
      const fim = x, novoComo = trocado(d, x, dep);
      const sem = faz(d, { ate: fim }), l: Leitura[] = [{ rotulo: '', itens: [{ ...sem, trecho: faz(d).trecho, ate: faz(d).ate }] }];
      if (novoComo) l.push({ rotulo: '', itens: [{ ...faz(d), como: novoComo }] });
      poe('corrige', [d], l);
      presos.add(d);
      break;
    }
  }
  /** "7 dias. Corrigindo, 10 dias": o número novo entra no lugar do que tem a mesma medida. */
  function trocado(d: Dito, x: number, dep: number): string | null {
    let c = dep;
    while (c < d.ate && (P.cola(r.w(c)) || /^(?:sao|e|seria|seriam|eram|tomar|usar)$/.test(r.w(c)))) c++;
    const mede = (i: number, e: number): [number, number, string] | null => {
      const q = r.ritmo(i);
      if (q && q <= e) return [i, q, 'ritmo'];
      const v = r.valor(i);
      return v && v < e + 1 && v <= e && (P.prazos(r.w(v)) || P.doses(r.w(v)) || P.massas(r.w(v))) ? [i, v + 1, P.prazos(r.w(v)) ? 'prazo' : P.massas(r.w(v)) && r.w(v) !== 'ui' ? 'massa' : 'dose'] : null;
    };
    const novo = mede(c, d.ate);
    if (!novo || semCola(novo[1], d.ate) < d.ate) return null;
    let alvo: [number, number, string] | null = null;
    for (let i = d.antes < d.i ? d.antes : d.f; i < x; i++) { const m = mede(i, x); if (m && m[2] === novo[2]) { alvo = m; i = m[1] - 1; } }
    if (!alvo) return null;
    const a = d.antes < d.i ? d.antes : d.f, fim = texto1(a, x)!;
    return `${t.slice(T[a]!.de, T[alvo[0]]!.de)}${t.slice(T[novo[0]]!.de, T[novo[1] - 1]!.ate)}${t.slice(T[alvo[1] - 1]!.ate, fim.ate)}`.replace(/\s+/g, ' ').trim();
  }
  // "Losartana 50 mg 1x/dia. Aumento para 100 mg": são duas doses, e quem diz qual vai é a pessoa.
  fila.forEach((d, k) => {
    if (presos.has(d) || (d.destino !== 'item' && d.destino !== 'usa') || d.muda) return;
    const m = mudaDose(d, fila[k + 1]?.de ?? T.length);
    if (!m) return;
    if (d.destino === 'usa') d.antes = d.q;
    d.destino = 'item';
    d.ate = Math.max(d.ate, m.ate);
    const z = Math.max(0, r.tamanho(m.para, false)), x = faz(d), corpo = texto1(z || m.para, d.ate), nome = `${t.slice(x.ini, T[d.n - 1]!.ate)}${z ? ` ${t.slice(T[m.para]!.de, T[z - 1]!.ate)}` : ''}`.replace(/\s+/g, ' ');
    poe('corrige', [d], [{ rotulo: '', itens: [{ ...x, nome, como: corpo ? junta([corpo]) : '' }] }, { rotulo: '', itens: [x] }]);
    presos.add(d);
  });
  /** A dose nova, quando se muda agora. Com prazo, condição ou "depois", é etapa do mesmo esquema. */
  function mudaDose(d: Dito, limite: number): { para: number; ate: number } | null {
    for (let k = d.f; k < limite && !T[k]!.bl; k++) {
      if (!/^(?:aument|reduz|diminu|sub[oi]|sobe|passo|passar|ajust|baix|elev)/.test(r.w(k))) continue;
      const para = /^(?:para|pra)$/.test(r.w(k + 1)) ? k + 2 : r.w(k + 1) === 'p' && r.x(k + 2).s === '/' ? k + 2 : 0, v = para ? r.valor(para) : 0;
      if (!v || !(P.massas(r.w(v)) || P.doses(r.w(v)) || r.tamanho(para, false) > 0)) continue;
      const ate = Math.min(limite, frases.find(([a, b]) => a <= k && k < b)![1]), c = comecoDoPedaco(T, k, d.f);
      const etapa = r.tem(d.f, k).prazo || [...Array(ate - c).keys()].some((x) => P.condicoes(r.w(c + x)) || P.liga_tempo(r.w(c + x)) || /^(?:partir|cada|semana|progressiv\w*|gradual\w*)$/.test(r.w(c + x)) || (/^(?:em|ate)$/.test(r.w(c + x)) && Boolean(r.valor(c + x + 1))));
      if (!etapa) return { para, ate };
    }
    return null;
  }
  /** Um remédio ou outro: quem escolhe é a pessoa. */
  for (const d of itens()) {
    const a = fila[fila.indexOf(d) - 1];
    if (presos.has(d) || !a || a.destino !== 'item' || presos.has(a) || a.ate !== d.de || !(r.w(d.de) === 'ou' || r.w(d.q - 1) === 'ou')) continue;
    poe('ou', [a, d], [{ rotulo: '', itens: [faz(a)] }, { rotulo: '', itens: [faz(d)] }, { rotulo: 'Os dois', itens: [faz(a), faz(d)] }]);
    presos.add(a).add(d);
  }
  /** "Uso contínuo." no fim da lista, "1 cp cada": vale para todos. Quando pode ser só do último, pergunta. */
  const vivos = itens().filter((d) => !presos.has(d));
  for (let k = vivos.length - 1; k > 0; k--) {
    const d = vivos[k]!;
    if (presos.has(d)) continue;
    const resto = [...pedacos(d.f, d.ate - 1)].filter((c) => c > d.f);
    const cont = resto.find((c) => (/^(?:uso|continuo|todos|tudo|todas|ambos)$/.test(r.w(c)) || (/^[.,;]/.test(T[c]!.s) && Boolean(r.prazo(r.w(c) === 'por' ? c + 1 : c)))) && soGeral(c, d.ate)), cada = [...Array(d.ate - d.f).keys()].map((x) => d.f + x).find((x) => r.w(x) === 'cada' && (r.x(x + 1).fr || /[,;]/.test(r.x(x + 1).s)) || (r.w(x) === 'cada' && r.w(x + 1) === 'um'));
    const grupo: Dito[] = [d];
    for (let g = k - 1; g >= 0; g--) {
      const o = vivos[g]!, d0 = grupo[0]!;
      if (presos.has(o) || fila.indexOf(d0) - fila.indexOf(o) !== 1 || parte[o.i] !== parte[d.i]) break;
      const mesmaLista = o.a === d0.a || (cont !== undefined && T[cont]!.li && T[d0.a]!.li && !T[d0.a]!.bl);
      if (!mesmaLista) break;
      grupo.unshift(o);
    }
    if (grupo.length < 2) continue;
    const vazio = (o: Dito): boolean => { const p = r.tem(o.f, o.ate); return !p.algo && !r.tem(o.de, o.q).algo; };
    if (cont !== undefined && !grupo.slice(0, -1).some(vazio)) {
      const mudos = grupo.filter((o) => o !== d && !r.tem(o.f, o.ate).prazo);
      const dito = /^(?:tod|tudo|ambos)/.test(r.w(cont));
      // "Dipirona se dor e losartana 1 cp por dia, uso contínuo": quem é só se precisar não é contínuo.
      if (!dito && mudos.some((o) => r.tem(o.f, o.ate).cond) && !T[cont]!.fr) continue;
      if (!dito && (mudos.length === 0 || (mudos.length < grupo.length - 1 && !(T[cont]!.fr && r.w(cont) === 'uso')))) continue;
      if (mudos.length === grupo.length - 1 && !r.tem(d.f, cont).prazo && (dito || (T[cont]!.fr && r.w(cont) === 'uso'))) { for (const o of mudos) o.rabo = [cont, d.ate]; for (const o of grupo) presos.add(o); continue; }
      poe('todos', grupo, [{ rotulo: 'Para todos', itens: grupo.map((o) => (o === d ? faz(o) : faz(o, { rabo: [cont, d.ate] }))) }, { rotulo: `Só ${faz(d).nome}`, itens: grupo.map((o) => faz(o)) }]);
      grupo.forEach((o) => presos.add(o));
      continue;
    }
    const mudos = grupo.slice(0, -1).filter(vazio);
    if (!mudos.length || !r.tem(d.f, d.ate).algo) continue;
    const desde = grupo.indexOf(mudos[0]!), v = grupo.slice(desde);
    if (v.slice(0, -1).some((o) => !vazio(o))) continue;
    const todos = [...Array(d.ate - d.f).keys()].some((x) => /^(?:todos|todas|ambos|ambas)$/.test(r.w(d.f + x)) && !P.momentos(r.w(d.f + x + 1)) && !/^(?:os|as)$/.test(r.w(d.f + x + 1)));
    if (cada !== undefined || todos) { for (const o of mudos) o.rabo = [d.f, d.ate]; v.forEach((o) => presos.add(o)); continue; }
    // "Hidroquinona 4% + tretinoína 0,05% creme": pode ser um frasco só.
    if (v.every((o, g) => g === 0 || (v[g - 1]!.ate === o.de && T[o.de]!.s === '+'))) {
      const x = v[0]!, um = faz(x, { ate: d.ate }), nome = t.slice(um.ini, faz(d).fim).replace(/\s+/g, ' '), como = faz(d);
      poe('todos', v, [{ rotulo: 'Num remédio só', itens: [{ ...um, fim: como.fim, nome, como: como.como, leva: como.leva }] }, { rotulo: v.length === 2 ? 'São dois' : `São ${v.length}`, itens: v.map((o) => (o === d ? como : faz(o, { rabo: [d.f, d.ate] }))) }]);
      v.forEach((o) => presos.add(o));
      continue;
    }
    poe('todos', v, [{ rotulo: v.length === 2 ? 'Para os dois' : `Para os ${v.length}`, itens: v.map((o) => (o === d ? faz(o) : faz(o, { rabo: [d.f, d.ate] }))) }, { rotulo: `Só ${faz(d).nome}`, itens: v.map((o) => faz(o)) }]);
    v.forEach((o) => presos.add(o));
  }
  function soGeral(c: number, e: number): boolean {
    for (let k = c; k < e; k++) if (!r.x(k).num && !/^(?:uso|continuo|por|para|todos|todas|tudo|ambos|os|as|e|dia|dias|mes|meses|d|ate|o|retorno|manter|sem|interromper|parar)$/.test(r.w(k))) return false;
    return true;
  }
  for (const d of itens()) {
    if (!d.duvida) continue;
    const a = fila[fila.indexOf(d) - 1];
    if (!a || a.destino !== 'item') continue;
    poe('de_quem', [a, d], [{ rotulo: '', itens: [faz(a, { ate: d.duvida.fim }), faz(d, { antes: d.q })] }, { rotulo: '', itens: [faz(a), faz(d)] }]);
  }

  /* o que não é para tomar, e o que não se sabe */
  const fora: Fora[] = [], r0: Dito[] = fila.filter((d) => d.destino !== 'item' && d.destino !== 'ref');
  for (const d of r0) {
    const k = fila.indexOf(d), a = fila[k - 1], x = faz(d);
    if (d.destino === 'pergunta') { perguntas.push({ de: x.de, ate: x.ate, porque: 'nao_sei', trecho: x.trecho, itens: [x], leituras: [] }); continue; }
    const u = fora.at(-1);
    if (u && a && a.destino === d.destino && a.a === d.a && a.ate === d.de) { u.ate = x.ate; u.trecho = t.slice(u.de, u.ate); u.itens.push(x); continue; }
    fora.push({ de: x.de, ate: x.ate, classe: d.destino as Classe, trecho: x.trecho, itens: [x] });
  }
  for (const d of itens()) if (d.muda) { const l = { de: T[d.muda[0]]!.de, ate: T[d.muda[1] - 1]!.ate }; if (d.muda[1] - d.muda[0] > 1) fora.push({ ...l, classe: 'muda', trecho: t.slice(l.de, l.ate), itens: [] }); }

  const saem = itens().map((d) => faz(d));
  const certo: Cortado = { itens: saem, fora, perguntas, cortes: [], palavras: T };
  sobras(certo, t, r, parte, frases, outroAssunto);
  const fins = new Set<number>([0, t.length]);
  for (const [a, b] of frases) fins.add(T[a]!.de).add(T[b - 1]!.ate);
  for (const d of fila) fins.add(T[d.de]!.de).add(T[d.ate - 1]!.ate);
  for (const x of [...saem, ...perguntas.flatMap((p) => [...p.itens, ...p.leituras.flatMap((l) => l.itens)])]) fins.add(x.de).add(x.ate);
  certo.cortes = [...fins].sort((a, b) => a - b);
  certo.fora.sort((a, b) => a.de - b.de);
  certo.perguntas.sort((a, b) => a.de - b.de);
  return certo;
}
const comecoDoPedaco = (T: Palavra[], i: number, a: number): number => { while (i > a && !pedaco(T[i]!)) i--; return i; };
function fimDoPedaco(T: Palavra[], i: number, b: number): number { while (i < b && !(pedaco(T[i]!) && !P.liga(T[i]!.t))) i++; return i; }

/**
 * A conta do fim, que não confia no corte: palavra por palavra, o que fala de quanto, de quando ou de um nome de remédio e
 * não ficou em lugar nenhum vira pergunta.
 */
function sobras(c: Cortado, t: string, r: Regua, parte: Parte[], frases: [number, number][], assunto: (a: number, b: number, dentro: boolean) => string): void {
  const T = r.T, tem = (i: number): boolean => { const x = T[i]!; return x.rot || [...c.itens.flatMap((y) => [{ de: y.ini, ate: y.fim }, ...y.leva]), ...c.fora, ...c.perguntas].some((l) => x.de >= l.de && x.ate <= l.ate); };
  const coberta = T.map((_, i) => tem(i));
  for (const [a, b] of frases) {
    for (let i = a; i < b; ) {
      if (coberta[i]) { i++; continue; }
      let e = i;
      while (e < b && !coberta[e]) e++;
      // Cada pedaço responde por si: "lavagem nasal com soro, retorno em 7 dias".
      for (let p = i; p < e; ) {
        let f = p + 1;
        while (f < e && !(pedaco(T[f]!) && !P.liga(r.w(f)))) f++;
        olha(a, p, f, b);
        p = f;
      }
      i = e;
    }
  }
  function colada(a: number, e: number): boolean {
    const [de, ate] = [T[a]!.de, T[e - 1]!.ate], v = T.slice(a, e), perto = (x: Lugar): boolean => x.ate <= de && de - x.ate < 4 && !/\n\s*\n/.test(t.slice(x.ate, de));
    if (!c.itens.some(perto) && !c.fora.some((x) => x.classe === 'assunto' && perto(x))) return false;
    return v.some((x) => x.t.length > 3 && !x.num && !P.cola(x.t) && !P.manda(x.t)) && !deOutro(v) && ![...c.itens, ...c.perguntas].some((x) => x.de < ate && x.ate > de);
  }
  function olha(a: number, p: number, f: number, e: number): void {
    const q = r.tem(p, f), nome = [...Array(f - p).keys()].some((k) => r.sabido(p + k) && !P.comida(r.w(p + k)) && !P.sinais(r.w(p + k))), algum = (l: Lista): boolean => [...Array(f - p).keys()].some((k) => l(r.w(p + k)));
    const l = { de: T[p]!.de, ate: T[f - 1]!.ate }, trecho = t.slice(l.de, l.ate);
    const as = assunto(p, f, false) || (P.condicoes(r.w(p)) ? assunto(p, e, false) : ''), depoisDeItem = c.itens.some((x) => x.ate <= T[p]!.de && !/\n\s*\n/.test(t.slice(x.ate, T[p]!.de)) && T[p]!.de - x.ate < 4);
    const naoTomar = [...Array(f - p).keys()].some((k) => P.nega(r.w(p + k)) && /^(?:usar|tomar|associar)$/.test(r.w(p + k + 1)) && p + k + 2 < f);
    const peso = [...Array(f - p).keys()].some((k) => r.x(p + k).num && /^(?:mg|mcg|ug|ui|g)$/.test(r.w(p + k + 1)) && r.x(p + k + 2).s !== '/' && !r.x(p + k + 1).s);
    const sinal = nome || naoTomar || (peso && !algum(P.sinais) && !algum(P.exame)) || q.dose || (q.ritmo && ![...Array(e - a).keys()].some((k) => P.queixas(r.w(a + k)) || P.sinais(r.w(a + k)))) || (depoisDeItem && (q.algo || algum(P.acao)) && !as);
    // "(reavaliar em 12/01)" no meio da frase do remédio: não vai ao papel, e aparece.
    if (as === 'outro' && !nome && !q.dose && c.itens.some((x) => x.ini >= T[a]!.de && x.ate <= l.de) && [...Array(f - p - 1).keys()].some((k) => r.x(p + k).num && r.x(p + k + 1).num && r.x(p + k + 1).s === '/')) { c.fora.push({ ...l, classe: 'assunto', trecho, itens: [] }); return; }
    // A frase colada ao remédio que ninguém reconhece não vai ao papel sozinha, e aparece.
    if (!sinal && p === a && /^(?:solta|conduta|orienta)$/.test(parte[a]!) && !T[a]!.rot && colada(a, e)) { c.fora.push({ de: T[a]!.de, ate: T[e - 1]!.ate, classe: 'assunto', trecho: t.slice(T[a]!.de, T[e - 1]!.ate), itens: [] }); return; }
    if (!sinal || (!q.algo && !nome && [...Array(f - p).keys()].every((k) => P.cola(r.w(p + k)) || P.segue_fraco(r.w(p + k)) || r.w(p + k) === 'uso'))) return;
    if (as === 'outro' && !nome && !q.dose) return;
    if (as === 'cuidado') { c.fora.push({ ...l, classe: 'cuidado', trecho, itens: [] }); return; }
    if (!nome && (algum(P.queixas) || algum(P.sinais)) && !algum(P.acao)) return;
    if (!nome && algum(P.parente)) { c.fora.push({ ...l, classe: 'outro', trecho, itens: [] }); return; }
    if (parte[p] === 'usa' || parte[p] === 'conta') { c.fora.push({ ...l, classe: parte[p], trecho, itens: [] }); return; }
    const [diz] = anda(r.T, a, f, 'solta');
    if (diz === 'usa' || diz === 'conta' || diz === 'parou' || diz === 'nega') { c.fora.push({ ...l, classe: diz, trecho, itens: [] }); return; }
    c.perguntas.push({ ...l, porque: 'nao_sei', trecho, itens: [], leituras: [] });
  }
}
