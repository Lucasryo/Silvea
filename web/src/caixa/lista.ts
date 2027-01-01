/** O que a tabela do caixa mostra: filtro, busca e ordem. Tudo na mão, sem ir ao servidor de novo. */
import { qualParcela, type Forma, type Lancamento, type Mes, type SomasCaixa } from '../dinheiro/tipos';
import { mesDe } from '../dinheiro/mes';
import { procura } from '../nucleo/dinheiro';
import { diaCurto } from '../nucleo/tempo';
import type { Centavos, Dia } from '../nucleo/tipos';
import { formaDe, nomeCategoria } from './rio';

export type Estado = 'espera' | 'feito' | 'cancelado' | 'tudo';
export type Sentido = 'tudo' | Lancamento['tipo'];
export type Coluna = 'dia' | 'quem' | 'valor';
export interface Filtro { estado: Estado; sentido: Sentido; dia: Dia | null; busca: string; ordem: { por: Coluna; desce: boolean } }

export const doEstado = (l: Lancamento, e: Estado): boolean => e === 'tudo' || l.situacao === (e === 'espera' ? 'previsto' : e === 'feito' ? 'confirmado' : 'cancelado');
export const quem = (l: Lancamento): string => l.paciente?.nome ?? l.convenio?.nome ?? l.descricao;
/** O que vem apagado ao lado do nome. */
export const oque = (l: Lancamento): string => [quem(l) === l.descricao ? '' : l.descricao.replace(`, ${quem(l)}`, ''), qualParcela(l, '')].filter(Boolean).join(', ');

export function filtra(itens: Lancamento[], f: Filtro): Lancamento[] {
  const acha = f.busca.trim() ? procura(f.busca) : null;
  const v = itens.filter((l) => {
    if (!doEstado(l, f.estado) || (f.sentido !== 'tudo' && l.tipo !== f.sentido) || (f.dia && l.dia !== f.dia)) return false;
    return !acha || acha(`${quem(l)} ${l.descricao} ${nomeCategoria(l.categoria)} ${formaDe(l.forma)} ${diaCurto(l.dia)}`, l.valor);
  });
  const s = f.ordem.desce ? -1 : 1;
  const de = f.ordem.por;
  return v.sort((a, b) => s * (de === 'valor' ? a.valor - b.valor : de === 'quem' ? quem(a).localeCompare(quem(b), 'pt-BR') : a.dia < b.dia ? -1 : a.dia > b.dia ? 1 : 0) || b.valor - a.valor || (a.id < b.id ? -1 : 1));
}

/** Uma mudança pedida em lote e ainda não mandada: a tela já mostra como fica. */
export type Feito = { l: Lancamento } & ({ faz: 'confirmar'; forma: Forma; taxa: Centavos; /** O dia em que entrou ou saiu. */ dia: Dia } | { faz: 'cancelar'; motivo: string });
export function aplica(itens: Lancamento[], v: Feito[], mes: Mes): Lancamento[] {
  if (!v.length) return itens;
  const m = new Map(v.map((x) => [x.l.id, x]));
  return itens.map((l): Lancamento => {
    const x = m.get(l.id);
    if (!x || x.l.versao !== l.versao) return l;
    return x.faz === 'cancelar' ? { ...l, situacao: 'cancelado', cancelado_motivo: x.motivo } : { ...l, situacao: 'confirmado', forma: x.forma, taxa: x.taxa, dia: x.dia, atrasado: false };
  }).filter((l) => mesDe(l.dia) === mes);
}
export function somas(s: SomasCaixa, v: Feito[], mes: Mes): SomasCaixa {
  const r = { ...s };
  for (const x of v) {
    const entra = x.l.tipo === 'entrada';
    r[entra ? 'a_entrar' : 'a_sair'] -= x.l.valor;
    if (x.faz === 'cancelar' || mesDe(x.dia) !== mes) continue;
    r[entra ? 'entrou' : 'saiu'] += x.l.valor;
    r.taxas += x.taxa;
  }
  return r;
}
