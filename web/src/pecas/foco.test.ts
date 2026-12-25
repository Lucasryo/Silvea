import { expect, it } from 'vitest';
import { caminho, noLugar } from './foco';

/** Uma árvore de mentira, só com o que a conta usa: pai, filhos e quem contém quem. */
class No {
  parentElement: No | null = null;
  children: No[] = [];
  constructor(readonly nome: string, ...f: No[]) {
    for (const x of f) this.poe(x);
  }
  poe(x: No): void {
    x.parentElement = this;
    this.children.push(x);
  }
  tira(x: No): void {
    x.parentElement = null;
    this.children = this.children.filter((y) => y !== x);
  }
  contains(x: No): boolean {
    return x === this || this.children.some((y) => y.contains(x));
  }
}
const e = (n: No): Element => n as unknown as Element;
const nome = (x: Element | null): string => (x as unknown as No).nome;

it('a linha resolvida some e o foco fica na que tomou o lugar dela, e não no botão', () => {
  const linhas = [1, 2, 3].map((n) => new No(`linha ${n}`, new No(`botão ${n}`)));
  const lista = new No('lista', ...linhas), tela = new No('tela', new No('título'), lista);
  const l = caminho(e(linhas[1]!.children[0]!), e(tela));
  lista.tira(linhas[1]!);
  expect(nome(noLugar(l, e(tela)))).toBe('linha 3');
  // Era a última: fica na que sobrou por último.
  lista.tira(linhas[2]!);
  expect(nome(noLugar(l, e(tela)))).toBe('linha 1');
  // Não sobrou linha: a lista vazia segura.
  lista.tira(linhas[0]!);
  expect(nome(noLugar(l, e(tela)))).toBe('lista');
  // A lista inteira saiu: a tela.
  tela.tira(lista);
  expect(nome(noLugar(l, e(tela)))).toBe('tela');
});
it('fora da tela não há caminho', () => {
  expect(caminho(e(new No('solto')), e(new No('tela')))).toEqual([]);
});
