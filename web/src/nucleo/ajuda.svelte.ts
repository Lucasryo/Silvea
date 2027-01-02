import { noAparelho } from './caixa';
import type { Origem } from '../pecas/lugar';
import { le, quandoErrar } from './api';
import { avisos } from './avisos.svelte';
import { aoVivo } from './sessao.svelte';

/** O pedido de ajuda, que abre de qualquer tela. O código do último erro vai junto, para ninguém precisar copiar. */
interface Pedido { codigo?: string | null; assunto?: string; /** O começo da mensagem, com o que a tela já sabe. */ texto?: string; /** O nome do campo, quando não é defeito nem dúvida. */ rotulo?: string; /** É o pedido do dinheiro de volta. */ devolver?: boolean; /** Chegou na Silvea: a tela que pediu se acerta. */ mandou?: () => void; de?: Origem | undefined }
interface Resumo { id: string; meu: boolean; assunto: string; situacao: string }
const DEZ_MIN = 600_000;
class Ajuda {
  pedido = $state.raw<Pedido | null>(null);
  /** Quantos pedidos meus a Silvea já respondeu e esperam por mim. */
  respostas = $state(0);
  #ultimo: { codigo: string; em: number } | null = null;
  #vistas = new Set<string>();
  abre(p: Pedido = {}): void {
    const u = this.#ultimo;
    this.pedido = { ...p, codigo: p.codigo ?? (u && Date.now() - u.em < DEZ_MIN ? u.codigo : null) };
  }
  mandou(): void {
    this.#ultimo = null;
    noAparelho.poe('silvea.ajuda', '1');
  }
  /** Só pergunta de quem já pediu ajuda neste aparelho: quem nunca pediu não gasta uma ida ao servidor. */
  liga(vai: (onde: string) => void): () => void {
    quandoErrar((codigo) => (this.#ultimo = { codigo, em: Date.now() }));
    avisos.aoPedirAjuda = (codigo) => this.abre({ codigo });
    const olha = async (): Promise<void> => {
      if (document.hidden || !noAparelho.le('silvea.ajuda')) return;
      const l = await le<{ itens: Resumo[] }>('/ajuda').then((r) => r.itens.filter((a) => a.meu), () => null);
      if (!l) return;
      const espera = l.filter((a) => a.situacao === 'espera_clinica');
      const nova = espera.find((a) => !this.#vistas.has(a.id));
      this.respostas = espera.length;
      this.#vistas = new Set(espera.map((a) => a.id));
      if (nova && !location.pathname.startsWith('/ajuda')) avisos.mostra(`A Silvea respondeu: ${nova.assunto}`, () => vai(`/ajuda/${nova.id}`), 'Ler');
      if (l.every((a) => a.situacao === 'resolvido')) noAparelho.tira('silvea.ajuda');
    };
    void olha();
    const para = aoVivo.ouve('ajuda', () => void olha());
    const t = setInterval(() => void olha(), 120_000);
    return () => {
      quandoErrar(null);
      avisos.aoPedirAjuda = null;
      para();
      clearInterval(t);
    };
  }
}
export const ajuda = new Ajuda();
