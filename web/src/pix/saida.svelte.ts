import { vigia } from '../dinheiro/fonte.svelte';
import { le } from '../nucleo/api';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Centavos, Id, Instante } from '../nucleo/tipos';
import { contas, type Balcao } from './chave';

/** Quem terminou hoje e ainda tem o que pagar, com a conta inteira: a tela abre o recebimento sem perguntar de novo. */
export interface Saiu { id: Id; profissional_id: Id; terminou_em: Instante; conta: Balcao }

export const quanto = (b: Balcao): Centavos => contas(b).reduce((s, c) => s + c.valor, 0);

/** Uma lista só para a agenda, o Hoje e o fechamento do dia: busca enquanto alguém estiver olhando. */
class Saida {
  itens = $state.raw<Saiu[]>([]);
  leu = $state(false);
  /** A janela de receber saiu desta lista e está aberta. Quem pagou some da lista, e o recibo ainda está por dar: o cartão espera. */
  recebendo = $state(false);
  #olham = 0;
  #para: (() => void) | undefined;
  #vez = 0;
  /** Quem não recebe nunca pergunta. */
  readonly vale = $derived(sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro'));
  readonly busca = async (): Promise<void> => {
    const v = ++this.#vez;
    try {
      const { itens } = await le<{ itens: Saiu[] }>('/balcao/saida');
      if (v !== this.#vez) return;
      this.itens = itens.filter((x) => quanto(x.conta) > 0);
      this.leu = true;
    } catch {
      // Sem resposta, o que já estava na tela continua. O próximo aviso busca de novo.
    }
  };
  /** Devolve quem solta: a última tela que sai desliga a escuta. */
  liga(): () => void {
    if (!this.vale) return () => {};
    if (!this.#olham++) {
      let t: ReturnType<typeof setTimeout> | undefined;
      const logo = (): void => {
        clearTimeout(t);
        t = setTimeout(() => void this.busca(), 400 + Math.random() * 600);
      };
      const f = [vigia(['caixa', 'producao', 'orcamento', 'pacote_vendido'], () => void this.busca()), aoVivo.ouve('compromisso', logo)];
      this.#para = () => {
        clearTimeout(t);
        f.forEach((x) => x());
      };
      void this.busca();
    }
    return () => {
      if (--this.#olham) return;
      this.#para?.();
      this.itens = [];
      this.leu = false;
      this.#vez++;
    };
  }
}
export const saida = new Saida();
