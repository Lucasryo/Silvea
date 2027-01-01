import type { Farmacia, FolhaDaReceita, ItemReceita, Receita, TipoMedicamento } from '../nucleo/tipos';
import { diaCurto, diaDaSemana, SEMANA, somaDias } from '../nucleo/tempo';
import { lista } from '../nucleo/texto';
import { leInstrucao, type Leitura } from './prazos';
import { temDiasCertos } from './ritmo';
import { comoTomar, doseFalada, feminina, unidades } from './tomar';
import { mesmaUnidade, semUnidade } from './unidade';

export { leInstrucao } from './prazos';
export { comoTomar, doseFalada, unidades } from './tomar';

/** O que oferecer para completar a frase, sempre o próximo pedaço que falta. */
export function dicas(l: Leitura, un: string, bicho = false): { t: string; junta: string }[] {
  const s = (t: string, junta = ' '): { t: string; junta: string } => ({ t, junta });
  // O número está na frase e não foi entendido: somar outra dose poria duas no papel.
  if (!l.dose && l.sobra.some((x) => /\d/.test(x))) return [];
  if (!l.dose && !un) return [s('1 comprimido'), s('1 cápsula'), s('1 jato'), s('1 aplicação')];
  if (!l.dose) return [s(`1 ${un}`), s(`2 ${unidades(un, 2)}`), s(`${feminina(un) ? 'meia' : 'meio'} ${un}`)];
  if (!l.vezes) return [s('de 8 em 8 horas'), s('de 12 em 12 horas'), s('uma vez por dia'), s('à noite')];
  if (!l.dias) return [s('por 5 dias'), s('por 7 dias'), s('por 10 dias'), s('uso contínuo', ', ')];
  return (bicho ? ['junto com a comida', 'em jejum', 'se tiver dor'] : ['depois de comer', 'com um copo de água', 'se tiver dor']).filter((x) => !l.extras.includes(x)).map((x) => s(x, ', '));
}
export function completa(frase: string, d: { t: string; junta: string }): string {
  const base = frase.trim().replace(/,$/, '');
  // Quanto tomar vem antes de quando: "1 comprimido de 12 em 12 horas".
  if (base && leInstrucao(d.t).dose && !leInstrucao(base).dose) return `${d.t} ${base[0]!.toLowerCase()}${base.slice(1)}`;
  return base ? base + d.junta + d.t : d.t;
}

/** `sexta, 25/12`: o último dia de uso. */
export function ate(hoje: string, dias: number): string {
  const d = somaDias(hoje, dias - 1);
  return `${SEMANA[diaDaSemana(d)]}, ${diaCurto(d)}`;
}

/** Com começo marcado na frase, o último dia não se conta de hoje: fica só a duração. */
export const ateQuando = (frase: string, hoje: string, dias: number): string => (/\b(?:a partir|inici|come[cç]|amanh[aã])/i.test(frase) ? `${dias} ${dias === 1 ? 'dia' : 'dias'}` : ate(hoje, dias));
/** `1 comprimido`, ou o que a pessoa soma no dia quando cada hora tem a sua dose. */
export const quantoFalado = (l: Leitura, dose: number, un: string): string => (l.incerta ? 'muda, como na frase' : new Set(l.doses).size > 1 ? `${doseFalada(l.porDia, un)} no dia` : doseFalada(dose, un));

/** A quantidade que fica depois de mudar a frase: a digitada à mão continua, a que saiu da conta acompanha a duração. */
export function totalDepois(i: Pick<ItemReceita, 'quantidade'> & { total: number }, era: string, agora: string): number {
  const antes = leInstrucao(era).quantidade, nova = leInstrucao(agora).quantidade;
  // Passou a ser em dias certos: a conta de todo dia não serve mais, nem a digitada para ela.
  if (temDiasCertos(agora) && !temDiasCertos(era)) return 0;
  const digitada = i.total || (i.quantidade && i.quantidade !== antes ? i.quantidade : 0);
  return nova && nova !== antes ? 0 : digitada;
}
export function itemDe(
  r: { id: string | null; nome: string; unidade: string; tipo?: TipoMedicamento | undefined; tipo_dito?: boolean | undefined },
  frase: string,
  quantidade = 0,
): ItemReceita {
  const l = leInstrucao(frase);
  // Fora destas faixas o servidor recusa: melhor aparecer como "falta dizer" do que sumir com o resto.
  const cabe = (n: number, max: number): number | null => (n > 0 && n <= max ? n : null);
  // Fora do catálogo, a unidade é a da frase. No catálogo, "10 ml" de um remédio em gotas não vira 10 gotas: a dose espera.
  const unidade = r.id || !l.un ? r.unidade : l.un, outra = Boolean(l.un && unidade && !mesmaUnidade(l.un, unidade, l.dose));
  return {
    medicamento_id: r.id, nome: r.nome, unidade, ...(r.tipo && { tipo: r.tipo }), ...(r.tipo && r.tipo_dito && !r.id && { tipo_dito: true }),
    dose: outra ? null : cabe(l.dose, 1000),
    vezes: l.quando === 'se precisar' ? null : cabe(l.vezes, 24),
    se_precisar: l.seNecessario,
    // Uso contínuo não tem último dia: os 30 só servem para sugerir a quantidade.
    // Com os dois na frase, nenhum vale até a pessoa escolher.
    dias: l.continuo ? null : cabe(l.dias, 365),
    continuo: l.continuo && !l.dois,
    instrucao: frase,
    quantidade: cabe(quantidade || (outra ? 0 : l.quantidade), 2000),
  };
}

/** O que falta dizer neste item, em palavras. Vazio quando está completo. */
export function faltaDe(i: ItemReceita): string {
  if (i.falta_tipo) return 'o tipo de receita';
  const { dois, sobra, un, dose, escrito } = leInstrucao(i.instrucao);
  const outra = Boolean(un && i.unidade && !mesmaUnidade(un, i.unidade, dose));
  if (!i.dose || (outra && i.medicamento_id && dose % 1)) return outra ? `quanto tomar em ${unidades(i.unidade, 2)}` : 'quanto tomar';
  if (sobra.length) return `conferir “${sobra[0]}”`;
  if (semUnidade(i)) return 'a unidade: comprimido, gota, ml';
  if (!i.vezes && !i.se_precisar) return 'quantas vezes';
  if (dois) return `escolher entre ${dois} e uso contínuo`;
  if (!i.dias && !i.continuo) return /\bat[eé] (?:o )?(?:dia )?\d{1,2}\/|\d (?:a|ou) \d+ (?:dias|semanas|meses)\b/.test(escrito) ? 'até quando, em dias' : 'até quando';
  return i.quantidade ? '' : 'a quantidade';
}

/** A folha que o item pede. O servidor manda a mais cuidadosa; antes dele responder, vale o que a pessoa disse. */
export const folhaDe = (i: ItemReceita): TipoMedicamento => i.folha ?? i.tipo ?? 'simples';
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
    const como = comoTomar(i), l = leInstrucao(como);
    if (!l.dose || !l.vezes) {
      notas.push({ nome: i.nome, texto: 'falta dizer como tomar.' });
      continue;
    }
    const q = doseFalada(l.dose, i.unidade);
    const ex = l.extras.filter((x) => x !== 'se tiver dor').join(', ');
    // Fora do todo dia, vale a frase de quem receitou, inteira: resumo aqui já disse "todos os dias" de um dia sim, dia não.
    const certos = !l.dois && temDiasCertos(como);
    if (certos) notas.push({ nome: i.nome, texto: `como está na receita: ${como.replace(/[\s.]+$/, '')}.${l.continuo || !l.dias ? '' : ` Até ${ate(hoje, l.dias)}.`}` });
    if (certos && l.seNecessario) continue;
    if (l.seNecessario) {
      const max = l.quando === 'se precisar' ? '' : `, no máximo ${l.vezes} ${l.vezes === 1 ? 'vez' : 'vezes'} por dia`;
      notas.push({ nome: i.nome, texto: `${l.extras.includes('se tiver dor') ? 'só se tiver dor' : 'só se precisar'}, ${q}${max}${ex ? `, ${ex}` : ''}.` });
      continue;
    }
    // Dose que muda no meio do tratamento não cabe num dia desenhado: vale a frase de quem receitou, inteira.
    if (l.incerta) {
      if (!certos) notas.push({ nome: i.nome, texto: `como está na receita: ${como.replace(/[\s.]+$/, '')}.` });
      continue;
    }
    l.horas.forEach((h, n) => por.set(h, [...(por.get(h) ?? []), `${doseFalada(l.doses[n]!, i.unidade)} de ${i.nome}${certos ? ', nos dias da receita' : ''}`]));
    if (certos) continue;
    if (l.dois) notas.push({ nome: i.nome, texto: `${i.continuo ? `a receita diz ${l.dois} e também uso contínuo. Confirme com quem receitou` : 'falta escolher até quando'}${ex ? `, ${ex}` : ''}.` });
    else if (l.dias) notas.push({ nome: i.nome, texto: `${l.continuo ? 'todos os dias' : l.dias === 1 ? 'só hoje' : `até ${ate(hoje, l.dias)}`}${ex ? `, ${ex}` : ''}.` });
  }
  return { horas: [...por].sort((a, b) => a[0] - b[0]).map(([h, toma]) => ({ h, toma })), notas };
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

type DoItem = Pick<ItemReceita, 'medicamento_id' | 'nome'>;
export const jaTem = (linhas: DoItem[], i: DoItem): boolean => linhas.some((x) => (i.medicamento_id ? x.medicamento_id === i.medicamento_id : x.nome === i.nome));
/** O que "Repetir a última" traz: tudo o que a receita tinha e ainda não está nesta, na ordem em que foi escrita. */
export const paraRepetir = <T extends DoItem>(ultima: T[], linhas: DoItem[]): T[] => ultima.filter((i) => !jaTem(linhas, i));
