/** O que é da tela inteira: a água que sobe, a letra e a falta de internet. */
class Tela {
  nivel = $state(0.2);
  vira = $state(false);
  letra = $state(false);
  semRede = $state(false);
  /** Nas perguntas, o topo mostra o passo no lugar da marca. */
  passo = $state(false);
  #vezes = 0;
  agua(nivel: number): void {
    this.nivel = nivel;
    // Fora do estado: ler e escrever o mesmo valor dentro de um efeito não acaba nunca.
    this.vira = Boolean(++this.#vezes % 2);
  }
}
export const tela = new Tela();
