import { cpf } from '../pacientes/diz';
import type { Dia } from '../nucleo/tipos';
import type { DoAno, Pagador, PagoNoAno, Recebeu, Recibo } from './tipos';

export const nomeDo = (r: Pick<Recibo, 'tipo' | 'numero'>): string => `${r.tipo === 'estorno' ? 'Comprovante de devolução' : 'Recibo'} ${r.numero}`;
export const noNomeDe = (p: Pagador): string => `No nome de ${p.nome}${p.cpf ? `, CPF ${cpf(p.cpf)}` : ', sem CPF'}`;
export const valem = (l: Recibo[]): Recibo[] => l.filter((r) => !r.cancelado_em);
/** O ano que a pessoa quer: até maio, a declaração é do ano que passou. */
export const anoDaDeclaracao = (hoje: Dia): number => Number(hoje.slice(0, 4)) - (Number(hoje.slice(5, 7)) <= 5 ? 1 : 0);
/** O CPF diz quem é. Sem ele, o nome. */
export const mesmaPessoa = (a: Pagador, b: Pagador): boolean => (a.cpf || b.cpf ? a.cpf === b.cpf : a.nome === b.nome);
export const pagos = (d: DoAno, p: Pagador): PagoNoAno[] => d.itens.filter((i) => mesmaPessoa({ nome: i.pagador, cpf: i.cpf }, p));
/** Com mais de uma pessoa, o servidor escolhe pelo CPF: quem está sem não tem como sair. */
export const semSaida = (d: DoAno, p: Pagador): boolean => d.pagadores.length > 1 && !p.cpf;

export function cpfCerto(t: string): boolean {
  const n = t.replace(/\D/g, '');
  if (n.length !== 11 || /^(\d)\1+$/.test(n)) return false;
  const d = (ate: number): number => ([...n.slice(0, ate)].reduce((s, c, i) => s + Number(c) * (ate + 1 - i), 0) * 10) % 11 % 10;
  return d(9) === Number(n[9]) && d(10) === Number(n[10]);
}
/** O que o convênio paga não leva papel para o paciente. A devolução leva o comprovante dela. */
export const voltou = (l: { tipo: string; categoria: string }): boolean => l.tipo === 'saida' && l.categoria === 'devolucoes';
export const temPapel = (l: { situacao: string; tipo: string; categoria: string; forma: string | null; convenio: unknown }): boolean => l.situacao === 'confirmado' && ((l.tipo === 'entrada' && l.forma !== 'convenio' && !l.convenio) || voltou(l));

/** O que impede o papel de sair: ninguém disse quem atendeu, ou quem atendeu está sem CPF na ficha. */
export const faltaNoPapel = (v: Recebeu[] = []): Recebeu | null => v.find((r) => !r.cnpj && !r.profissional_id && !r.nome) ?? v.find((r) => r.falta_cpf) ?? null;
/** Um papel é de um documento só: o que entrou no CNPJ e o que entrou no CPF não se juntam. */
export const mesmoRecebedor = (a: Recebeu[] = [], b: Recebeu[] = []): boolean => (a[0]?.cnpj ?? null) === (b[0]?.cnpj ?? null);
