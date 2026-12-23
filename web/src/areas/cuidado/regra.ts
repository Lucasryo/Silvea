import type { ItemReceita } from '../../nucleo/tipos';

/** O contrato é docs/API.md, em Receitas, com `cuidado`: prática, orientação e encaminhamento, nunca remédio. */
export const novoItem = (i: Partial<ItemReceita> = {}): ItemReceita => ({ medicamento_id: null, nome: '', unidade: '', tipo: 'simples', dose: null, vezes: null, se_precisar: false, dias: null, continuo: false, instrucao: '', quantidade: null, ...i });

/** O que falta para o item valer. */
export const falta = (i: Pick<ItemReceita, 'nome' | 'instrucao'>): string => (i.nome.trim().length < 2 ? 'dar um nome' : i.instrucao.trim() ? '' : 'dizer como fazer');

export interface Vez { v: string; t: string; faz: Pick<ItemReceita, 'vezes' | 'se_precisar'> }
export const VEZES: Vez[] = [
  { v: 'livre', t: 'Sem dizer', faz: { vezes: null, se_precisar: false } }, { v: '1', t: '1 por dia', faz: { vezes: 1, se_precisar: false } },
  { v: '2', t: '2 por dia', faz: { vezes: 2, se_precisar: false } }, { v: 'precisar', t: 'Se precisar', faz: { vezes: null, se_precisar: true } },
];
export const vezDe = (i: ItemReceita): string => (i.se_precisar ? 'precisar' : i.vezes ? String(i.vezes) : 'livre');
export interface Prazo { v: string; t: string; faz: Pick<ItemReceita, 'dias' | 'continuo'> }
export const PRAZOS: Prazo[] = [
  { v: 'livre', t: 'Sem prazo', faz: { dias: null, continuo: false } }, { v: '7', t: '7 dias', faz: { dias: 7, continuo: false } },
  { v: '15', t: '15 dias', faz: { dias: 15, continuo: false } }, { v: 'sempre', t: 'Até conversarmos', faz: { dias: null, continuo: true } },
];
export const prazoDe = (i: ItemReceita): string => (i.continuo ? 'sempre' : i.dias ? String(i.dias) : 'livre');

/** A mesma frase que o papel escreve embaixo do item. */
export function quando(i: Pick<ItemReceita, 'vezes' | 'se_precisar' | 'dias' | 'continuo'>): string {
  const t = [i.vezes ? (i.vezes === 1 ? 'uma vez por dia' : `${i.vezes} vezes por dia`) : '', i.se_precisar ? 'quando precisar' : '', i.dias ? `por ${i.dias} ${i.dias === 1 ? 'dia' : 'dias'}` : i.continuo ? 'até conversarmos de novo' : ''].filter(Boolean).join(', ');
  return t && `${t[0]!.toUpperCase()}${t.slice(1)}.`;
}
/** Começos prontos. O texto entra para ser mudado: quem assina é quem atende. */
export const PRONTOS: Partial<ItemReceita>[] = [
  { nome: 'Respiração lenta', instrucao: 'Com as costas apoiadas, puxe o ar pelo nariz contando até 4 e solte pela boca contando até 6. Faça por 5 minutos.', vezes: 2, dias: 15 },
  { nome: 'Registro de pensamentos', instrucao: 'Quando o humor mudar, anote a situação, o que passou pela cabeça e o que sentiu, de 0 a 10. Traga na próxima sessão.', se_precisar: true, continuo: true },
  { nome: 'Uma atividade boa por dia', instrucao: 'Escolha uma atividade pequena que faça bem e marque a hora. Depois, anote como se sentiu.', vezes: 1, dias: 7 },
  { nome: 'Rotina de sono', instrucao: 'Deite e levante no mesmo horário, também no fim de semana. Celular fora do quarto uma hora antes.', vezes: 1, dias: 15 },
  { nome: 'Soltar o corpo', instrucao: 'Aperte e solte cada grupo de músculos, dos pés ao rosto, por 5 segundos cada.', vezes: 1, dias: 15 },
  { nome: 'Encaminhamento ao psiquiatra', instrucao: 'Marcar uma consulta para avaliação. Levar esta folha e a lista do que já usa.' },
];
