import { reais } from '../nucleo/dinheiro';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

/** O que a prefeitura pede de quem recebe a nota. */
export interface DadosDaNota { documento: string; nome: string; cep: string; endereco: string; numero: string; complemento: string | null; bairro: string; cidade: string; uf: string }
export type EstadoDaNota = 'cancelar' | 'falta' | 'sem_dados' | 'emitida' | 'cancelada';
export interface NotaDoMes { id: Id; nome: string; valor: Centavos; em: Dia | null; numero: string | null; nota_em: Dia | null; nota_valor: Centavos | null; nota_cancelada_em: Dia | Instante | null; de: DadosDaNota | null; estado: EstadoDaNota }
export interface DoMes { mes: string; itens: NotaDoMes[] }

export const ESTADO: Record<EstadoDaNota, { t: string; faz: string; tom: string }> = {
  cancelar: { t: 'Cancelar a nota', faz: 'Resolver', tom: 'critico' },
  falta: { t: 'Falta emitir', faz: 'Anotar', tom: 'atencao' },
  sem_dados: { t: 'Faltam os dados', faz: 'Anotar', tom: 'atencao' },
  emitida: { t: 'Nota', faz: 'Ver', tom: 'feito' },
  cancelada: { t: 'Cancelada', faz: 'Ver', tom: 'feito' },
};
/** `AAAA-MM` de tantos meses depois. */
export function outroMes(mes: string, n: number): string {
  const t = Number(mes.slice(0, 4)) * 12 + Number(mes.slice(5, 7)) - 1 + n;
  return `${Math.floor(t / 12)}-${String((t % 12) + 1).padStart(2, '0')}`;
}
export const documentoDe = (d: string): string => (d.length === 11 ? d.replace(/(\d{3})(\d{3})(\d{3})(\d{2})/, 'CPF $1.$2.$3-$4') : d.replace(/(.{2})(.{3})(.{3})(.{4})(.{2})/, 'CNPJ $1.$2.$3/$4-$5'));
/** Os dados do jeito que se copia para o site da prefeitura. */
export function deQuem(i: NotaDoMes, mes: string): string {
  const d = i.de;
  if (!d) return '';
  return [d.nome, documentoDe(d.documento), `${d.endereco}, ${d.numero}${d.complemento ? `, ${d.complemento}` : ''}`, `${d.bairro}, ${d.cidade}, ${d.uf}. CEP ${d.cep.replace(/^(\d{5})(\d{3})$/, '$1-$2')}`, `Uso do sistema Silvea em ${mes}: ${reais(i.valor)}`].join('\n');
}
export function resumeNotas(l: NotaDoMes[]): string {
  const n = (...e: EstadoDaNota[]): number => l.filter((i) => e.includes(i.estado)).length;
  const faltam = n('falta', 'sem_dados'), voltou = n('cancelar');
  if (!l.length) return '';
  const partes = [voltou && plural(voltou, 'nota para cancelar', 'notas para cancelar'), faltam && `${faltam === 1 ? 'falta' : 'faltam'} ${plural(faltam, 'nota', 'notas')}`].filter(Boolean).join(', ');
  return partes ? `${partes[0]!.toUpperCase()}${partes.slice(1)}.` : 'Todas as notas do mês estão emitidas.';
}
