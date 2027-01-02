const passoDe = (e: unknown): number => (e as { passo?: number } | null)?.passo ?? 0;
/** Roteador do tamanho do problema: caminho, busca e voltar do navegador. */
class Rota {
  caminho = $state(location.pathname);
  busca = $state(location.search);
  readonly pedacos = $derived(this.caminho.split('/').filter(Boolean));
  readonly parametros = $derived(new URLSearchParams(this.busca));

  /** Quantos passos esta aba já deu. Mora em cada passo do histórico, e diz se a pessoa foi para trás ou para a frente. */
  #passo = passoDe(globalThis.history?.state);
  /** A janela que espera o passo ser desfeito para se fechar. */
  #janela: Element | undefined;
  /** Quem tem o que guardar segura a saída. Recebe como seguir, para quando a pessoa disser que pode. */
  #porta: ((segue: () => void) => void) | undefined;
  /** Sem internet, a próxima tela não viria: quem desenha a tela diz se a pessoa fica. Recebe para onde ela ia, e como ir assim mesmo. */
  #guarda: ((para: string, vai: () => void) => boolean) | undefined;
  /** A pessoa leu o aviso e quis voltar assim mesmo. */
  #assim = false;
  /** O passo de volta ao lugar, que não é da pessoa. */
  #voltando = false;

  constructor() {
    addEventListener('popstate', (e) => this.#andou(passoDe(e.state)));
  }
  /**
   * Voltar com uma janela aberta fecha a janela, que é o que a pessoa vê. Trocar a tela por baixo levaria embora o que
   * ela escreveu ali. A janela decide como em Esc: com texto, pergunta antes.
   */
  #andou(passo: number): void {
    if (this.#voltando) return void (this.#voltando = false);
    if (this.#janela) {
      // De volta ao lugar: só agora ela se fecha, porque fechar pode trocar o endereço.
      this.#janela.dispatchEvent(new Event('cancel', { cancelable: true }));
      return void (this.#janela = undefined);
    }
    const janela = [...document.querySelectorAll('dialog[open]')].at(-1);
    if (janela && passo !== this.#passo) {
      this.#janela = janela;
      return history.go(this.#passo - passo);
    }
    const n = passo - this.#passo;
    if (this.#porta && n && location.pathname !== this.caminho) {
      this.#voltando = true;
      history.go(-n);
      return this.#pergunta(() => history.go(n));
    }
    const assim = this.#assim;
    this.#assim = false;
    if (!assim && n && location.pathname !== this.caminho && this.#guarda?.(location.pathname, () => { this.#assim = true; history.go(n); })) {
      this.#voltando = true;
      return history.go(-n);
    }
    this.#passo = passo;
    this.#le();
  }
  /** A tela com mudança por guardar pede para ser ouvida antes de sair. Devolve como soltar. */
  segura(porta: (segue: () => void) => void): () => void {
    this.#porta = porta;
    return () => void (this.#porta === porta && (this.#porta = undefined));
  }
  /** Devolve como soltar. */
  guarda(f: (para: string, vai: () => void) => boolean): () => void {
    this.#guarda = f;
    return () => void (this.#guarda === f && (this.#guarda = undefined));
  }
  #pergunta(vai: () => void): void {
    this.#porta!(() => {
      this.#porta = undefined;
      vai();
    });
  }
  #le(): void {
    this.caminho = location.pathname;
    this.busca = location.search;
  }
  vai(para: string, troca = false, assim = false): void {
    if (para === location.pathname + location.search) return;
    if (this.#porta && para.split(/[?#]/)[0] !== location.pathname) return this.#pergunta(() => this.vai(para, troca, assim));
    if (!assim && this.#guarda?.(para, () => this.vai(para, troca, true))) return;
    if (!troca) this.#passo++;
    history[troca ? 'replaceState' : 'pushState']({ passo: this.#passo }, '', para);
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
