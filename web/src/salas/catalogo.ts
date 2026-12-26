import { semAcento } from '../nucleo/texto';
import type { Centavos, Id } from '../nucleo/tipos';

/** O que a clínica arruma para marcar. Nada se apaga: sai de uso, e o que já foi marcado continua inteiro. */
export type Qual = 'tipos' | 'salas' | 'equipamentos' | 'motivos';
export interface Coisa { id: Id; nome: string; ordem: number; ativo: boolean; versao: number }
export interface Motivo extends Coisa { uso: 'cancelamento' | 'falta' }
export interface Tipo extends Coisa { duracao_min: number; cor: string | null; preparo: string | null; /** A mesma palavra da ficha de quem atende. Vazia quando o serviço é de todo mundo. */ especialidade?: string | null; preco: Centavos | null; retorno_dias: number | null; online: boolean; por_video: boolean; profissionais: { id: Id; duracao_min: number | null; preco: Centavos | null }[] }
export interface Tudo { tipos: Tipo[]; salas: Coisa[]; equipamentos: Coisa[]; motivos: Motivo[] }

/** A cor do tipo vai para o servidor escrita assim. São oito, com nome, longe o bastante uma da outra para achar na semana. */
export const CORES: { v: string; t: string }[] = [
  { v: '#0F6478', t: 'Petróleo' }, { v: '#5B6BD6', t: 'Índigo' }, { v: '#7A5AA6', t: 'Lilás' }, { v: '#A85800', t: 'Cobre' },
  { v: '#2F5FD0', t: 'Azul' }, { v: '#B83A6E', t: 'Rosa' }, { v: '#8A6D3B', t: 'Areia' }, { v: '#54565A', t: 'Grafite' },
];

/** O servidor chama a sala de "ativa" e o resto de "ativo". Aqui é tudo igual. */
export const reto = <T extends Coisa>(x: T & { ativa?: boolean }): T => ({ ...x, ativo: x.ativo ?? x.ativa ?? true });

export const emOrdem = <T extends Coisa>(v: T[]): T[] => [...v].sort((a, b) => a.ordem - b.ordem || a.nome.localeCompare(b.nome, 'pt-BR'));

/**
 * Mudar de lugar mexendo no menor número de fichas. Havendo espaço entre os dois vizinhos, só a que andou muda.
 * Sem espaço, a lista é numerada de dez em dez e sobra lugar para as próximas.
 */
export function anda(lista: Coisa[], id: Id, para: number): { id: Id; ordem: number }[] {
  const v = emOrdem(lista);
  const de = v.findIndex((x) => x.id === id);
  const ate = Math.max(0, Math.min(v.length - 1, para));
  if (de < 0 || de === ate) return [];
  const [x] = v.splice(de, 1);
  const antes = v[ate - 1]?.ordem, depois = v[ate]?.ordem;
  const meio = depois === undefined ? antes! + 10 : antes === undefined ? depois - 10 : Math.floor((antes + depois) / 2);
  const cabe = (antes === undefined || meio > antes) && (depois === undefined || meio < depois) && Math.abs(meio) < 30_000;
  if (cabe) return [{ id, ordem: meio }];
  v.splice(ate, 0, x!);
  return v.map((y, i) => ({ id: y.id, ordem: (i + 1) * 10 })).filter((n) => v.find((y) => y.id === n.id)!.ordem !== n.ordem);
}
export const noFim = (lista: Coisa[]): number => Math.min(32_000, Math.max(0, ...lista.map((x) => x.ordem)) + 10);

/** As especialidades da casa: as da ficha de quem atende e as que os serviços já usam. Sem repetir. */
export const areasDaCasa = (profs: { especialidades?: string[] }[], tipos: { especialidade?: string | null }[]): string[] => {
  const v = [...profs.flatMap((p) => p.especialidades ?? []), ...tipos.flatMap((t) => t.especialidade ?? [])];
  return v.filter((x, i) => v.findIndex((y) => semAcento(y) === semAcento(x)) === i).sort((a, b) => a.localeCompare(b, 'pt-BR'));
};
/** O que a pessoa procura vale pelo nome do serviço e pela especialidade. */
export const casa = (t: { nome: string; especialidade?: string | null }, busca: string): boolean => semAcento(`${t.nome} ${t.especialidade ?? ''}`).includes(semAcento(busca.trim()));

/** `45`, `45 min`, `1h30`, `1 h 30`, `2h`. Fora de 5 minutos a 12 horas, nulo. */
export function leDuracao(texto: string): number | null {
  const t = texto.trim().toLowerCase().replace(/\s+/g, '');
  const h = /^(\d{1,2})h(?:oras?)?(\d{1,2})?(?:m|min)?$/.exec(t);
  const m = /^(\d{1,3})(?:m|min|minutos)?$/.exec(t);
  const v = h ? Number(h[1]) * 60 + Number(h[2] ?? 0) : m ? Number(m[1]) : 0;
  return v >= 5 && v <= 720 ? v : null;
}
/** `30`, `30 dias`. Vazio é não volta. */
export function leDias(texto: string): number | null | undefined {
  if (!texto.trim()) return null;
  const v = Number(/^(\d{1,3})\s*(?:dias?)?$/.exec(texto.trim())?.[1] ?? 0);
  return v >= 1 && v <= 730 ? v : undefined;
}
