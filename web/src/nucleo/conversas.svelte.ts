import type { Canal, Colega } from '../gestao/tipos';
import { le } from './api';
import type { Mudou } from './aovivo';
import { aoVivo, sessao } from './sessao.svelte';

/** As conversas da pessoa e quantos recados ela ainda não viu. O menu e a tela de recados leem daqui. */
class Conversas {
  canais = $state.raw<Canal[] | null>(null);
  /** A conversa aberta na tela já conta como lida. */
  aberta = $state('');
  novos = $derived((this.canais ?? []).reduce((n, c) => n + (c.id === this.aberta ? 0 : c.novos), 0));
  #casa = $state.raw<Colega[]>([]);
  /** Quem trabalha comigo e ainda entra: nome e cargo, que é o que todos da equipe leem. */
  gente = $derived(this.#casa.filter((p) => p.id !== sessao.eu?.usuario.id));
  #solta: (() => void)[] = [];
  #t: ReturnType<typeof setTimeout> | undefined;

  liga(): void {
    if (this.#solta.length || !sessao.tem('recados')) return;
    this.#solta = [
      // O aviso traz o canal. Um que não está na lista pode ser conversa nova: busca também, com mais calma.
      aoVivo.ouve('mudou', (d) => {
        const m = d as Mudou;
        if (m.tipo === 'recado') this.#logo(this.canais?.some((c) => c.id === m.id) ? 150 : 2000);
      }),
      aoVivo.ouve('recarregue', () => {
        this.#logo(300);
        void this.colegas();
      }),
    ];
    this.#logo(600);
    void this.colegas();
  }
  /** Lê de novo ao abrir uma janela de escolher gente: alguém pode ter entrado na equipe agora. */
  async colegas(): Promise<void> {
    try {
      this.#casa = (await le<{ itens: Colega[] }>('/equipe/colegas')).itens;
    } catch {
      /* fica a lista de antes */
    }
  }
  desliga(): void {
    clearTimeout(this.#t);
    for (const f of this.#solta) f();
    this.#solta = [];
  }
  #logo(ms: number): void {
    clearTimeout(this.#t);
    this.#t = setTimeout(() => void this.busca(), ms + Math.random() * 500);
  }
  async busca(): Promise<void> {
    try {
      this.canais = (await le<{ itens: Canal[] }>('/recados')).itens;
    } catch {
      /* o número do menu não pode derrubar nada */
    }
  }
  nome(c: Canal): string {
    return c.nome ?? c.pessoas.find((p) => p.id !== sessao.eu?.usuario.id)?.nome ?? 'Conversa';
  }
}
export const conversas = new Conversas();
