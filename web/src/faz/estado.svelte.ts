import type { Forma } from '../dinheiro/tipos';
import type { Centavos, Dia, Id } from '../nucleo/tipos';
import type { Balcao } from '../pix/chave';
import type { Caso } from './caso.svelte';

/**
 * O que passa da busca para o resto do sistema. Mora na moldura e pesa quase nada: o entendedor, o cartão e a mão
 * só baixam quando alguém pede alguma coisa.
 */
class Pedindo {
  /** A tela que vai abrir já traz os campos: a mão passa por eles à vista. */
  mao = $state.raw<{ diz: string } | null>(null);
  /** O que a frase ainda pede, depois que um dos pedidos levou a pessoa para outra tela. */
  resto = $state.raw<Caso[]>([]);
  /** A busca abre de novo com a fila na mesa. */
  volta = $state.raw<Caso[] | null>(null);
  /** `caminho` é o do balcão: o do horário ou o da ficha. */
  receber = $state.raw<{ compromisso?: Id; caminho: string; b: Balcao; valor: Centavos | null; forma: Forma | null } | null>(null);
  papel = $state.raw<{ dia: Dia; quanto: 'dia' | 'semana'; quem: Id | '' } | null>(null);
  readonly ativo = $derived(Boolean(this.mao || this.resto.length || this.receber || this.papel));

  /** Os campos da próxima tela nascem cobertos. Se a mão não chegar, eles aparecem sozinhos. */
  preenche(diz: string): void {
    document.documentElement.classList.add('a-mao');
    setTimeout(() => this.mao || document.documentElement.classList.remove('a-mao'), 4500);
    this.mao = { diz };
  }
}
export const pedindo = new Pedindo();
