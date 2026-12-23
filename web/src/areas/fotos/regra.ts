import { doNome } from '../../pacientes/exames';
import { semAcento } from '../../nucleo/texto';
import type { Dia, Id } from '../../nucleo/tipos';
import type { AreaId } from '../tipos';

export interface Foto { anexo_id: Id; feito_em: Dia; titulo: string; atendimento_id: Id | null }
export interface Serie { serie: string; fotos: Foto[] }

/** Nomes prontos para a primeira foto. O mesmo nome é o que faz as fotos se encontrarem depois. */
const NOMES: Partial<Record<AreaId, string[]>> = {
  estetica: ['Rosto de frente', 'Rosto, lado direito', 'Rosto, lado esquerdo', 'Abdome de frente'],
  podologia: ['Planta do pé direito', 'Planta do pé esquerdo', 'Unhas do pé direito', 'Unhas do pé esquerdo'],
  nutricao: ['Corpo de frente', 'Corpo de lado', 'Corpo de costas'],
  fisioterapia: ['Postura de frente', 'Postura de lado', 'Postura de costas', 'Cicatriz'],
  veterinaria: ['Ferida', 'Pele', 'Corpo de lado', 'Olhos'],
};
export function sugestoes(areas: AreaId[], ja: Serie[]): string[] {
  const tem = new Set(ja.map((s) => semAcento(s.serie)));
  return [...new Set(areas.flatMap((a) => NOMES[a] ?? ['Lesão', 'Cicatriz']))].filter((n) => !tem.has(semAcento(n))).slice(0, 6);
}
/** Para começar: a primeira de todas contra a mais nova. É a pergunta que todo mundo faz. */
export const par = (s: Serie | undefined): { antes: number; depois: number } => ({ antes: 0, depois: Math.max(0, (s?.fotos.length ?? 1) - 1) });
/** Quanto tempo entre as duas, dito por gente. */
export function entre(a: Dia, b: Dia): string {
  const d = Math.round(Math.abs(Date.parse(b) - Date.parse(a)) / 86_400_000);
  if (!d) return 'no mesmo dia';
  if (d < 14) return d === 1 ? '1 dia entre as duas' : `${d} dias entre as duas`;
  if (d < 60) return `${Math.round(d / 7)} semanas entre as duas`;
  const m = Math.round(d / 30.44);
  return m < 24 ? `${m} meses entre as duas` : `${Math.floor(m / 12)} anos entre as duas`;
}
/** O dia que veio no nome do arquivo ou, sem ele, o dia em que o arquivo foi gravado. A pessoa confere antes de guardar. */
export function diaDoArquivo(nome: string, gravado: Dia, hoje: Dia): Dia {
  const junto = /(?:^|\D)(20\d{2})([01]\d)([0-3]\d)(?:\D|$)/.exec(nome);
  const d = junto ? `${junto[1]}-${junto[2]}-${junto[3]}` : doNome(nome, true, hoje).feito_em;
  return d && !Number.isNaN(Date.parse(d)) && d <= hoje ? d : gravado <= hoje ? gravado : hoje;
}
/** A data de cada uma. Duas do mesmo dia ganham a ordem, para não ficarem iguais na escolha. */
export function dizCada(fotos: Foto[], diz: (d: Dia) => string): string[] {
  return fotos.map((f, i) => {
    const n = fotos.slice(0, i).filter((x) => x.feito_em === f.feito_em).length;
    return fotos.filter((x) => x.feito_em === f.feito_em).length > 1 ? `${diz(f.feito_em)}, ${n + 1}ª` : diz(f.feito_em);
  });
}
/** O pedaço do meio da câmera com a proporção da foto anterior: sem isso, as duas nunca encaixam. */
export function recorte(w: number, h: number, razao: number): { x: number; y: number; w: number; h: number } {
  const cw = Math.min(w, h * razao), ch = Math.min(h, w / razao);
  return { x: (w - cw) / 2, y: (h - ch) / 2, w: cw, h: ch };
}
