/** O que quem atende mostra: uma peça que já está na tela dele, uma imagem ou a tela do computador. */
import { le, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { pega } from '../nucleo/envio';
import type { Id, Lista } from '../nucleo/tipos';
import { video } from './equipe.svelte';
import { Quadro } from './quadro';

export interface Peca { nome: string; tela: HTMLCanvasElement }
interface Arquivo { id: Id; tipo: string; titulo: string; formato: string | null; situacao: string; feito_em: string | null; excluido_em?: string | null }

class Mostrar {
  quadro = $state.raw<Quadro | null>(null);
  #solta: (() => void) | null = null;

  /** As peças em 3D à vista. Qualquer uma serve: corpo, boca, garganta, casa, animal. */
  pecas(): Peca[] {
    return [...document.querySelectorAll<HTMLCanvasElement>('#tela canvas')]
      .filter((c) => c.offsetParent && c.clientWidth > 120 && c.clientHeight > 120)
      .map((c) => ({ tela: c, nome: c.closest('section[aria-label]')?.getAttribute('aria-label') ?? 'A peça da tela' }));
  }
  async peca(p: Peca): Promise<void> {
    this.para(false);
    const faixa = p.tela.captureStream(20).getVideoTracks()[0]!;
    const anda = (e: PointerEvent): void => {
      const r = p.tela.getBoundingClientRect();
      this.ponteiro((e.clientX - r.x) / r.width, (e.clientY - r.y) / r.height);
    };
    p.tela.addEventListener('pointermove', anda);
    // A peça só desenha quando algo se mexe: empurra um quadro para quem acabou de receber.
    const acorda = setInterval(() => (faixa as MediaStreamTrack & { requestFrame?: () => void }).requestFrame?.(), 1000);
    this.#solta = () => {
      p.tela.removeEventListener('pointermove', anda);
      clearInterval(acorda);
    };
    await video.lig?.mostra(faixa, p.nome);
  }
  async imagem(b: Blob, nome: string): Promise<void> {
    try {
      const q = new Quadro(await createImageBitmap(b));
      this.para(false);
      this.quadro = q;
      this.#solta = () => {
        q.solta();
        this.quadro = null;
      };
      await video.lig?.mostra(q.faixa(), nome);
    } catch {
      avisos.ruim('Este arquivo não é uma imagem que o navegador abre. Abra-o e mostre a sua tela.');
    }
  }
  async arquivos(paciente: Id): Promise<Arquivo[]> {
    return (await le<Lista<Arquivo>>(`/pacientes/${paciente}/anexos`)).itens.filter((a) => /jpe?g|png|webp/.test(a.formato ?? ''));
  }
  async daFicha(a: Arquivo): Promise<void> {
    try {
      await this.imagem((await pega(`/anexos/${a.id}/arquivo`)).blob, a.titulo);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  /** Só no computador: o celular não deixa mostrar a tela pelo navegador. */
  get temTela(): boolean {
    return 'getDisplayMedia' in (navigator.mediaDevices ?? {}) && matchMedia('(pointer: fine)').matches;
  }
  async tela(): Promise<void> {
    try {
      const s = await navigator.mediaDevices.getDisplayMedia({ video: { frameRate: 10 }, audio: false });
      this.para(false);
      const t = s.getVideoTracks()[0]!;
      t.onended = () => this.para();
      await video.lig?.mostra(t, 'A tela da clínica');
    } catch {
      /* desistiu na janela do navegador */
    }
  }
  #ultimo = 0;
  ponteiro(x: number, y: number): void {
    const agora = performance.now();
    if (agora - this.#ultimo < 50 || x < 0 || y < 0 || x > 1 || y > 1) return;
    this.#ultimo = agora;
    video.lig?.diz({ t: 'ponteiro', x, y, vivo: true });
  }
  para(diz = true): void {
    this.#solta?.();
    this.#solta = null;
    if (diz) void video.lig?.mostra(null, null);
  }
}
export const mostrar = new Mostrar();
