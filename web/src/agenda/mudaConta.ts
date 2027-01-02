import type { Id, Permissao } from '../nucleo/tipos';

/** O que se troca num horário sem mexer na hora. */
export interface Troca { tipo_id?: Id; profissional_id?: Id; sala_id?: Id | null; equipamento_id?: Id | null; por_video?: boolean; convenio_id?: Id | null; particular?: boolean }
/** O que a troca faz com a conta de um atendimento que já aconteceu. */
export interface MudaConta { muda: string[]; fica: string[]; saidas: { id: string; diz: string }[]; escolhe_guia: boolean }

export function perguntaDaConta(m: Troca, guia: 'refaz' | 'fica' | null): string {
  const q = new URLSearchParams();
  if (m.tipo_id) q.set('tipo_id', m.tipo_id);
  if (m.profissional_id) q.set('profissional_id', m.profissional_id);
  if (m.convenio_id) q.set('convenio_id', m.convenio_id);
  else if (m.particular) q.set('particular', 'true');
  else if (m.convenio_id === null) q.set('da_ficha', 'true');
  if (guia) q.set('guia', guia);
  return q.toString();
}

/** Onde se resolve o que ficou, e quem alcança o lugar. */
export const LUGAR_DA_SAIDA: Partial<Record<string, { t: string; href: string; pede: Permissao[] }>> = {
  devolver: { t: 'Abrir o Caixa', href: '/caixa', pede: ['EditarFinanceiro'] },
  cancelar_pagamento: { t: 'Abrir o Caixa', href: '/caixa', pede: ['EditarFinanceiro'] },
  corrigir_guia: { t: 'Abrir Convênios', href: '/convenios', pede: ['VerFaturamento', 'VerFinanceiro', 'ReceberNoBalcao'] },
  por_preco: { t: 'Abrir Serviços e preços', href: '/servicos', pede: ['ConfigurarFaturamento', 'GerenciarEquipe'] },
};
