import { agenda } from '../agenda/estado.svelte';
import type { Decisao } from '../gestao/tipos';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { NomeIcone } from '../pecas/icones';

export const CARA: Record<Decisao['tipo'], { icone: NomeIcone; tom: 'critico' | 'atencao' | 'cor' }> = {
  contrato: { icone: 'cadeado', tom: 'critico' },
  espera: { icone: 'relogio', tom: 'critico' },
  atraso: { icone: 'relogio', tom: 'atencao' },
  passagem: { icone: 'passa', tom: 'cor' },
  aviso: { icone: 'celular', tom: 'atencao' },
  confirmar: { icone: 'telefone', tom: 'atencao' },
  nao_chegou: { icone: 'pessoa', tom: 'atencao' },
  pagar: { icone: 'carteira', tom: 'atencao' },
  devolver: { icone: 'carteira', tom: 'atencao' },
  receita: { icone: 'receita', tom: 'cor' },
  tarefa: { icone: 'lista', tom: 'cor' },
  orcamento: { icone: 'carteira', tom: 'cor' },
  estoque: { icone: 'cubo', tom: 'atencao' },
  validade: { icone: 'cubo', tom: 'cor' },
  vencido: { icone: 'cubo', tom: 'critico' },
  mensagem: { icone: 'mandar', tom: 'cor' },
};

/** Para onde leva o que não se resolve aqui mesmo. */
export function leva(d: Decisao): void {
  const id = d.acao.id;
  switch (d.acao.tela) {
    case 'receita':
      return rota.vai(id ? `/receita/${id}` : '/receita');
    case 'estoque':
      return rota.vai(id ? `/estoque?item=${id}` : '/estoque');
    case 'orcamentos':
      return rota.vai(id ? `/orcamentos?abre=${id}` : '/orcamentos');
    case 'caixa':
      return rota.vai('/caixa');
    case 'configuracoes':
      return rota.vai('/configuracoes');
    case 'interno':
      return rota.vai('/interno/tarefas');
    case 'pacientes':
    case 'prontuario':
      return rota.vai(sessao.pode('VerDocumentos') ? '/documentos' : '/pacientes');
    default:
      return rota.vai('/agenda');
  }
}
/** O horário de que a decisão fala, se já está na memória. */
export const horario = (d: Decisao): ReturnType<typeof agenda.comps.get> => (d.acao.tela === 'agenda' && d.acao.id ? agenda.comps.get(d.acao.id) : undefined);
