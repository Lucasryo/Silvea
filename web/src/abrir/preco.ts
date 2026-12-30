import { reais } from '../nucleo/dinheiro';
import type { CupomAberto, PlanoAberto } from './dados';

/** Quanto o plano sai agora e, com cupom, quanto era. Nulo é plano sem preço no painel. */
export function quanto(p: PlanoAberto, c: CupomAberto | null): { hoje: number; cheio: number | null } | null {
  if (!p.preco) return null;
  const com = c?.precos[p.id];
  return com !== undefined && com < p.preco ? { hoje: com, cheio: p.preco } : { hoje: p.preco, cheio: null };
}
/** Quem paga sabe antes quando o desconto acaba e quanto fica: `por 3 meses, depois R$ 199 por mês`. */
export const depois = (c: CupomAberto, cheio: number): string => `${c.meses === 1 ? 'no primeiro mês' : `por ${c.meses} meses`}, depois ${reais(cheio)} por mês`;
/** O que acontece depois do último toque. `dias` zero é pagar antes de entrar. */
export const segue = (dias: number): string =>
  dias
    ? `São ${dias} ${dias === 1 ? 'dia grátis' : 'dias grátis'}, e nada é cobrado sozinho. Para continuar depois, você assina em Meu plano.`
    : 'O pagamento é o próximo passo, na página do Stripe, e a clínica começa assim que ele passa. Renova todo mês, até você cancelar. Não gostou em 7 dias, devolvemos tudo.';
