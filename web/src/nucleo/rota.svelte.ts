/** Roteador do tamanho do problema: caminho, busca e voltar do navegador. */
class Rota {
  caminho = $state(location.pathname);
  busca = $state(location.search);
  readonly pedacos = $derived(this.caminho.split('/').filter(Boolean));
  readonly parametros = $derived(new URLSearchParams(this.busca));

  constructor() {
    addEventListener('popstate', () => this.#le());
  }
  #le(): void {
    this.caminho = location.pathname;
    this.busca = location.search;
  }
  vai(para: string, troca = false): void {
    if (para === location.pathname + location.search) return;
    history[troca ? 'replaceState' : 'pushState'](null, '', para);
    this.#le();
  }
  /** Um pedido do endereço que vale uma vez: sai dele ao ser lido, e voltar para a tela não abre a janela de novo. */
  colhe(nome: string): string | null {
    const p = new URLSearchParams(location.search), v = p.get(nome);
    if (v !== null) {
      p.delete(nome);
      this.vai(location.pathname + (p.size ? `?${p}` : ''), true);
    }
    return v;
  }
}
export const rota = new Rota();

/** Link de verdade: dá para abrir em outra aba, mas o clique comum não recarrega a página. */
export function liga(no: HTMLAnchorElement): () => void {
  const clique = (e: MouseEvent): void => {
    if (e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    rota.vai(no.pathname + no.search);
  };
  no.addEventListener('click', clique);
  return () => no.removeEventListener('click', clique);
}
