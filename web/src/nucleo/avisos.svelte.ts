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
  mostra(texto: string, desfazer?: () => void, nome = 'Desfazer', tom: Aviso['tom'] = 'normal'): void {
    this.atual = { id: ++this.#n, texto, tom, acao: desfazer && { nome, faz: desfazer } };
    this.saindo = false;
    this.segue();
  }
  ruim(texto: string, faz?: () => void, nome = 'Tentar de novo'): void {
    this.mostra(texto, faz, nome, 'ruim');
  }
  segura(): void {
    clearTimeout(this.#t);
  }
  segue(): void {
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
