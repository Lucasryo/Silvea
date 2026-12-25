import { pal } from '../areas/palavras.svelte';
import { mount, unmount } from 'svelte';
import { ErroApi, le, pede } from '../nucleo/api';
import type { Mudou } from '../nucleo/aovivo';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { parado } from '../nucleo/parado.svelte';
import { aoVivo } from '../nucleo/sessao.svelte';
import type { Id } from '../nucleo/tipos';
import endereco from './microfone.worklet.js?url';
import Ouvindo from './Ouvindo.svelte';
import { Cortador, HZ, Reduz, volume, wav, type PedacoDeSom } from './som';
import type { Conversa } from './tipos';

/** Uma escuta por vez. Continua ao trocar de tela, e o sinal na janela vai junto: ninguém é ouvido sem ver. */
class Gravador {
  id = $state<Id | null>(null);
  atendimento = $state<Id | null>(null);
  nome = $state('');
  pausada = $state(false);
  terminando = $state(false);
  /** Milésimos já ouvidos, sem contar a pausa. */
  tempo = $state(0);
  /** De 0 a 1, para a gota pulsar. */
  nivel = $state(0);
  ultima = $state('');
  falta = $state(0);
  /** A conversa que acabou, esperando a folha abrir o rascunho. */
  pronta = $state.raw<{ atendimento: Id; id: Id } | null>(null);
  #fio: MediaStream | null = null;
  #ctx: AudioContext | null = null;
  #corta = new Cortador();
  #n = 0;
  #fila: (PedacoDeSom & { n: number })[] = [];
  #subindo = false;
  /** Ouvir a consulta é estar aqui: a tela não trava no meio da conversa. */
  #presente: (() => void) | null = null;
  #solta: (() => void)[] = [];
  #sinal: Record<string, unknown> | null = null;

  /** `concordou`: a pessoa perguntou ao paciente e ouviu sim. O microfone abre antes, para o erro vir antes do registro. */
  async comeca(atendimento: Id, nome: string): Promise<void> {
    if (this.id) throw new ErroApi(0, 'ouvindo', `Já estou ouvindo a ${pal.ato} de ${this.nome}. Termine essa antes.`);
    const fio = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true } }).catch((e: DOMException) => {
      throw new ErroApi(0, 'sem_microfone', e.name === 'NotAllowedError' ? 'O navegador não deixou usar o microfone. Libere no cadeado ao lado do endereço.' : 'Não achei um microfone neste computador.');
    });
    try {
      const ctx = new AudioContext();
      this.#ctx = ctx;
      await ctx.audioWorklet.addModule(endereco);
      const id = uuid7();
      await pede('POST', `/atendimentos/${atendimento}/gravacoes`, { id, concordou: true }, { repete: true });
      const no = new AudioWorkletNode(ctx, 'microfone', { numberOfOutputs: 0 });
      const reduz = new Reduz(ctx.sampleRate);
      no.port.onmessage = (e: MessageEvent<Float32Array>) => this.#bloco(reduz.bloco(e.data));
      ctx.createMediaStreamSource(fio).connect(no);
      await ctx.resume();
      Object.assign(this, { id, atendimento, nome, tempo: 0, ultima: '', pausada: false, terminando: false, pronta: null, falta: 0 });
      this.#fio = fio;
      this.#n = 0;
      this.#corta = new Cortador();
      // Tiraram o microfone da tomada, ou outro programa tomou conta.
      fio.getAudioTracks()[0]?.addEventListener('ended', () => {
        avisos.ruim('O microfone parou. O que já foi ouvido está guardado.');
        void this.termina();
      });
      this.#solta = [aoVivo.ouve('mudou', (d) => (d as Mudou).id === id && void this.#le())];
      this.#presente = parado.segura();
      this.#sinal = mount(Ouvindo, { target: document.body, props: { g: this } });
      addEventListener('beforeunload', this.#segura);
    } catch (e) {
      fio.getTracks().forEach((t) => t.stop());
      void this.#ctx?.close();
      this.#ctx = null;
      throw e;
    }
  }
  readonly #segura = (e: BeforeUnloadEvent): void => e.preventDefault();
  #bloco(b: Float32Array): void {
    if (this.pausada || !this.id) return;
    this.tempo += (b.length / HZ) * 1000;
    this.nivel = Math.min(1, volume(b) * 6);
    this.#guarda(this.#corta.poe(b));
  }
  #guarda(p: PedacoDeSom | null): void {
    if (!p) return;
    this.#fila.push({ ...p, n: this.#n++ });
    this.falta = this.#fila.length;
    void this.#sobe();
  }
  /** Um de cada vez, na ordem. Sem internet o som espera na memória e tenta de novo. */
  async #sobe(): Promise<void> {
    if (this.#subindo) return;
    this.#subindo = true;
    for (let p = this.#fila[0]; p && this.id; p = this.#fila[0]) {
      try {
        const r = await fetch(`/api/v1/gravacoes/${this.id}/pedacos/${p.n}?de_ms=${p.de_ms}`, { method: 'PUT', headers: { 'x-silvea': '1', 'content-type': 'audio/wav' }, body: wav(p.som) });
        // Cheio ou fora do ar volta; recusado não adianta repetir.
        if (r.status >= 500) throw new Error();
        if (!r.ok) avisos.ruim('Um trecho da conversa não foi aceito e ficou de fora.');
        this.#fila.shift();
        this.falta = this.#fila.length;
      } catch {
        await new Promise((f) => setTimeout(f, 3000));
      }
    }
    this.#subindo = false;
  }
  async #le(): Promise<Conversa | null> {
    if (!this.id) return null;
    const c = await le<Conversa>(`/gravacoes/${this.id}`).catch(() => null);
    this.ultima = c?.pedacos.flatMap((p) => p.falas).at(-1)?.texto ?? this.ultima;
    return c;
  }
  pausa(): void {
    this.pausada = !this.pausada;
    this.nivel = 0;
    // O microfone fecha de verdade: a luz do computador apaga.
    this.#fio?.getAudioTracks().forEach((t) => (t.enabled = !this.pausada));
    if (this.pausada) this.#guarda(this.#corta.fecha());
  }
  /** Para de ouvir, espera o último trecho virar texto e entrega para a folha. */
  async termina(): Promise<void> {
    const { id, atendimento } = this;
    if (!id || !atendimento || this.terminando) return;
    this.terminando = true;
    this.nivel = 0;
    this.#desliga();
    this.#guarda(this.#corta.fecha());
    const ate = Date.now() + 90_000;
    let c: Conversa | null = null;
    while (Date.now() < ate) {
      c = this.#fila.length ? c : await this.#le();
      if (!this.#fila.length && c?.pedacos.every((p) => p.situacao !== 'indo')) break;
      await new Promise((f) => setTimeout(f, 700));
    }
    const perdidos = (c?.pedacos.filter((p) => p.situacao !== 'pronto').length ?? 0) + this.#fila.length;
    await pede('POST', `/gravacoes/${id}/parar`).catch(() => {});
    this.#larga();
    if (perdidos) avisos.ruim(perdidos === 1 ? 'Um trecho da conversa não virou texto. Confira o que falta.' : `${perdidos} trechos da conversa não viraram texto. Confira o que falta.`);
    this.pronta = { atendimento, id };
  }
  /** O paciente mudou de ideia: para e some com tudo. */
  async apaga(): Promise<void> {
    const id = this.id;
    this.#desliga();
    this.#fila = [];
    this.#larga();
    if (id) await apagaConversa(id);
  }
  #desliga(): void {
    this.#fio?.getTracks().forEach((t) => t.stop());
    this.#fio = null;
    void this.#ctx?.close();
    this.#ctx = null;
  }
  #larga(): void {
    this.#presente?.();
    this.#presente = null;
    this.#solta.forEach((f) => f());
    this.#solta = [];
    this.id = this.atendimento = null;
    this.#fila = [];
    removeEventListener('beforeunload', this.#segura);
    if (this.#sinal) void unmount(this.#sinal, { outro: true });
    this.#sinal = null;
  }
}
export const gravador = new Gravador();
export type OGravador = Gravador;

export const apagaConversa = (id: Id): Promise<void> => pede('DELETE', `/gravacoes/${id}`);
