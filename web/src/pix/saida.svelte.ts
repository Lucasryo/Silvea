import { untrack } from 'svelte';
import { garantia, vigia } from '../dinheiro/fonte.svelte';
import { le } from '../nucleo/api';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Centavos, Compromisso, Dia, Id, Instante } from '../nucleo/tipos';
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
  #tarde: ReturnType<typeof setTimeout> | undefined;
  #vez = 0;
  /** De que dia é a lista. Vazio enquanto uma leitura está a caminho, ou se a última falhou. */
  #dia: Dia | '' = '';
  /** Quem não recebe nunca pergunta. */
  readonly vale = $derived(sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro'));
  readonly busca = async (): Promise<void> => {
    const v = ++this.#vez;
    clearTimeout(this.#tarde);
    this.#tarde = undefined;
    const dia = untrack(() => sessao.hoje);
    this.#dia = '';
    try {
      const { itens } = await le<{ itens: Saiu[] }>('/balcao/saida');
      if (v !== this.#vez) return;
      this.itens = itens.filter((x) => quanto(x.conta) > 0);
      this.leu = true;
      this.#dia = dia;
    } catch {
      // Sem resposta, o que já estava na tela continua. O próximo aviso busca de novo.
    }
  };
  /**
   * Só quem terminou entra nesta lista, e só sai dela quem já está. Marcar, confirmar e chegar são quase todos os avisos
   * do dia, e não a mudam. Vale a pessoa, e não o horário: a sessão que volta ao pacote paga a outra visita dela.
   */
  #muda(c: Compromisso): boolean {
    return this.#dia !== sessao.hoje || c.situacao === 'finalizado' || this.itens.some((x) => x.conta.paciente.id === c.paciente.id);
  }
  /** Devolve quem solta: a última tela que sai desliga a escuta. */
  liga(): () => void {
    if (!this.vale) return () => {};
    if (!this.#olham++) {
      let t: ReturnType<typeof setTimeout> | undefined;
      const logo = (): void => {
        clearTimeout(t);
        t = setTimeout(() => void this.busca(), 400 + Math.random() * 600);
      };
      // Quem termina avisa também a produção e o caixa: a leitura que sair primeiro serve às duas.
      const ja = (): void => {
        clearTimeout(t);
        void this.busca();
      };
      const f = [
        vigia(['caixa', 'producao', 'orcamento', 'pacote_vendido', 'clube', 'convenio'], ja),
        aoVivo.ouve('compromisso', (d) => {
          if (this.#muda(d as Compromisso)) logo();
          else this.#tarde ??= setTimeout(() => void this.busca(), garantia());
        }),
      ];
      this.#para = () => {
        clearTimeout(t);
        clearTimeout(this.#tarde);
        this.#tarde = undefined;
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
