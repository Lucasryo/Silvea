/** Lê a frase de como tomar: quanto, quantas vezes e até quando. */
import type { Farmacia, FolhaDaReceita, ItemReceita, Receita, TipoMedicamento } from '../nucleo/tipos';
import { diaCurto, diaDaSemana, SEMANA, somaDias } from '../nucleo/tempo';
import { lista, remedioSolto, semAcento } from '../nucleo/texto';

export interface Leitura {
  dose: number;
  vezes: number;
  /** Horas do dia sugeridas, só para desenhar o dia. */
  horas: number[];
  quando: string;
  dias: number;
  continuo: boolean;
  /** Só se precisar: não entra no horário fixo. */
  seNecessario: boolean;
  extras: string[];
  quantidade: number;
  completa: boolean;
}

const N: Record<string, number> = {
  um: 1, uma: 1, meio: 0.5, meia: 0.5, dois: 2, duas: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, dez: 10, quatorze: 14, catorze: 14, quinze: 15, vinte: 20, trinta: 30,
};
const num = (t: string): number => N[t] ?? (parseFloat(t.replace(',', '.')) || 0);
const PAL = '\\d+(?:,\\d+)?|' + Object.keys(N).join('|');
const UNIDADE = 'comprimidos?|capsulas?|gotas?|unidades?|ml|jatos?|ampolas?|saches?|colher(?:es)?|aplicac(?:ao|oes)|adesivos?|doses?';
const POR_INTERVALO: Record<number, number[]> = { 1: [8], 2: [8, 20], 3: [6, 14, 22], 4: [6, 12, 18, 24], 6: [2, 6, 10, 14, 18, 22] };
const POR_DIA: Record<number, number[]> = { 1: [8], 2: [8, 20], 3: [8, 14, 20], 4: [8, 12, 16, 20] };
const EXTRAS: [string, RegExp][] = [
  ['junto com a comida', /(junto )?com a (comida|racao)|na comida/], ['depois de comer', /depois de comer|apos (as )?refeic/], ['em jejum', /jejum/], ['com um copo de água', /agua/], ['se tiver dor', /se tiver dor|em caso de dor/],
];

export function leInstrucao(frase: string): Leitura {
  const t = semAcento(frase).replace(/\s+/g, ' ');
  let m = new RegExp(`(?:^|\\s)(${PAL})\\s+(?:${UNIDADE})\\b`).exec(t);
  let dose = m ? num(m[1]!) : 0;
  if (m && /\be meio\b|\be meia\b/.test(t.slice(m.index, m.index + m[0].length + 8)) && dose >= 1) dose += 0.5;
  let vezes = 0;
  let horas: number[] = [];
  let quando = '';
  if ((m = /(?:\bde|\ba cada)\s+(\d+)(?:\s+em\s+\d+)?\s*(?:h\b|hs\b|horas?)/.exec(t)) && +m[1]! > 0 && +m[1]! <= 24) {
    vezes = Math.max(1, Math.round(24 / +m[1]!));
    horas = POR_INTERVALO[vezes] ?? [];
    quando = `${vezes}x por dia`;
  } else if ((m = new RegExp(`(?:^|\\s)(${PAL})\\s*(?:vezes|vez|x)\\s*(?:por|ao|no|a)\\s*dia`).exec(t))) {
    vezes = Math.round(num(m[1]!));
    horas = POR_DIA[vezes] ?? [];
    quando = `${vezes}x por dia`;
  } else {
    const v = /de manha e (?:a|de) noite|manha e noite/.test(t) ? [8, 20] : [];
    if (!v.length) {
      if (/de manha|pela manha|em jejum|cafe da manha/.test(t)) v.push(8);
      if (/no almoco|ao meio.dia/.test(t)) v.push(12);
      if (/a noite|ao deitar|antes de dormir/.test(t)) v.push(21);
    }
    if (v.length) {
      vezes = v.length;
      horas = v;
      quando = v.length > 1 ? `${v.length}x por dia` : v[0] === 8 ? 'de manhã' : v[0] === 12 ? 'no almoço' : 'à noite';
    } else if (/todos os dias|por dia|ao dia|diariamente/.test(t)) {
      vezes = 1;
      horas = [8];
      quando = '1x por dia';
    }
  }
  const continuo = /continuo/.test(t);
  let dias = 0;
  if ((m = new RegExp(`(?:^|\\s)(${PAL})\\s*(dias?|semanas?|mes(?:es)?)\\b`).exec(t))) {
    dias = Math.round(num(m[1]!) * (m[2]!.startsWith('sem') ? 7 : m[2]!.startsWith('mes') ? 30 : 1));
  }
  if (continuo && !dias) dias = 30;
  const seNecessario = /se (tiver|precisar|necessario|houver)|em caso/.test(t);
  if (seNecessario && !vezes && dose) {
    vezes = 1;
    quando = 'se precisar';
  }
  return {
    dose, vezes, horas, quando, dias, continuo, seNecessario,
    extras: EXTRAS.filter(([, r]) => r.test(t)).map(([n]) => n),
    quantidade: dose && vezes && dias ? Math.ceil(dose * vezes * dias) : 0,
    completa: Boolean(dose && vezes && dias),
  };
}

const INVARIAVEL = /^(ml|mg|g)$/;
export function unidades(un: string, n: number): string {
  if (n <= 1 || INVARIAVEL.test(un)) return un;
  return un.endsWith('ão') ? `${un.slice(0, -2)}ões` : /[rz]$/.test(un) ? `${un}es` : `${un}s`;
}
export const feminina = (un: string): boolean => /a$|ão$|^colher|^dose/.test(un);
/** `meio comprimido`, `2 cápsulas`. */
export function doseFalada(dose: number, un: string): string {
  if (dose === 0.5) return `${feminina(un) ? 'meia' : 'meio'} ${un}`;
  return `${String(dose).replace('.', ',')} ${unidades(un, dose)}`;
}

/** O que oferecer para completar a frase, sempre o próximo pedaço que falta. */
export function dicas(l: Leitura, un: string, bicho = false): { t: string; junta: string }[] {
  const s = (t: string, junta = ' '): { t: string; junta: string } => ({ t, junta });
  if (!l.dose) return [s(`1 ${un}`), s(`2 ${unidades(un, 2)}`), s(`${feminina(un) ? 'meia' : 'meio'} ${un}`)];
  if (!l.vezes) return [s('de 8 em 8 horas'), s('de 12 em 12 horas'), s('uma vez por dia'), s('à noite')];
  if (!l.dias) return [s('por 5 dias'), s('por 7 dias'), s('por 10 dias'), s('uso contínuo', ', ')];
  return (bicho ? ['junto com a comida', 'em jejum', 'se tiver dor'] : ['depois de comer', 'com um copo de água', 'se tiver dor']).filter((x) => !l.extras.includes(x)).map((x) => s(x, ', '));
}
export function completa(frase: string, d: { t: string; junta: string }): string {
  const base = frase.trim().replace(/,$/, '');
  return base ? base + d.junta + d.t : d.t;
}

/** `sexta, 25/12`: o último dia de uso. */
export function ate(hoje: string, dias: number): string {
  const d = somaDias(hoje, dias - 1);
  return `${SEMANA[diaDaSemana(d)]}, ${diaCurto(d)}`;
}

/** A quantidade que fica depois de mudar a frase: a digitada à mão continua, a que saiu da conta acompanha a duração. */
export function totalDepois(i: Pick<ItemReceita, 'quantidade'> & { total: number }, era: string, agora: string): number {
  const antes = leInstrucao(era).quantidade, nova = leInstrucao(agora).quantidade;
  const digitada = i.total || (i.quantidade && i.quantidade !== antes ? i.quantidade : 0);
  return nova && nova !== antes ? 0 : digitada;
}
export function itemDe(
  r: { id: string | null; nome: string; unidade: string; tipo: TipoMedicamento },
  frase: string,
  quantidade = 0,
): ItemReceita {
  const l = leInstrucao(frase);
  // Fora destas faixas o servidor recusa: melhor aparecer como "falta dizer" do que sumir com o resto.
  const cabe = (n: number, max: number): number | null => (n > 0 && n <= max ? n : null);
  return {
    medicamento_id: r.id, nome: r.nome, unidade: r.unidade, tipo: r.tipo,
    dose: cabe(l.dose, 1000),
    vezes: l.quando === 'se precisar' ? null : cabe(l.vezes, 24),
    se_precisar: l.seNecessario,
    // Uso contínuo não tem último dia: os 30 só servem para sugerir a quantidade.
    dias: l.continuo ? null : cabe(l.dias, 365),
    continuo: l.continuo,
    instrucao: frase,
    quantidade: cabe(quantidade || l.quantidade, 2000),
  };
}

/** A frase inteira de como tomar. Quando ela não diz a dose que está nos campos, a dose vem na frente, como no papel. */
export function comoTomar(i: ItemReceita): string {
  const t = (i.instrucao ?? '').trim();
  const l = leInstrucao(t);
  const falta = (i.dose && !l.dose) || (i.vezes && !l.vezes) || (i.se_precisar && !l.seNecessario) || (i.dias && !l.dias) || (i.continuo && !l.continuo);
  if (!falta || !i.dose) return t;
  const v = i.vezes;
  const vezes = !v ? '' : v === 1 ? ' uma vez por dia' : i.se_precisar ? ` até ${v} vezes por dia` : v <= 12 && 24 % v === 0 ? ` de ${24 / v} em ${24 / v} horas` : ` ${v} vezes por dia`;
  const ateQuando = i.dias ? `por ${i.dias} ${i.dias === 1 ? 'dia' : 'dias'}` : i.continuo ? 'uso contínuo' : '';
  return [doseFalada(i.dose, i.unidade) + vezes, i.se_precisar ? 'se precisar' : '', ateQuando, t && t[0]!.toLowerCase() + t.slice(1)].filter(Boolean).join(', ');
}

/** O que falta dizer neste item, em palavras. Vazio quando está completo. */
export function faltaDe(i: ItemReceita): string {
  if (!i.dose) return 'quanto tomar';
  if (!i.vezes && !i.se_precisar) return 'quantas vezes';
  if (!i.dias && !i.continuo) return 'até quando';
  return i.quantidade ? '' : 'a quantidade';
}

/** A folha que o item pede. O servidor manda a mais cuidadosa; antes dele responder, vale o que a pessoa disse. */
export const folhaDe = (i: ItemReceita): TipoMedicamento => i.folha ?? i.tipo;
/** Controlado vai em folha sozinha. Vias e validade não aparecem: ainda dependem de conferência. */
/** Listas A e B da Portaria 344: só no talonário oficial. A receita impressa não serve na farmácia. */
export const deTalonario = (i: Pick<ItemReceita, 'lista'>): boolean => Boolean(i.lista && !['C1', 'C5'].includes(i.lista));
const TIPO_FOLHA: Record<FolhaDaReceita['tipo'], string> = { simples: 'Receita', antimicrobiano: 'Antibiótico', retida: 'Retida na farmácia', controle_especial: 'Controle especial', cuidado: 'Prescrição', notificacao: 'Talonário' };
/** As folhas que saem em PDF, na ordem do servidor. A de talonário fica de fora: é escrita à mão. */
export function folhasProntas(r: Pick<Receita, 'id' | 'folhas'>): { nome: string; caminho: string }[] {
  const l = (r.folhas ?? []).map((f, i) => ({ f, i })).filter(({ f }) => f.tipo !== 'notificacao');
  return l.map(({ f, i }) => {
    const iguais = l.filter((x) => x.f.tipo === f.tipo);
    return { nome: TIPO_FOLHA[f.tipo] + (iguais.length > 1 ? ` ${iguais.findIndex((x) => x.i === i) + 1}` : ''), caminho: `/receitas/${r.id}/papel?folha=${i}` };
  });
}
/** Uma linha por tipo de folha: duas de controle especial dizem a mesma coisa. */
export function naFarmacia(l: FolhaDaReceita[]): ({ nome: string } & Farmacia)[] {
  return l.flatMap((f, i) => (f.farmacia && l.findIndex((x) => x.tipo === f.tipo) === i ? [{ nome: TIPO_FOLHA[f.tipo], ...f.farmacia }] : []));
}
/** As folhas que o certificado não assinou, quando ele assinou as outras ou nem podia: a pessoa imprime e assina à mão. */
export const faltaCaneta = (l: FolhaDaReceita[]): string[] => [...new Set(l.filter((f) => f.papel && !f.papel.digital && f.farmacia?.eletronica === false).map((f) => TIPO_FOLHA[f.tipo].toLowerCase()))];
export function folhas(itens: ItemReceita[]): { controlada: boolean; itens: ItemReceita[] }[] {
  const c = itens.filter((i) => folhaDe(i) === 'controlado');
  const s = itens.filter((i) => folhaDe(i) !== 'controlado');
  const r = [];
  if (s.length || !c.length) r.push({ controlada: false, itens: s });
  if (c.length) r.push({ controlada: true, itens: c });
  return r;
}

const U = ['zero', 'um', 'dois', 'três', 'quatro', 'cinco', 'seis', 'sete', 'oito', 'nove', 'dez', 'onze', 'doze', 'treze', 'quatorze', 'quinze', 'dezesseis', 'dezessete', 'dezoito', 'dezenove'];
const D = ['', '', 'vinte', 'trinta', 'quarenta', 'cinquenta', 'sessenta', 'setenta', 'oitenta', 'noventa'];
const C = ['', 'cento', 'duzentos', 'trezentos', 'quatrocentos', 'quinhentos', 'seiscentos', 'setecentos', 'oitocentos', 'novecentos'];
/** Receita de controle especial leva a quantidade por extenso. */
export function extenso(n: number): string {
  if (n === 100) return 'cem';
  if (n < 20) return U[n] ?? String(n);
  if (n < 100) return D[Math.floor(n / 10)]! + (n % 10 ? ` e ${U[n % 10]}` : '');
  if (n < 1000) return C[Math.floor(n / 100)]! + (n % 100 ? ` e ${extenso(n % 100)}` : '');
  return String(n);
}

/** O dia da pessoa: a cada hora, o que tomar. E, fora do relógio, as notas. */
export function diaDela(itens: ItemReceita[], hoje: string): { horas: { h: number; toma: string[] }[]; notas: { nome: string; texto: string }[] } {
  const por = new Map<number, string[]>();
  const notas: { nome: string; texto: string }[] = [];
  for (const i of itens) {
    const l = leInstrucao(comoTomar(i));
    if (!l.dose || !l.vezes) {
      notas.push({ nome: i.nome, texto: 'falta dizer como tomar.' });
      continue;
    }
    const q = doseFalada(l.dose, i.unidade);
    const ex = l.extras.filter((x) => x !== 'se tiver dor').join(', ');
    if (l.seNecessario) {
      const max = l.quando === 'se precisar' ? '' : `, no máximo ${l.vezes} ${l.vezes === 1 ? 'vez' : 'vezes'} por dia`;
      notas.push({ nome: i.nome, texto: `${l.extras.includes('se tiver dor') ? 'só se tiver dor' : 'só se precisar'}, ${q}${max}${ex ? `, ${ex}` : ''}.` });
      continue;
    }
    for (const h of l.horas) por.set(h, [...(por.get(h) ?? []), `${q} de ${i.nome}`]);
    if (l.dias) notas.push({ nome: i.nome, texto: `${l.continuo ? 'todos os dias' : l.dias === 1 ? 'só hoje' : `até ${ate(hoje, l.dias)}`}${ex ? `, ${ex}` : ''}.` });
  }
  return { horas: [...por].sort((a, b) => a[0] - b[0]).map(([h, toma]) => ({ h, toma })), notas };
}

/** Separa o remédio e o jeito de tomar de uma frase da evolução. */
export function doTexto(frase: string): { nome: string; como: string } | null {
  const m = /\b(?:renovo|renovar|prescrevo|receito|in[ií]cio)\s+(?:o |a |uso de )?(\p{L}[\p{L}-]{3,}(?:\s+\p{L}(?=\s|$))?(?:\s+\d[\d.,]*\s*(?:mg|mcg|ui|ml|g)\b)?)[\s,:]*(.*)$/iu.exec(frase.trim());
  return m ? { nome: m[1]!.trim(), como: m[2]!.replace(/[.;]\s*$/, '').trim() } : remedioSolto(frase);
}

const EM_USO = / pela receita de (\S+)\.$/;
/** Avisos de "já está em uso" iguais, só com a data da receita diferente, viram um. `ids` guarda todos, para a ciência valer por cada um. */
export function juntaEmUso<A extends { id: string; chave: string; texto: string; trava: boolean }>(l: A[]): (A & { ids: string[] })[] {
  const r: (A & { ids: string[]; datas: string[]; base: string })[] = [];
  for (const a of l) {
    const m = a.trava ? null : EM_USO.exec(a.texto);
    const base = m ? a.texto.slice(0, m.index) : '';
    const ja = m && r.find((x) => x.chave === a.chave && x.base === base);
    if (!ja) r.push({ ...a, ids: [a.id], datas: m ? [m[1]!] : [], base });
    else {
      ja.ids.push(a.id);
      if (!ja.datas.includes(m[1]!)) ja.datas.push(m[1]!);
      if (ja.datas.length > 1) ja.texto = `${base} pelas receitas de ${lista(ja.datas)}.`;
    }
  }
  return r;
}
