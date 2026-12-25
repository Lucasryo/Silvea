import { agenda } from '../agenda/estado.svelte';
import type { Decisao } from '../gestao/tipos';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';

export const CARA: Record<Decisao['tipo'], { tom: 'critico' | 'atencao' | 'cor' }> = {
  contrato: { tom: 'critico' },
  espera: { tom: 'critico' },
  atraso: { tom: 'atencao' },
  passagem: { tom: 'cor' },
  aviso: { tom: 'atencao' },
  confirmar: { tom: 'atencao' },
  nao_chegou: { tom: 'atencao' },
  pagar: { tom: 'atencao' },
  devolver: { tom: 'atencao' },
  receita: { tom: 'cor' },
  tarefa: { tom: 'cor' },
  orcamento: { tom: 'cor' },
  estoque: { tom: 'atencao' },
  validade: { tom: 'cor' },
  vencido: { tom: 'critico' },
  mensagem: { tom: 'cor' },
  rotina: { tom: 'atencao' },
  prazo: { tom: 'atencao' },
};

/** Para onde leva o que não se resolve aqui mesmo. */
export function leva(d: Decisao): void {
  const id = d.acao.id;
  switch (d.acao.tela) {
    case 'receita':
      return rota.vai(id ? `/receita/${id}` : '/receita');
    case 'prescricao':
      return rota.vai(id ? `/prescricao/${id}` : '/prescricao');
    case 'estoque':
      return rota.vai(id ? `/estoque?item=${id}` : '/estoque');
    case 'orcamentos':
      return rota.vai(id ? `/orcamentos?abre=${id}` : '/orcamentos');
    case 'caixa':
      return rota.vai('/caixa');
    case 'notas':
      return rota.vai('/notas?abre=config');
    case 'certificado':
      return rota.vai('/notas?abre=certificado');
    case 'validades':
      return rota.vai(id ? `/vigilancia/validades?papel=${id}` : '/vigilancia/validades');
    case 'regras':
      return rota.vai(id ? `/regras?abre=${id}` : '/regras');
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
