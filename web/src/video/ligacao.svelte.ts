/**
 * A conversa entre os dois aparelhos. Serve aos dois lados: quem atende sempre propõe, o paciente responde, e assim os
 * dois nunca propõem ao mesmo tempo. O servidor só leva os recados do começo; depois, tudo vai direto.
 */
import { ErroApi } from '../nucleo/api';
import { espera, pausa } from '../nucleo/espera';
import type { Id } from '../nucleo/tipos';
import { encolhe, DEGRAUS, Escada, SO_VOZ } from './qualidade';
import type { Dito, Entrada, Escuta, Lado, Sala, Sinal } from './tipos';

export interface Correio {
  manda: (passe: string, sinais: Sinal[]) => Promise<unknown>;
  ouve: (passe: string, depois: number, versao: number, sinal: AbortSignal) => Promise<Escuta>;
}
/**
 * `esperando`: o outro ainda não veio. `ligando`: os aparelhos se procuram. `voltando`: caiu e está voltando.
 * `sem_caminho`: a rede não deixou, e a tela diz. `outro`: a conversa foi para outra janela.
 */
export type Estado = 'esperando' | 'ligando' | 'ligada' | 'voltando' | 'sem_caminho' | 'acabou' | 'outro';

const PEDACO = 16_384;
const FOTO_MAX = 12 * 1024 * 1024;
const sorteia = (): string => Array.from(crypto.getRandomValues(new Uint8Array(6)), (x) => x.toString(16).padStart(2, '0')).join('');

export class Ligacao {
  sala = $state.raw<Sala>(null!);
  estado = $state<Estado>('esperando');
  /** O que chega do outro: a pessoa, e o que ela mostra. */
  dele = $state.raw<MediaStream | null>(null);
  mostrado = $state.raw<MediaStream | null>(null);
  /** O que o outro disse da câmera e do som dele. */
  outro = $state.raw<{ camera: boolean; rede: boolean; som: boolean; mostra: string | null }>({ camera: true, rede: false, som: true, mostra: null });
  meu = $state.raw<MediaStream | null>(null);
  camera = $state(true);
  som = $state(true);
  /** Só a voz porque a pessoa quis. */
  soVoz = $state(false);
  degrau = $state(1);
  /** O servidor não responde. A conversa direta continua. */
  semServidor = $state(false);
  /** Título do que eu mostro. */
  mostrando = $state<string | null>(null);
  /** Já houve imagem ou som do outro lado, nesta ligação. */
  chegou = $state(false);

  #lado: Lado;
  #correio: Correio;
  #passe: string;
  #depois: number;
  #caminhos: RTCIceServer[];
  #eu = sorteia();
  #par: string | undefined;
  #pc: RTCPeerConnection | null = null;
  #n = 0;
  #propos = -Infinity;
  #gelo: RTCIceCandidateInit[] = [];
  #temPar = false;
  #diz: RTCDataChannel | null = null;
  #arquivo: RTCDataChannel | null = null;
  #ouvintes = new Set<(d: Dito) => void>();
  #recebeFoto: ((id: Id, b: Blob) => void) | null = null;
  #saida: Sinal[] = [];
  #mandando = false;
  #fila: Promise<void> = Promise.resolve();
  #corta = new AbortController();
  #fim = false;
  #faixaMostra: MediaStreamTrack | null = null;
  #escada = new Escada();
  #refeitas = 0;
  #volta: ReturnType<typeof setTimeout> | undefined;
  #mede: ReturnType<typeof setInterval> | undefined;
  #trava: WakeLockSentinel | null = null;
  #solta: (() => void)[] = [];

  constructor(lado: Lado, correio: Correio, e: Entrada, meu: MediaStream | null) {
    this.#lado = lado;
    this.#correio = correio;
    this.sala = e.sala;
    this.#passe = e.passe;
    this.#depois = e.depois;
    this.#caminhos = e.caminhos;
    this.meu = meu;
    this.camera = Boolean(meu?.getVideoTracks().length);
    this.som = Boolean(meu?.getAudioTracks().length);
    const voltou = (): void => {
      this.#corta.abort();
      if (this.estado !== 'ligada') this.#pedeRefaz(true);
    };
    const olho = (): void => void (document.hidden || this.#acende());
    addEventListener('online', voltou);
    document.addEventListener('visibilitychange', olho);
    this.#solta = [() => removeEventListener('online', voltou), () => document.removeEventListener('visibilitychange', olho)];
    this.#mede = setInterval(() => void this.#confere().catch(() => {}), 2000);
    this.#acende();
    this.#manda({ t: 'oi', eu: this.#eu });
    void this.#escuta();
  }
  get passe(): string {
    return this.#passe;
  }
  /** Quem escuta recebe o que o outro disser, direto. Devolve o que solta. */
  ouve(f: (d: Dito) => void): () => void {
    this.#ouvintes.add(f);
    return () => this.#ouvintes.delete(f);
  }
  quandoVierFoto(f: ((id: Id, b: Blob) => void) | null): void {
    this.#recebeFoto = f;
  }

  // O fio com o servidor.
  #manda(s: Sinal): void {
    this.#saida.push(s);
    if (!this.#mandando) void this.#despacha();
  }
  async #despacha(): Promise<void> {
    this.#mandando = true;
    for (let i = 0; this.#saida.length && !this.#fim; ) {
      const leva = this.#saida.slice(0, 20);
      try {
        await this.#correio.manda(this.#passe, leva);
        this.#saida.splice(0, leva.length);
        i = 0;
      } catch (e) {
        if (this.#acabouPor(e)) break;
        await pausa(espera(Math.min(i++, 4), 400));
      }
    }
    this.#mandando = false;
  }
  async #escuta(): Promise<void> {
    for (let i = 0; !this.#fim; ) {
      this.#corta = new AbortController();
      const teto = setTimeout(() => this.#corta.abort(), 25_000);
      try {
        const r = await this.#correio.ouve(this.#passe, this.#depois, this.sala.versao, this.#corta.signal);
        i = 0;
        this.semServidor = false;
        if (r.depois !== undefined) this.#depois = r.depois;
        if (r.sala) this.#veSala(r.sala);
        for (const s of r.sinais ?? []) this.#fila = this.#fila.then(() => this.#chega(s)).catch((e: unknown) => console.warn('vídeo', e));
      } catch (e) {
        if (this.#fim || this.#acabouPor(e)) return;
        // Um tropeço só não é falta de servidor.
        this.semServidor = i > 1;
        await pausa(espera(Math.min(i++, 4), 400));
      } finally {
        clearTimeout(teto);
      }
    }
  }
  /** Recusa que não volta: a sala acabou, ou outra janela ficou com ela. */
  #acabouPor(e: unknown): boolean {
    if (!(e instanceof ErroApi) || e.status === 0 || e.status === 429 || e.status >= 500) return false;
    if (e.codigo === 'encerrado' && !this.sala.encerrado_em) this.sala = { ...this.sala, encerrado_em: new Date().toISOString() };
    this.#encerra(e.codigo === 'outro_aparelho' ? 'outro' : 'acabou');
    return true;
  }
  #veSala(s: Sala): void {
    this.sala = s;
    if (s.encerrado_em) return this.#encerra('acabou');
    const la = this.#lado === 'equipe' ? s.paciente_aqui : s.equipe_aqui;
    if (!la && this.estado !== 'ligada') this.estado = 'esperando';
  }

  // Os aparelhos se acham.
  async #chega(s: Sinal): Promise<void> {
    if (this.#fim || (s.para && s.para !== this.#eu)) return;
    if (s.t === 'oi') {
      if (this.#lado === 'paciente') {
        // Quem atende abriu a tela de novo: apresenta-se a ela.
        if (!s.para) this.#manda({ t: 'oi', eu: this.#eu, para: s.eu });
        return;
      }
      // Os dois entraram juntos: esta é a resposta ao meu oi, e já o conheço.
      if (s.para && s.eu === this.#par && this.#pc) return;
      this.#par = s.eu;
      this.#refeitas = 0;
      return this.#propoe(true);
    }
    if (s.t === 'refaz') {
      if (s.eu !== this.#par) return;
      // Os dois lados notam a queda juntos: a proposta que acabou de sair já serve ao pedido.
      if (!s.nova && this.#pc?.signalingState === 'have-local-offer' && performance.now() - this.#propos < 4000) return;
      return this.#propoe(Boolean(s.nova));
    }
    if (s.t === 'oferta') {
      if (this.#lado !== 'paciente' || (s.eu === this.#par && s.n <= this.#n)) return;
      if (s.nova || !this.#pc || s.eu !== this.#par) this.#abre();
      this.#par = s.eu;
      this.#n = s.n;
      try {
        return await this.#responde(s.sdp);
      } catch (e) {
        this.#manda({ t: 'refaz', eu: this.#eu, para: this.#par, nova: true });
        throw e;
      }
    }
    if (s.eu !== this.#par || !this.#pc) return;
    if (s.t === 'resposta') {
      if (s.n !== this.#n || this.#pc.signalingState !== 'have-local-offer') return;
      await this.#pc.setRemoteDescription({ type: 'answer', sdp: s.sdp });
      return this.#poeGelo();
    }
    if (s.n !== this.#n) return;
    if (this.#temPar) await this.#pc.addIceCandidate(s.c).catch(() => {});
    else this.#gelo.push(s.c);
  }
  async #poeGelo(): Promise<void> {
    this.#temPar = true;
    for (const c of this.#gelo.splice(0)) await this.#pc!.addIceCandidate(c).catch(() => {});
  }
  #abre(): void {
    this.#fechaPar();
    const pc = (this.#pc = new RTCPeerConnection({ iceServers: this.#caminhos, bundlePolicy: 'max-bundle' }));
    this.chegou = false;
    if (this.estado !== 'voltando') this.estado = 'ligando';
    pc.onicecandidate = (e) => {
      if (e.candidate && pc === this.#pc) this.#manda({ t: 'gelo', eu: this.#eu, para: this.#par, n: this.#n, c: e.candidate.toJSON() });
    };
    pc.onconnectionstatechange = () => pc === this.#pc && this.#muda(pc.connectionState);
    pc.ontrack = (e) => {
      const i = pc.getTransceivers().indexOf(e.transceiver);
      if (i === 2) return void (this.mostrado = new MediaStream([e.track]));
      const s = new MediaStream((this.dele?.getTracks() ?? []).filter((t) => t.kind !== e.track.kind));
      s.addTrack(e.track);
      this.dele = s;
    };
    // Combinados pelos dois, sem negociar de novo.
    const diz = (this.#diz = pc.createDataChannel('diz', { negotiated: true, id: 0 }));
    diz.onmessage = (e: MessageEvent<string>) => this.#ouviu(e.data);
    diz.onopen = () => this.#contaEstado();
    const arq = (this.#arquivo = pc.createDataChannel('arquivo', { negotiated: true, id: 1 }));
    arq.binaryType = 'arraybuffer';
    this.#recebe(arq);
    if (this.#lado === 'equipe') {
      pc.addTransceiver('audio', { direction: 'sendrecv' });
      pc.addTransceiver('video', { direction: 'sendrecv' });
      // Uma faixa à parte para o que se mostra: a pessoa não some da tela, e a letra fina não borra.
      pc.addTransceiver('video', { direction: 'sendonly' });
    }
  }
  #muda(e: RTCPeerConnectionState): void {
    clearTimeout(this.#volta);
    if (e === 'connected') {
      this.estado = 'ligada';
      this.#refeitas = 0;
      this.#contaEstado();
      return;
    }
    if (this.#fim) return;
    if (e === 'disconnected') {
      this.estado = 'voltando';
      // Oscilação de celular passa sozinha em um ou dois segundos.
      this.#volta = setTimeout(() => this.#pedeRefaz(), 2500);
    } else if (e === 'failed') this.#pedeRefaz();
  }
  #pedeRefaz(ja = false): void {
    clearTimeout(this.#volta);
    if (this.#fim || !this.#pc || !this.#par) return;
    const nunca = !this.chegou;
    this.#refeitas++;
    this.estado = nunca && this.#refeitas > 2 ? 'sem_caminho' : nunca ? 'ligando' : 'voltando';
    if (this.#lado === 'paciente') this.#manda({ t: 'refaz', eu: this.#eu, para: this.#par });
    else this.#fila = this.#fila.then(() => this.#propoe(this.#refeitas % 2 === 0)).catch(() => {});
    // Continua tentando enquanto a tela estiver aberta, cada vez com mais calma.
    this.#volta = setTimeout(() => this.#pc?.connectionState !== 'connected' && this.#pedeRefaz(), ja ? 6000 : Math.min(20_000, 5000 * this.#refeitas));
  }
  async #propoe(nova: boolean): Promise<void> {
    // Proposta que ninguém respondeu não se emenda: desfeita, a ordem das faixas muda, e o outro lado recusa para sempre.
    if (nova || !this.#pc?.currentRemoteDescription) {
      nova = true;
      this.#abre();
    }
    const pc = this.#pc!;
    // Duas propostas em seguida: a de antes não teve resposta e não vale mais.
    if (pc.signalingState === 'have-local-offer') await pc.setLocalDescription({ type: 'rollback' });
    this.#temPar = false;
    this.#gelo = [];
    const n = ++this.#n;
    this.#propos = performance.now();
    if (nova) await this.#poeFaixas();
    await pc.setLocalDescription(await pc.createOffer({ iceRestart: !nova }));
    if (pc !== this.#pc) return;
    this.#manda({ t: 'oferta', eu: this.#eu, para: this.#par, n, nova, sdp: pc.localDescription!.sdp });
  }
  async #responde(sdp: string): Promise<void> {
    const pc = this.#pc!;
    this.#temPar = false;
    await pc.setRemoteDescription({ type: 'offer', sdp });
    pc.getTransceivers().forEach((t, i) => (t.direction = i === 2 ? 'recvonly' : 'sendrecv'));
    await this.#poeFaixas();
    await pc.setLocalDescription(await pc.createAnswer());
    if (pc !== this.#pc) return;
    this.#manda({ t: 'resposta', eu: this.#eu, para: this.#par, n: this.#n, sdp: pc.localDescription!.sdp });
    await this.#poeGelo();
  }

  // O que eu mando.
  async #poeFaixas(): Promise<void> {
    const [som, cam, mostra] = this.#pc?.getTransceivers() ?? [];
    await som?.sender.replaceTrack(this.meu?.getAudioTracks()[0] ?? null);
    await cam?.sender.replaceTrack(this.camera ? (this.meu?.getVideoTracks()[0] ?? null) : null);
    if (this.#lado === 'equipe') await mostra?.sender.replaceTrack(this.#faixaMostra);
    await this.#ajusta();
  }
  async #ajusta(): Promise<void> {
    const cam = this.#pc?.getTransceivers()[1]?.sender;
    if (!cam?.track) return;
    // Mostrando um exame, a imagem dele é que precisa da rede.
    const q = this.soVoz ? SO_VOZ : this.mostrando ? Math.max(2, this.degrau) : this.degrau;
    const d = DEGRAUS[q]!;
    const p = cam.getParameters();
    const e = p.encodings[0];
    if (!e) return;
    e.active = q !== SO_VOZ;
    if (d.bps) {
      e.maxBitrate = d.bps;
      e.maxFramerate = d.fps;
      e.scaleResolutionDownBy = encolhe(Math.min(cam.track.getSettings().height ?? 720, cam.track.getSettings().width ?? 1280), d);
    }
    await cam.setParameters(p).catch(() => {});
  }
  /** Troca a câmera, ou o microfone, sem parar a conversa. */
  async veste(s: MediaStream): Promise<void> {
    const antes = this.meu;
    this.meu = s;
    s.getAudioTracks().forEach((t) => (t.enabled = this.som));
    await this.#poeFaixas();
    antes?.getTracks().filter((t) => !s.getTracks().includes(t)).forEach((t) => t.stop());
  }
  async poeCamera(sim: boolean): Promise<void> {
    this.camera = sim;
    this.meu?.getVideoTracks().forEach((t) => (t.enabled = sim));
    await this.#poeFaixas();
    this.#contaEstado();
  }
  poeSom(sim: boolean): void {
    this.som = sim;
    this.meu?.getAudioTracks().forEach((t) => (t.enabled = sim));
    this.#contaEstado();
  }
  async poeSoVoz(sim: boolean): Promise<void> {
    this.soVoz = sim;
    await this.#ajusta();
    this.#contaEstado();
  }
  async mostra(faixa: MediaStreamTrack | null, titulo: string | null): Promise<void> {
    const antes = this.#faixaMostra;
    this.#faixaMostra = faixa;
    this.mostrando = faixa ? titulo : null;
    if (faixa) faixa.contentHint = 'detail';
    await this.#pc?.getTransceivers()[2]?.sender.replaceTrack(faixa);
    if (antes && antes !== faixa) antes.stop();
    await this.#ajusta();
    this.#contaEstado();
  }

  // O que se dizem direto.
  diz(d: Dito): boolean {
    if (this.#diz?.readyState !== 'open') return false;
    this.#diz.send(JSON.stringify(d));
    return true;
  }
  #contaEstado(): void {
    const rede = !this.soVoz && this.degrau === SO_VOZ;
    this.diz({ t: 'estado', camera: this.camera && !this.soVoz && !rede, rede, som: this.som, mostra: this.mostrando });
  }
  #ouviu(t: string): void {
    if (typeof t !== 'string' || t.length > 4096) return;
    let d: Dito;
    try {
      d = JSON.parse(t) as Dito;
    } catch {
      return;
    }
    if (d.t === 'estado') this.outro = { camera: d.camera === true, rede: d.rede === true, som: d.som === true, mostra: typeof d.mostra === 'string' ? d.mostra.slice(0, 120) : null };
    for (const f of this.#ouvintes) f(d);
  }
  /** Manda a foto em pedaços, sem encher a fila que a voz também usa. */
  async mandaFoto(id: Id, b: Blob, andou: (parte: number) => void): Promise<void> {
    const c = this.#arquivo;
    if (c?.readyState !== 'open' || b.size > FOTO_MAX) throw new Error('fechado');
    c.bufferedAmountLowThreshold = PEDACO * 4;
    c.send(JSON.stringify({ id, tam: b.size }));
    const tudo = await b.arrayBuffer();
    for (let i = 0; i < tudo.byteLength; i += PEDACO) {
      if (c.bufferedAmount > PEDACO * 16) await Promise.race([new Promise((ok) => c.addEventListener('bufferedamountlow', ok, { once: true })), pausa(4000)]);
      if (c.readyState !== 'open') throw new Error('caiu');
      c.send(tudo.slice(i, i + PEDACO));
      andou(Math.min(1, (i + PEDACO) / tudo.byteLength));
    }
  }
  #recebe(c: RTCDataChannel): void {
    let foto: { id: Id; tam: number } | null = null;
    let partes: ArrayBuffer[] = [];
    let tem = 0;
    c.onmessage = (e: MessageEvent<string | ArrayBuffer>) => {
      if (typeof e.data === 'string') {
        const h = JSON.parse(e.data) as { id: Id; tam: number };
        foto = this.#recebeFoto && h.tam > 0 && h.tam <= FOTO_MAX && /^[0-9a-f-]{36}$/.test(h.id) ? h : null;
        partes = [];
        tem = 0;
        return;
      }
      if (!foto) return;
      partes.push(e.data);
      tem += e.data.byteLength;
      if (tem < foto.tam) return;
      if (tem === foto.tam) this.#recebeFoto?.(foto.id, new Blob(partes, { type: 'image/jpeg' }));
      foto = null;
      partes = [];
    };
  }

  // A saúde da conversa.
  #antes = { perdidos: 0, chegaram: 0, parado: 0 };
  async #confere(): Promise<void> {
    const pc = this.#pc;
    if (!pc || pc.connectionState !== 'connected') return;
    let cabe: number | null = null, perda = 0, volta = 0, chegaram = 0;
    (await pc.getStats()).forEach((r: RTCStats & Record<string, unknown>) => {
      if (r.type === 'candidate-pair' && r['nominated'] && r['state'] === 'succeeded') {
        cabe = (r['availableOutgoingBitrate'] as number | undefined) ?? cabe;
        volta = (r['currentRoundTripTime'] as number | undefined) ?? 0;
      } else if (r.type === 'remote-inbound-rtp') perda = Math.max(perda, (r['fractionLost'] as number | undefined) ?? 0);
      else if (r.type === 'inbound-rtp') chegaram += (r['packetsReceived'] as number | undefined) ?? 0;
    });
    if (chegaram > 0) this.chegou = true;
    // Ligada no papel, mas nada chega: em rede de celular isso acontece antes de o navegador perceber.
    this.#antes.parado = chegaram === this.#antes.chegaram && (this.outro.som || this.outro.camera) ? this.#antes.parado + 1 : 0;
    this.#antes.chegaram = chegaram;
    if (this.#antes.parado === 4) this.#pedeRefaz();
    const d = this.#escada.passo({ cabe, perda, volta });
    if (d !== this.degrau) {
      this.degrau = d;
      await this.#ajusta();
      this.#contaEstado();
    }
  }
  /** A tela do celular apagada corta a câmera. */
  #acende(): void {
    if (this.#fim || !('wakeLock' in navigator)) return;
    navigator.wakeLock.request('screen').then((t) => (this.#fim ? void t.release() : (this.#trava = t)), () => {});
  }
  #fechaPar(): void {
    const pc = this.#pc;
    this.#pc = null;
    this.#temPar = false;
    this.#gelo = [];
    this.dele = null;
    this.mostrado = null;
    if (pc) {
      pc.onconnectionstatechange = pc.onicecandidate = pc.ontrack = null;
      pc.close();
    }
  }
  #encerra(e: Estado): void {
    if (this.#fim) return;
    this.#fim = true;
    this.estado = e;
    clearTimeout(this.#volta);
    clearInterval(this.#mede);
    this.#corta.abort();
    for (const f of this.#solta) f();
    this.#fechaPar();
    this.meu?.getTracks().forEach((t) => t.stop());
    this.meu = null;
    this.#faixaMostra?.stop();
    this.#faixaMostra = null;
    this.mostrando = null;
    void this.#trava?.release().catch(() => {});
  }
  /** Sai desta tela. Não encerra a sala: isso é de quem atende, no servidor. */
  larga(): void {
    this.#encerra('acabou');
  }
}
