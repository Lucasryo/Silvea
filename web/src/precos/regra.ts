import type { AreaId } from '../areas/tipos';
import { semAcento } from '../nucleo/texto';
import type { Centavos, Id, Procedimento } from '../nucleo/tipos';
import type { Tipo } from '../salas/catalogo';

/** O que cada profissão costuma cobrar à parte. Só o nome: preço quem sabe é a clínica. */
const COMUNS: Record<AreaId, string[]> = {
  medica: ['Eletrocardiograma', 'Ultrassom', 'Curativo', 'Retirada de pontos', 'Infiltração', 'Pequena cirurgia'],
  // Os nomes são os mesmos que o plano da boca em 3D procura para pôr o preço em cada caminho.
  odonto: ['Limpeza', 'Restauração', 'Extração', 'Canal e coroa', 'Coroa', 'Implante e coroa', 'Ponte de três dentes', 'Clareamento'],
  nutricao: ['Bioimpedância', 'Plano alimentar avulso', 'Avaliação de grupo', 'Visita técnica', 'Cardápio para empresa', 'Palestra'],
  veterinaria: ['Vacina', 'Vermífugo', 'Microchip', 'Exame de sangue', 'Ultrassom', 'Castração', 'Limpeza dos dentes', 'Internação, por dia'],
  psicologia: ['Avaliação psicológica', 'Laudo psicológico', 'Orientação de pais', 'Sessão de casal', 'Visita à escola'],
  fisioterapia: ['Avaliação postural', 'Bandagem', 'Ventosas', 'Agulhamento a seco', 'Atendimento em casa'],
  fono: ['Audiometria', 'Avaliação da voz', 'Avaliação para engolir', 'Laudo fonoaudiológico', 'Atendimento em casa'],
  terapia_ocupacional: ['Órtese sob medida', 'Avaliação da casa', 'Avaliação sensorial', 'Visita à escola', 'Atendimento em casa'],
  estetica: ['Limpeza de pele', 'Toxina botulínica', 'Preenchimento', 'Peeling', 'Microagulhamento', 'Depilação a laser', 'Drenagem'],
  podologia: ['Unha encravada', 'Órtese de unha', 'Calosidade', 'Tratamento de micose', 'Curativo no pé'],
};
/** As sugestões das profissões da casa que ainda não estão escritas, nem na agenda nem na tabela. */
export function sugeridos(areas: AreaId[], ja: { nome: string }[]): string[] {
  const tem = new Set(ja.map((x) => semAcento(x.nome.trim())));
  return [...new Set(areas.flatMap((a) => COMUNS[a] ?? []))].filter((n) => !tem.has(semAcento(n)));
}

/** Quanto uma hora deste atendimento rende. Sem preço, ou de graça, não há conta. */
export const porHora = (t: Pick<Tipo, 'preco' | 'duracao_min'>): Centavos | null => (t.preco ? Math.round((t.preco * 60) / t.duracao_min / 100) * 100 : null);

export const PASSOS: { v: Centavos; t: string }[] = [{ v: 1, t: 'Sem arredondar' }, { v: 100, t: 'Em 1 real' }, { v: 500, t: 'Em 5 reais' }, { v: 1000, t: 'Em 10 reais' }];
/** `centesimos` de porcentagem, negativo para baixar. Arredondar nunca anda para o lado contrário do pedido. */
export function reajusta(preco: Centavos, centesimos: number, passo: Centavos): Centavos {
  const v = Math.max(0, Math.round((preco * (10_000 + centesimos)) / 10_000 / passo) * passo);
  return centesimos >= 0 ? Math.max(v, preco) : Math.min(v, preco);
}

export interface Muda { id: Id; versao: number; nome: string; de: Centavos | null; para: Centavos | null; pessoas: { id: Id; de: Centavos; para: Centavos }[] }
/** A prévia inteira: é ela que vai para o servidor. Sem preço e de graça ficam de fora. */
export function previa(tipos: Tipo[], tabela: Procedimento[], cento: number, passo: Centavos): { atendimentos: Muda[]; procedimentos: Muda[] } {
  const novo = (v: Centavos): Centavos => reajusta(v, cento, passo);
  return {
    atendimentos: tipos.map((t) => ({
      id: t.id, versao: t.versao, nome: t.nome, de: t.preco || null, para: t.preco ? novo(t.preco) : null,
      pessoas: t.profissionais.flatMap((p) => (p.preco ? [{ id: p.id, de: p.preco, para: novo(p.preco) }] : [])),
    })).filter((m) => m.de !== null || m.pessoas.length),
    procedimentos: tabela.filter((p) => p.ativo !== false && p.preco > 0).map((p) => ({ id: p.id, versao: p.versao, nome: p.nome, de: p.preco, para: novo(p.preco), pessoas: [] })),
  };
}
/** Preço que não saiu do lugar não vai: o histórico só conta o que mudou. */
export const andou = (m: Muda): boolean => m.de !== m.para || m.pessoas.some((p) => p.de !== p.para);
