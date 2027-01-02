import type { Convenio } from '../dinheiro/tipos';
import { le, pede, recado } from '../nucleo/api';
import type { Mudou } from '../nucleo/aovivo';
import { uuid7 } from '../nucleo/id';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Id } from '../nucleo/tipos';

/** Um convênio que se pode escolher. Só os que a clínica aceita hoje. */
export interface Opcao { id: Id; nome: string }

/** A lista é uma só para a tela inteira: quem abre o segundo seletor já a encontra pronta. */
class Opcoes {
  itens = $state.raw<Opcao[] | null>(null);
  erro = $state('');
  #indo = false;
  #ouve = false;
  readonly busca = async (): Promise<void> => {
    if (!this.#ouve) {
      this.#ouve = true;
      aoVivo.ouve('mudou', (d) => void ((d as Mudou).tipo === 'convenio' && this.itens && this.busca()));
    }
    if (this.#indo) return;
    this.#indo = true;
    try {
      this.itens = (await le<{ itens: Opcao[] }>('/convenios/opcoes')).itens;
      this.erro = '';
    } catch (e) {
      this.erro = recado(e);
    } finally {
      this.#indo = false;
    }
  };
  /** Cadastra pelo nome e já deixa na lista. Prazos e preços se combinam depois, na ficha dele: até lá, a guia diz que falta o valor. */
  readonly cria = async (nome: string): Promise<Convenio> => {
    const n = await pede<Convenio>('PUT', `/convenios/${uuid7()}`, { versao: 0, nome, ativo: true });
    // Lista que ainda não veio continua por vir: só com o novo, as telas mostrariam um convênio só.
    if (this.itens) this.itens = [...this.itens, { id: n.id, nome: n.nome }].sort((a, b) => a.nome.localeCompare(b.nome, 'pt-BR'));
    // O primeiro convênio acende o menu dele, sem sair e entrar.
    if (sessao.eu) sessao.eu = { ...sessao.eu, convenios: true };
    return n;
  };
}
export const opcoes = new Opcoes();
