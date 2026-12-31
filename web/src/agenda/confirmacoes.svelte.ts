import { le, pede, recado } from '../nucleo/api';
import type { Mudou } from '../nucleo/aovivo';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import { horaDe, partes, somaDias } from '../nucleo/tempo';
import { primeiro } from '../nucleo/texto';
import type { Compromisso, Dia, Id, Instante } from '../nucleo/tipos';

export type Por = 'mensagem' | 'ligacao' | 'pessoalmente';
export interface Pedido { id: Id | null; por: Por; quando: Instante; quem: string | null; resposta: 'nao_atendeu' | 'vai_ver' | null }
export interface Falta {
  compromisso_id: Id; paciente: { id: Id; nome: string }; profissional_id: Id; tipo_id: Id; inicio: Instante; versao: number; por_video?: boolean;
  telefone?: string; aceita_mensagem: boolean; quantos: number; ultimo: Pedido | null;
  /** Até quando a clínica espera o sim. */
  ate: Instante; passou: boolean;
}

/** De hoje até uns dias à frente: a coluna da agenda e a fila aberta leem os mesmos dias. */
export function faixaDe(dia: Dia): [Dia, Dia] {
  const perto = somaDias(sessao.hoje, 4);
  return [sessao.hoje, dia > perto && dia <= somaDias(sessao.hoje, 14) ? dia : perto];
}

/** Quem já foi chamado a confirmar, por quem e por onde. É a mesma fila em todos os computadores. */
class Confirmacoes {
  itens = $state.raw<Falta[]>([]);
  leu = $state(false);
  #faixa: [Dia, Dia] | null = null;
  #t: ReturnType<typeof setTimeout> | undefined;
  #vez = 0;
  /** A última leitura chegou inteira e nenhuma está a caminho: só assim dá para dizer que um aviso não muda a fila. */
  #certa = false;

  /** A tela que mostra a fila pede os dias dela. Devolve como parar de ouvir. */
  mostra(de: Dia, ate: Dia): () => void {
    if (this.#faixa?.[0] !== de || this.#faixa[1] !== ate) {
      this.#faixa = [de, ate];
      void this.busca();
    }
    // Junta avisos seguidos e sorteia a espera: a equipe toda ouve junto.
    const logo = (): void => {
      clearTimeout(this.#t);
      this.#t = setTimeout(() => void this.busca(), 200 + Math.random() * 500);
    };
    const f = [aoVivo.ouve('mudou', (d) => ['confirmacao', 'mensagem'].includes((d as Mudou).tipo) && logo()), aoVivo.ouve('compromisso', (d) => this.#muda(d as Compromisso) && logo()), aoVivo.ouve('recarregue', logo)];
    return () => f.forEach((x) => x());
  }
  /** Na fila só há quem está marcado, e nestes dias. Quem já confirmou chega, entra e sai sem mexer nela. */
  #muda(c: Compromisso): boolean {
    const [de, ate] = this.#faixa ?? ['', ''];
    const dia = partes(c.inicio, sessao.fuso).dia;
    return !this.#certa || Boolean(this.de(c.id)) || (c.situacao === 'marcado' && dia >= de && dia <= ate);
  }
  async busca(): Promise<void> {
    if (!this.#faixa) return;
    const [de, ate] = this.#faixa, vez = ++this.#vez;
    this.#certa = false;
    try {
      const r = await le<{ itens: Falta[] }>(`/agenda/confirmacoes?de=${de}&ate=${ate}`);
      // Resposta velha, que chegou depois de um pedido novo, não cobre a nova.
      if (vez !== this.#vez) return;
      this.itens = r.itens;
      this.leu = this.#certa = true;
    } catch {
      /* a memória dos pedidos não pode derrubar a agenda */
    }
  }
  de(id: Id): Falta | undefined {
    return this.itens.find((x) => x.compromisso_id === id);
  }
  async pediu(id: Id, por: Por, resposta: Pedido['resposta'] = null): Promise<boolean> {
    try {
      await pede('POST', `/agenda/compromissos/${id}/pedido`, { id: uuid7(), por, ...(resposta && { resposta }) }, { repete: true });
      await this.busca();
      return true;
    } catch (e) {
      avisos.ruim(recado(e));
      return false;
    }
  }
}
export const confirmacoes = new Confirmacoes();

const POR: Record<Por, string> = { mensagem: 'por mensagem', ligacao: 'por telefone', pessoalmente: 'pessoalmente' };
/** "Bia pediu hoje às 9:12 por mensagem", "Bia ligou às 9:12 e ninguém atendeu". */
export function falaPedido(p: Pedido): string {
  const { dia } = partes(p.quando, sessao.fuso);
  const quando = `${dia === sessao.hoje ? '' : `dia ${dia.slice(8)}/${dia.slice(5, 7)} `}às ${horaDe(p.quando, sessao.fuso)}`;
  const quem = p.quem ? primeiro(p.quem) : 'A rotina';
  if (p.resposta === 'nao_atendeu') return `${quem} ligou ${quando} e ninguém atendeu`;
  if (p.resposta === 'vai_ver') return `${quem} falou ${quando}: vai ver e responde`;
  return `${quem} pediu ${quando} ${POR[p.por]}`;
}
