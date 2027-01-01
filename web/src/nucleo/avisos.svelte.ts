/** O recado preto no pé da tela, com Desfazer quando dá para desfazer. */
export interface Aviso {
  id: number;
  texto: string;
  tom: 'normal' | 'ruim';
  /** O que o botão do recado faz. Quase sempre, desfazer. */
  acao?: { nome: string; faz: () => void } | undefined;
}
class Avisos {
  atual = $state<Aviso | null>(null);
  saindo = $state(false);
  #t: ReturnType<typeof setTimeout> | undefined;
  #n = 0;
  #em = 0;
  #oferta: { ate: number; faz: () => void } | null = null;
  #falta: ReturnType<typeof setTimeout> | undefined;
  /** Na conversa do Assistente quem diz o que aconteceu é o cartão: o recado do pé da tela fica guardado aqui. */
  #dito: string[] | null = null;
  /** Onde há quem ajude, o recado com código de erro ganha o botão. No painel da Silvea, não. */
  aoPedirAjuda: ((codigo: string) => void) | null = null;
  /**
   * O desfazer do passo que acabou de acontecer. Entra no recado que a tela já deu, ou no próximo que ela der.
   * Se ela não disser nada, sai um recado com o nome do passo.
   */
  oferece(texto: string, faz: () => void): void {
    if (this.#dito) return;
    clearTimeout(this.#falta);
    const a = this.atual;
    if (a && !this.saindo && Date.now() - this.#em < 2000) {
      if (!a.acao && a.tom === 'normal') {
        this.atual = { ...a, acao: { nome: 'Desfazer', faz } };
        this.segue();
      } else this.#oferta = { ate: Date.now() + 1500, faz }; // O recado na tela é do passo anterior: este fica para o próximo.
      return;
    }
    const n = this.#n;
    this.#oferta = { ate: Date.now() + 1500, faz };
    this.#falta = setTimeout(() => this.#n === n && this.mostra(texto, faz), 700);
  }
  /** O que o passo fez já está aberto na tela: o recado não sai. Desfazer continua no alto da tela e na história do dia. */
  naTela(): void {
    clearTimeout(this.#falta);
    this.#oferta = null;
  }
  mostra(texto: string, desfazer?: () => void, nome = 'Desfazer', tom: Aviso['tom'] = 'normal'): void {
    if (this.#dito && tom === 'normal') return void this.#dito.push(texto);
    if (!desfazer && tom === 'normal' && this.#oferta && this.#oferta.ate > Date.now()) desfazer = this.#oferta.faz;
    this.#oferta = null;
    this.#em = Date.now();
    this.atual = { id: ++this.#n, texto, tom, acao: desfazer && { nome, faz: desfazer } };
    this.saindo = false;
    this.segue();
  }
  ruim(texto: string, faz?: () => void, nome = 'Tentar de novo'): void {
    const codigo = !faz && this.aoPedirAjuda ? /Código ([0-9A-F]{4}-[0-9A-F]{4})/.exec(texto)?.[1] : undefined;
    if (codigo) [faz, nome] = [() => this.aoPedirAjuda?.(codigo), 'Pedir ajuda'];
    this.mostra(texto, faz, nome, 'ruim');
  }
  /** Faz sem recado no pé da tela e devolve o que ele diria. O que deu errado continua aparecendo. */
  async quieto<T>(faz: () => Promise<T>): Promise<{ r: T; dito: string }> {
    const meu = (this.#dito = [] as string[]);
    try {
      return { r: await faz(), dito: meu.join(' ') };
    } finally {
      if (this.#dito === meu) this.#dito = null;
    }
  }
  /** Já de saída, nada segura: parado no meio, o recado ficaria invisível por cima dos botões. */
  segura(): void {
    if (!this.saindo) clearTimeout(this.#t);
  }
  segue(): void {
    if (this.saindo) return;
    clearTimeout(this.#t);
    this.#t = setTimeout(() => this.fecha(), this.atual?.acao || this.atual?.tom === 'ruim' ? 8000 : 5000);
  }
  fecha(): void {
    clearTimeout(this.#t);
    this.saindo = true;
    this.#t = setTimeout(() => {
      this.atual = null;
      this.saindo = false;
    }, 140);
  }
  age(): void {
    const f = this.atual?.acao?.faz;
    this.fecha();
    f?.();
  }
}
export const avisos = new Avisos();

/** A comemoração do que foi concluído. */
class Festa {
  atual = $state<{ titulo: string; texto: string } | null>(null);
  #t: ReturnType<typeof setTimeout> | undefined;
  mostra(titulo: string, texto: string): void {
    clearTimeout(this.#t);
    this.atual = { titulo, texto };
    this.#t = setTimeout(() => (this.atual = null), 2800);
  }
}
export const festa = new Festa();
