/** Câmera e microfone, com o motivo dito quando não vêm. */
export type Lente = 'user' | 'environment';

/** Celular com pouca memória ou poucos núcleos já começa menor: aquecer e travar é pior que menos nitidez. */
const fraco = (): boolean => (navigator.hardwareConcurrency || 8) <= 4 || ((navigator as { deviceMemory?: number }).deviceMemory ?? 8) <= 2;

/** A voz como ela é: limpar o ruído apaga justamente o que a fonoaudióloga precisa ouvir. */
export const som = (crua = false): MediaTrackConstraints => ({ echoCancellation: true, noiseSuppression: !crua, autoGainControl: !crua });
export const imagem = (lente: Lente): MediaTrackConstraints => ({
  facingMode: { ideal: lente },
  width: { ideal: fraco() ? 640 : 1280 },
  height: { ideal: fraco() ? 480 : 720 },
  frameRate: { ideal: 24, max: 30 },
});

export type Falta = 'nao_deixou' | 'ocupado' | 'nao_tem' | 'sem_https';
export function porque(e: unknown): Falta {
  const n = (e as DOMException | undefined)?.name;
  if (n === 'NotAllowedError' || n === 'SecurityError') return 'nao_deixou';
  if (n === 'NotReadableError' || n === 'AbortError') return 'ocupado';
  return 'nao_tem';
}

export interface Pego { fluxo: MediaStream; semCamera: Falta | null }
/** Tenta os dois. Sem câmera, a voz sozinha já serve; sem microfone, não há conversa. */
export async function pega(lente: Lente, crua = false): Promise<Pego> {
  const m = navigator.mediaDevices;
  if (!m?.getUserMedia) throw Object.assign(new Error('sem_https'), { falta: 'sem_https' });
  try {
    return { fluxo: await m.getUserMedia({ audio: som(crua), video: imagem(lente) }), semCamera: null };
  } catch (e) {
    try {
      return { fluxo: await m.getUserMedia({ audio: som(crua) }), semCamera: porque(e) };
    } catch (x) {
      throw Object.assign(new Error('sem_som'), { falta: porque(x) });
    }
  }
}
export const faltou = (e: unknown): Falta => (e as { falta?: Falta }).falta ?? porque(e);

export const varias = async (): Promise<boolean> => (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'videoinput').length > 1;

/** A outra câmera, com o mesmo microfone. O iPhone só abre uma por vez: solta a de agora antes. */
export async function vira(s: MediaStream, lente: Lente): Promise<MediaStream> {
  s.getVideoTracks().forEach((t) => t.stop());
  const nova = await navigator.mediaDevices.getUserMedia({ video: imagem(lente) });
  return new MediaStream([...s.getAudioTracks(), ...nova.getVideoTracks()]);
}

/** Uma foto nítida: a da câmera, quando o aparelho deixa; se não, o quadro do vídeo no tamanho em que ele nasceu. */
export async function fotografa(v: HTMLVideoElement, s: MediaStream): Promise<Blob> {
  const t = s.getVideoTracks()[0];
  const Captura = (window as { ImageCapture?: new (t: MediaStreamTrack) => { takePhoto: () => Promise<Blob> } }).ImageCapture;
  let img: ImageBitmap | HTMLVideoElement = v;
  if (t && Captura) {
    try {
      img = await createImageBitmap(await Promise.race([new Captura(t).takePhoto(), new Promise<never>((_, nao) => setTimeout(() => nao(new Error()), 4000))]));
    } catch {
      /* câmera que não tira foto durante o vídeo: vale o quadro */
    }
  }
  const [w, h] = img instanceof HTMLVideoElement ? [img.videoWidth, img.videoHeight] : [img.width, img.height];
  if (!w || !h) throw new Error('sem_imagem');
  const q = Math.min(1, 2400 / Math.max(w, h));
  const c = document.createElement('canvas');
  c.width = Math.round(w * q);
  c.height = Math.round(h * q);
  c.getContext('2d')!.drawImage(img, 0, 0, c.width, c.height);
  return new Promise((ok, nao) => c.toBlob((b) => (b ? ok(b) : nao(new Error('sem_imagem'))), 'image/jpeg', 0.92));
}

/** O nível do microfone, de 0 a 1, para a barra que prova que a voz sai. Devolve o que solta. */
export function nivel(s: MediaStream, diz: (n: number) => void): () => void {
  if (!s.getAudioTracks().length) return () => {};
  const x = new AudioContext();
  const a = x.createAnalyser();
  a.fftSize = 512;
  x.createMediaStreamSource(s).connect(a);
  const b = new Uint8Array(a.fftSize);
  const t = setInterval(() => {
    a.getByteTimeDomainData(b);
    diz(Math.min(1, Math.sqrt(b.reduce((v, y) => v + ((y - 128) / 128) ** 2, 0) / b.length) * 5));
  }, 100);
  return () => {
    clearInterval(t);
    void x.close();
  };
}
/** Três notas curtas, para a pessoa saber que vai ouvir. */
export function toca(): void {
  const x = new AudioContext();
  [440, 554, 659].forEach((f, i) => {
    const o = x.createOscillator(), g = x.createGain();
    const t = x.currentTime + i * 0.22;
    o.frequency.value = f;
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(0.25, t + 0.03);
    g.gain.exponentialRampToValueAtTime(0.001, t + 0.5);
    o.connect(g).connect(x.destination);
    o.start(t);
    o.stop(t + 0.55);
  });
  setTimeout(() => void x.close(), 1500);
}
