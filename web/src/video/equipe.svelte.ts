/**
 * O vídeo de quem atende. Mora fora da tela da consulta: ir à receita, à agenda ou a um documento não derruba a
 * conversa, e quem volta à consulta encontra o vídeo no lugar dele.
 */
import { le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { envia } from '../nucleo/envio';
import { uuid7 } from '../nucleo/id';
import { parado } from '../nucleo/parado.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { diaCheio, partes } from '../nucleo/tempo';
import { primeiro } from '../nucleo/texto';
import type { Id, Marca } from '../nucleo/tipos';
import { faltou, imagem, pega, som, type Falta, type Lente } from './aparelho';
import { videoAqui } from './aqui.svelte';
import { Ligacao } from './ligacao.svelte';
import type { Dito, Entrada, VideoDaConsulta } from './tipos';

export interface Consulta { id: Id; paciente: Id; nome: string; area: string }
export const DIZ_FALTA: Record<Falta, string> = {
  nao_deixou: 'O navegador não deixou usar o microfone. Libere no cadeado ao lado do endereço e tente de novo.',
  ocupado: 'Outro programa está usando o microfone. Feche-o e tente de novo.',
  nao_tem: 'Este computador não tem microfone que o navegador alcance. Ligue um e tente de novo.',
  sem_https: 'O vídeo só funciona em endereço seguro, que começa por https.',
};

class Video {
  lig = $state.raw<Ligacao | null>(null);
  de = $state.raw<Consulta | null>(null);
  abrindo = $state(false);
  erro = $state('');
  semCamera = $state(false);
  /** Uma consulta com lugar para ele. Zero, ele anda solto por cima da tela em que a pessoa estiver. */
  postos = $state(0);
  solto = $state(false);
  get grande(): boolean {
    return videoAqui.grande;
  }
  set grande(v: boolean) {
    videoAqui.grande = v;
  }
  /** O canto em que ficou: 0 e 1 no alto, 2 e 3 embaixo, da esquerda para a direita. No bolso começa no alto, longe dos botões do pé. */
  canto = $state(innerWidth > 900 ? 3 : 1);
  /** O que o paciente apontou e a consulta ainda não pôs no corpo. */
  apontadas = $state.raw<Marca[]>([]);
  pediuAponta = $state(false);
  foto = $state.raw<{ id: Id; fase: 'pedida' | 'vindo' | 'guardada' } | null>(null);
  fotos = $state(0);
  #lente: Lente = 'user';
  #preso: (() => void) | null = null;
  #contou = false;
  #tFoto: ReturnType<typeof setTimeout> | undefined;

  da(atendimento: Id): boolean {
    return this.de?.id === atendimento && this.lig !== null;
  }
  async abre(c: Consulta, excecao?: string): Promise<boolean> {
    if (this.abrindo) return false;
    if (this.lig && !this.da(c.id)) {
      this.erro = `O vídeo com ${primeiro(this.de!.nome)} ainda está aberto. Encerre antes de abrir outro.`;
      return false;
    }
    this.abrindo = true;
    this.erro = '';
    try {
      const { fluxo, semCamera } = await pega(this.#lente, c.area === 'fono');
      this.semCamera = semCamera !== null;
      let e: Entrada;
      try {
        e = await pede<Entrada>('POST', `/atendimentos/${c.id}/video`, excecao ? { excecao } : {}, { repete: true });
      } catch (x) {
        fluxo.getTracks().forEach((t) => t.stop());
        throw x;
      }
      const lig = new Ligacao('equipe', {
        manda: (passe, sinais) => pede('POST', `/videos/${e.sala.id}/sinais`, { passe, sinais }, { tentativas: 1 }),
        ouve: (passe, depois, versao, sinal) => pede('POST', `/videos/${e.sala.id}/ouvir`, { passe, depois, versao }, { tentativas: 1, sinal }),
      }, e, fluxo);
      lig.ouve((d) => this.#ouviu(d));
      lig.quandoVierFoto((id, b) => void this.#guarda(id, b));
      this.#contou = Boolean(e.sala.comecou_em);
      this.fotos = e.sala.fotos;
      this.de = c;
      this.lig = lig;
      videoAqui.aberto = true;
      this.#preso ??= parado.segura();
      return true;
    } catch (e) {
      this.erro = (e as Error).message.startsWith('sem_') ? DIZ_FALTA[faltou(e)] : recado(e);
      return false;
    } finally {
      this.abrindo = false;
    }
  }
  /** O lado de fora vê a primeira imagem ou voz chegar: é a hora em que a conversa começou. */
  async comecou(): Promise<void> {
    const l = this.lig;
    if (!l || this.#contou) return;
    this.#contou = true;
    try {
      l.sala = await pede('POST', `/videos/${l.sala.id}/comecou`, { passe: l.passe }, { repete: true });
    } catch {
      this.#contou = false;
    }
  }
  async encerra(): Promise<void> {
    const l = this.lig, c = this.de;
    if (!l || !c) return;
    try {
      await pede('POST', `/videos/${l.sala.id}/encerrar`, {}, { repete: true });
      this.larga();
      avisos.mostra('O vídeo acabou. O atendimento continua aberto', () => void this.abre(c), 'Abrir de novo');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  /** Fecha deste lado, sem mexer na sala. */
  larga(): void {
    this.lig?.larga();
    this.lig = null;
    videoAqui.aberto = false;
    this.de = null;
    this.grande = this.solto = this.pediuAponta = false;
    this.foto = null;
    clearTimeout(this.#tFoto);
    this.#preso?.();
    this.#preso = null;
  }
  #ouviu(d: Dito): void {
    if (d.t === 'marca') {
      const forca = Math.max(0, Math.min(10, Math.round(Number(d.forca) || 0)));
      if (typeof d.regiao !== 'string' || !Array.isArray(d.ponto) || d.ponto.length !== 3 || !d.ponto.every((v) => Number.isFinite(v) && Math.abs(v) < 3)) return;
      this.apontadas = [...this.apontadas, { id: uuid7(), regiao: d.regiao.slice(0, 60), lado: d.lado === 'direito' || d.lado === 'esquerdo' ? d.lado : null, tipo: null, forca, desde: null, nota: 'Apontado no vídeo', ponto: d.ponto }];
      navigator.vibrate?.(20);
    } else if (d.t === 'aponta' && !d.pede) this.pediuAponta = false;
    else if (d.t === 'foto_nao' && d.id === this.foto?.id) {
      this.foto = null;
      avisos.mostra(d.porque === 'nao_quis' ? `${primeiro(this.de?.nome ?? '')} preferiu não mandar a foto` : 'O aparelho de lá não conseguiu tirar a foto');
    }
  }
  aponta(pede: boolean): void {
    if (this.lig?.diz({ t: 'aponta', pede })) this.pediuAponta = pede;
  }
  pedeFoto(): void {
    const id = uuid7();
    if (!this.lig?.diz({ t: 'foto', id })) return avisos.ruim('Espere a conexão voltar para pedir a foto.');
    this.foto = { id, fase: 'pedida' };
    clearTimeout(this.#tFoto);
    this.#tFoto = setTimeout(() => void (this.foto?.fase === 'pedida' && (this.foto = null)), 120_000);
  }
  /** Só entra na ficha a foto que foi pedida aqui e que a pessoa autorizou lá: o número é o mesmo nos dois lados. */
  async #guarda(id: Id, b: Blob): Promise<void> {
    const c = this.de;
    if (!c || this.foto?.id !== id) return;
    this.foto = { id, fase: 'vindo' };
    const q = new URLSearchParams({ id, tipo: 'foto', titulo: `Foto tirada no vídeo de ${diaCheio(partes(Date.now(), sessao.fuso).dia)}`, atendimento_id: c.id });
    try {
      await envia(`/pacientes/${c.paciente}/anexos/enviar?${q}`, b);
      this.foto = { id, fase: 'guardada' };
      this.fotos++;
      setTimeout(() => void (this.foto?.id === id && (this.foto = null)), 6000);
    } catch (e) {
      this.foto = null;
      avisos.ruim(recado(e));
    }
  }
  async troca(q: { camera?: string; microfone?: string }): Promise<void> {
    const l = this.lig;
    if (!l?.meu) return;
    try {
      const novo = await navigator.mediaDevices.getUserMedia(q.camera ? { video: { ...imagem('user'), deviceId: { exact: q.camera } } } : { audio: { ...som(this.de?.area === 'fono'), deviceId: { exact: q.microfone! } } });
      const fica = l.meu.getTracks().filter((t) => t.kind !== novo.getTracks()[0]!.kind);
      await l.veste(new MediaStream([...fica, ...novo.getTracks()]));
      if (q.camera) this.semCamera = false;
    } catch {
      avisos.ruim('Este aparelho não abriu. Ele pode estar em uso por outro programa.');
    }
  }
}
export const video = new Video();
export const leVideo = (atendimento: Id): Promise<VideoDaConsulta> => le<VideoDaConsulta>(`/atendimentos/${atendimento}/video`);
