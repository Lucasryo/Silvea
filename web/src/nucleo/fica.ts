/** Sem internet, trocar de tela tiraria o que está escrito e poria um erro no lugar. Aqui se decide quando a pessoa fica. */
const consulta = (c: string): string | undefined => /^\/atendimento\/[^/?#]+/.exec(c)?.[0];
const caminho = (para: string): string => para.split(/[?#]/)[0]!;
export const raizDe = (para: string): string => caminho(para).split('/')[1] ?? '';

/**
 * Da consulta aberta não se sai sem internet: nem para outra tela, nem para uma parte que ainda não abriu nela. Das outras,
 * só se vai para a tela que este aparelho já tem.
 */
export function fica(o: { de: string; para: string; naRede: boolean; visto: (onde: string) => boolean }): boolean {
  if (o.naRede) return false;
  const de = caminho(o.de), para = caminho(o.para), dela = consulta(de);
  if (de === para) return false;
  if (!dela) return !o.visto(raizDe(para));
  return consulta(para) === dela ? para !== dela && !o.visto(para) : true;
}

/**
 * "Esta tela abre quando ela voltar": o que o aviso diz, acontece. Guarda a última tela pedida sem internet, e a abre
 * assim que a rede volta. Quem foi para outro lugar nesse meio tempo não é puxado de volta, e quem voltou a escrever
 * ganha um botão: a tela não sai de baixo das mãos.
 */
export class Espera {
  #pedido: { de: string; vai: () => void; escreve?: true } | null = null;
  pede(de: string, vai: () => void): void {
    this.#pedido = { de: caminho(de), vai };
  }
  /** A pessoa andou, ou abriu assim mesmo: o pedido de antes não vale mais. */
  andou(onde: string): void {
    if (this.#pedido && this.#pedido.de !== caminho(onde)) this.#pedido = null;
  }
  escreveu(): void {
    if (this.#pedido) this.#pedido.escreve = true;
  }
  voltou(onde: string, oferece: (vai: () => void) => void): void {
    this.andou(onde);
    const p = this.#pedido;
    this.#pedido = null;
    if (p?.escreve) oferece(p.vai);
    else p?.vai();
  }
}
