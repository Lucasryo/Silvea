import { semAcento } from '../nucleo/texto';

/**
 * A frase com lápis: o que uma regra já leu fica riscado, e a regra seguinte só enxerga o resto. O texto liso
 * (sem acento, minúsculo) tem sempre o mesmo tamanho do original, para cada campo saber de que pedaço veio.
 */
export class Riscada {
  readonly o: string;
  #t: string;
  readonly liso: string;
  constructor(o: string) {
    this.o = o;
    this.#t = this.liso = plano(o);
  }
  get resta(): string {
    return this.#t;
  }
  acha(r: RegExp): RegExpExecArray | null {
    return r.exec(this.#t);
  }
  risca(ini: number, fim: number): string {
    this.#t = this.#t.slice(0, ini) + '|'.repeat(fim - ini) + this.#t.slice(fim);
    return this.o.slice(ini, fim).trim();
  }
  /** Acha, risca e devolve com o pedaço do original. */
  pega(r: RegExp): { m: RegExpExecArray; trecho: string; i: number } | null {
    const m = this.acha(r);
    return m && { m, i: m.index, trecho: this.risca(m.index, m.index + m[0].length).replace(/^[\s,.:;]+|[\s,.:;]+$/g, '') };
  }
}
/** Letra por letra, para nunca mudar de tamanho. */
export const plano = (t: string): string => [...t.normalize('NFC')].map((c) => (c.length === 1 ? (semAcento(c)[0] ?? c) : '  ')).join('');

const UM: Record<string, number> = { dois: 2, duas: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, nove: 9, dez: 10, onze: 11, doze: 12, treze: 13, quatorze: 14, catorze: 14, quinze: 15, dezesseis: 16, dezessete: 17, dezoito: 18, dezenove: 19 };
const DEZ: Record<string, number> = { vinte: 20, trinta: 30, quarenta: 40, cinquenta: 50, sessenta: 60, setenta: 70, oitenta: 80, noventa: 90 };
const CEM: Record<string, number> = { cem: 100, cento: 100, duzentos: 200, trezentos: 300, quatrocentos: 400, quinhentos: 500, seiscentos: 600, setecentos: 700, oitocentos: 800, novecentos: 900 };
/** `cento e vinte e cinco` vira `125`. "Um" e "uma" ficam: quase sempre são artigo. */
function numeros(t: string): string {
  const p = t.split(' ');
  const r: string[] = [];
  const limpo = (x: string | undefined): string => semAcento(x ?? '').replace(/[,.;:]$/, '');
  for (let i = 0; i < p.length; i++) {
    let v = 0, n = i, nivel = 4;
    for (;;) {
      const w = limpo(p[n]);
      const grau = w === 'mil' ? 3.5 : w in CEM ? 3 : w in DEZ ? 2 : w in UM || (nivel < 3 && /^uma?$/.test(w)) ? 1 : 0;
      if (!grau || grau >= nivel) break;
      if (w === 'mil') v = 1000;
      else if (limpo(p[n + 1]) === 'mil' && grau === 1) (v = UM[w]! * 1000), n++;
      else v += CEM[w] ?? DEZ[w] ?? UM[w] ?? 1;
      nivel = w === 'mil' || v >= 1000 && v % 1000 === 0 ? 3.4 : grau;
      n++;
      if (/[,.;:]$/.test(p[n - 1]!)) break;
      if (limpo(p[n]) === 'e' && nivel > 1) {
        const q = limpo(p[n + 1]);
        const g = q in CEM ? 3 : q in DEZ ? 2 : q in UM || /^uma?$/.test(q) ? 1 : 0;
        if (g && g < nivel) n++;
        else break;
      } else if (nivel !== 3.4) break;
    }
    if (!v) r.push(p[i]!);
    else {
      r.push(String(v) + (/[,.;:]$/.exec(p[n - 1]!)?.[0] ?? ''));
      i = n - 1;
    }
  }
  return r.join(' ');
}

const CHAVES = ('marcar remarcar desmarcar cancelar agendar encaixar atestado receita receitar prescrever retorno encaminhar encaminhamento hemograma pedido pedir exame exames recado tarefa lembrar bloquear fechar imprimir '
  + 'atrasada atrasado minutos minuto comprimido comprimidos capsula gotas amanha segunda terca quarta quinta sexta sabado domingo receber cobrar despesa semana semanas afastamento avisar estoque agenda horas credito debito dinheiro mensagem consulta remarca desmarca cancela encaixa').split(' ');
const CONHECE = new Set(CHAVES);
/** Palavra de verdade que fica a uma letra de uma chave: não se mexe. */
const DE_VERDADE = new Set('fecha feche cobra cobre avise lembre encaixe receito receite cancele marque marcal marcam marca marcas marcos quinto quarto segundo terco sexto pegar pagar cobrir recebeu recebem recebe receitou receitar agente agendou agendas semanal seman horta hora exames exame peidos pedida perder medir minutas cancelou cancelada encaixou encaixam retornou retorna retomo atestados receitas recados recadinho tarefas consultas consultar consulte agendada atrasados atrasadas atrasa quinta quarta fechou fechada credita debita lembra lembrei lembram avisa avisou avisam gota capsulas'.split(' '));
/** Quantas letras de diferença, contando troca de vizinhas como uma. */
export function distancia(a: string, b: string): number {
  const d = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array<number>(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) d[0]![j] = j;
  for (let i = 1; i <= a.length; i++) {
    for (let j = 1; j <= b.length; j++) {
      const igual = a[i - 1] === b[j - 1] ? 0 : 1;
      d[i]![j] = Math.min(d[i - 1]![j]! + 1, d[i]![j - 1]! + 1, d[i - 1]![j - 1]! + igual);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d[i]![j] = Math.min(d[i]![j]!, d[i - 2]![j - 2]! + 1);
    }
  }
  return d[a.length]![b.length]!;
}
const ACENTO: Record<string, string> = { amanha: 'amanhã', terca: 'terça', sabado: 'sábado', capsula: 'cápsula', credito: 'crédito', debito: 'débito' };
const CURTAS: Record<string, string> = { vc: 'você', qdo: 'quando', tb: 'também', tbm: 'também', amnh: 'amanhã', amh: 'amanhã', hj: 'hoje', pq: 'porque', qta: 'quarta', p: 'para', c: 'com', pfv: 'por favor', dps: 'depois', msg: 'mensagem', min: 'min', rx: 'raio X', obg: '' };
/** O que se digita com pressa no celular, conforme o que vem do lado: "3 dias d atestado", "q ela chegou". "Vitamina D" e "coenzima Q10" ficam. */
function pressa(s: string, antes: string, depois: string): string | null {
  if (s === 'qto' || s === 'qtos' || s === 'qta' && /^(?:gente|coisa)/.test(depois)) return s === 'qtos' ? 'quantos' : s === 'qto' ? 'quanto' : 'quanta';
  if (s === 'q') return /^\d/.test(depois) || /^coenzima$/.test(antes) ? null : 'que';
  if (s === 'd') return /^(?:vitamina|vit|hepatite|complexo)$/.test(antes) || !/^(?:\d|[a-z]{3,})/.test(depois) ? null : 'de';
  if (s === 'n') return /^(?:vem|vai|pode|quer|marca|esquece|deixa|veio|chegou|atende|vou|tem|ta|consegue)$/.test(depois) ? 'não' : null;
  return s in CURTAS && s !== 'min' ? CURTAS[s]! : null;
}
/** Só as abreviaturas, sem mexer em mais nada: é o que a pergunta precisa. */
export function porInteiro(t: string): string {
  const p = t.split(' ');
  const so = (x: string | undefined): string => semAcento(x ?? '').replace(/[^a-z0-9]/g, '');
  return p.map((w, i) => {
    const [, a = '', meio = '', z = ''] = /^([^\p{L}]*)(.*?)([^\p{L}]*)$/u.exec(w) ?? [];
    const x = /\d/.test(w) ? null : pressa(semAcento(meio), so(p[i - 1]), so(p[i + 1]));
    return x === null ? w : a + x + z;
  }).join(' ');
}
/** Só corrige palavra-chave. Nome de gente (com maiúscula, ou logo depois de "para a") nunca é mexido. */
function corrige(t: string): string {
  const p = porInteiro(t).split(' ');
  return p
    .map((w, i) => {
      const [, a = '', meio = '', z = ''] = /^([^\p{L}]*)(.*?)([^\p{L}]*)$/u.exec(w) ?? [];
      const s = semAcento(meio);
      if (s.length < 5 || CONHECE.has(s) || DE_VERDADE.has(s) || /\d|(?:ou|iu|eu|ei|ndo|va|am)$/.test(s) || (i > 0 && /^\p{Lu}/u.test(meio))) return w;
      if (/^(dona|seu|sr|sra|dra?|paciente)$/.test(semAcento(p[i - 1] ?? '').replace('.', ''))) return w;
      const max = s.length >= 9 ? 2 : 1;
      let bom = '', d = max + 1;
      for (const k of CHAVES) {
        if (k[0] !== s[0] || Math.abs(k.length - s.length) > max) continue;
        const x = distancia(s, k);
        if (x < d) [bom, d] = [k, x];
      }
      return bom ? a + (ACENTO[bom] ?? bom) + z : w;
    })
    .filter(Boolean)
    .join(' ');
}
/** A frase como a Silvea leu: números em algarismo e palavra trocada no dedo no lugar. */
export function arruma(frase: string): string {
  const t = frase.normalize('NFC').replace(/[\u2013\u2014]/g, ',').replace(/["“”]/g, '').replace(/\s+/g, ' ').trim().slice(0, 600);
  return numeros(corrige(t.replace(/([,;])(?=[^\s\d])/g, '$1 ')));
}
