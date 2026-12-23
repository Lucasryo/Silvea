import type { Id, Instante } from '../../nucleo/tipos';

/** O contrato é docs/API-AREAS.md, em Boca e garganta e a casa por cômodos. Os dois desenhos marcam num lugar com nome. */
export type Mapa = 'garganta' | 'casa';
export interface Achado {
  id: Id; paciente_id: Id; atendimento_id: Id | null; mapa: Mapa; lugar: string; tipo: string; grau: 1 | 2 | 3 | null; nota: string | null; combinado: string | null;
  situacao: 'aberto' | 'resolvido'; quando: Instante; resolvido_em: Instante | null; por: string | null; pode_mudar: boolean; versao: number;
}
/** `faz` é o que se costuma combinar: entra escrito, e a pessoa muda ou apaga. */
export interface Opcao { v: string; t: string; faz?: string }
export const GRAUS: { v: '1' | '2' | '3'; t: string }[] = [{ v: '1', t: 'Leve' }, { v: '2', t: 'Médio' }, { v: '3', t: 'Forte' }];
export const grauDe = (g: Achado['grau']): string => (g ? GRAUS[g - 1]!.t.toLowerCase() : '');

/** Os abertos na frente, do mais forte ao mais leve; os resolvidos depois, do mais novo ao mais antigo. */
export function ordena(l: Achado[]): Achado[] {
  const aberto = (a: Achado): boolean => a.situacao === 'aberto';
  return [...l].sort((a, b) => Number(aberto(b)) - Number(aberto(a)) || (aberto(a) ? (b.grau ?? 0) - (a.grau ?? 0) || a.quando.localeCompare(b.quando) : (b.resolvido_em ?? '').localeCompare(a.resolvido_em ?? '')));
}
export const abertosEm = (l: Achado[], lugar: string): Achado[] => l.filter((a) => a.lugar === lugar && a.situacao === 'aberto');
/** O nome do achado. Em `outro`, vale o que a pessoa escreveu. */
export function nomeDo(a: Pick<Achado, 'tipo' | 'nota'>, tipos: Opcao[]): string {
  return a.tipo === 'outro' && a.nota ? a.nota.split('\n')[0]!.slice(0, 60) : (tipos.find((t) => t.v === a.tipo)?.t ?? 'Outro');
}
