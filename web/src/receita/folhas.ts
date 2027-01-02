/** As folhas em que a receita sai e o que a farmácia aceita em cada uma. */
import type { Farmacia, FolhaDaReceita, ItemReceita, Receita, TipoMedicamento } from '../nucleo/tipos';
import { lista } from '../nucleo/texto';

/** A folha que o item pede. O servidor manda a mais cuidadosa; antes dele responder, vale o que a pessoa disse. */
export const folhaDe = (i: ItemReceita): TipoMedicamento => i.folha ?? i.tipo ?? 'simples';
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
/** Controlado vai em folha sozinha. */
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
