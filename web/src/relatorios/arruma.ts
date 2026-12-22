import { frase } from '../acesso/historico';
import { formaDe } from '../caixa/rio';
import { alta } from '../nucleo/tempo';
import type { Celula, Relatorio } from './tipos';

const ONDE: Record<string, string> = { usuario: 'Acesso', compromisso: 'Agenda', situacao: 'Situação', opiniao: 'Opinião', orcamento: 'Orçamento', producao: 'Produção', autorizacao: 'Autorização', convenio: 'Convênio', ia: 'IA', rdo: 'Folha do dia', relatorio: 'Relatório', clinica: 'Clínica', infusao: 'Infusão', modulo: 'Módulo' };
/** O servidor manda alguns nomes como estão no banco. Aqui eles viram palavra de gente. */
export function arruma(r: Relatorio): Relatorio {
  const forma = r.colunas.findIndex((c) => c.nome === 'Forma');
  const equipe = r.id === 'equipe';
  if (forma < 0 && !equipe) return r;
  return { ...r, linhas: r.linhas.map((l) => l.map((v, i): Celula => {
    if (typeof v !== 'string' || !v) return v;
    if (i === forma) return v === v.toLowerCase() ? formaDe(v) : v;
    if (equipe && i === 1) return ONDE[v.replaceAll(' ', '_')] ?? alta(v);
    if (equipe && i === 2) return alta(frase({ acao: v.replaceAll(' ', '_'), alvo: String(l[1]).replaceAll(' ', '_') }));
    return v;
  })) };
}
