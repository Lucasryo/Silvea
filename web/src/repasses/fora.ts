import type { ForaDaConta, Repasse, Repasses, SemRegra } from '../dinheiro/tipos';
import { reais } from '../nucleo/dinheiro';
import { diaCurto } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';

/** Quantos aparecem antes de pedir o resto. */
export const CABEM = 5;

/** A linha que junta todos. Com um só, a dele já basta. */
export function resumo(f: Repasses['fora_da_conta']): { t: string; diz: string; botao: string } | null {
  if (!f || f.n < 2) return null;
  return {
    t: `${f.n} atendimentos feitos ficaram fora da conta`,
    diz: `Somam ${reais(f.soma)}. Quem atendeu não recebe por eles enquanto não entram.`,
    botao: `Contar os ${f.n}`,
  };
}
export function linha(x: ForaDaConta): { t: string; diz: string } {
  const quando = `em ${diaCurto(x.dia)}, com ${x.profissional.curto}`;
  if (x.porque === 'convenio')
    return { t: `${x.servico} de ${x.paciente} espera a conta de ${x.convenio ?? 'um convênio'}`, diz: `${x.valor ? reais(x.valor) : 'Sem preço combinado'}, ${quando}. Diga em Convênios quem paga e por qual serviço.` };
  return { t: `${x.servico} de ${x.paciente} ficou fora da conta`, diz: `${reais(x.valor ?? 0)}, ${quando}. Foi atendido e não entrou na produção.` };
}
/** Quantos existem além dos que a tela mostra. */
export function resto(f: Repasses['fora_da_conta'], mostrados: number): number {
  return f ? Math.max(0, f.n + f.convenio - mostrados) : 0;
}
/** Uma regra vale para o serviço inteiro: onze linhas do mesmo exame são um botão só. */
export interface Orfaos { r: Repasse; s: SemRegra; t: string; diz: string }
export function semRegra(itens: Repasse[]): Orfaos[] {
  return itens.flatMap((r) =>
    [...Map.groupBy(r.sem_regra, (s) => s.procedimento_id).values()].map((l) => {
      const [s, nome] = [l[0]!, l[0]!.procedimento ?? 'Atendimento'];
      const quem = r.profissional.curto;
      if (l.length === 1) return { r, s, t: `${nome} de ${s.paciente ?? 'paciente'} está sem regra`, diz: `${reais(s.valor)}, em ${diaCurto(s.dia)}. Sem regra, ${quem} recebe zero por ele.` };
      return { r, s, t: `${nome}: ${l.length} atendimentos sem regra`, diz: `Somam ${reais(l.reduce((n, x) => n + x.valor, 0))}. ${quem} recebe zero por eles, e uma regra resolve todos.` };
    }),
  );
}
export const contou = (n: number): string => (n ? `${plural(n, 'atendimento entrou', 'atendimentos entraram')} na conta` : 'Nenhum entrou: confira o preço do serviço');
