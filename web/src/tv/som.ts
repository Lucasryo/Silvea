/** Dois toques de sino e o nome falado, se este aparelho souber falar português. Só depois de alguém ligar o som. */
let ctx: AudioContext | null = null;
export function ligaSom(): void {
  ctx ??= new AudioContext();
  void ctx.resume();
}
function nota(freq: number, em: number): void {
  if (!ctx) return;
  const [o, g] = [ctx.createOscillator(), ctx.createGain()];
  const t = ctx.currentTime + em;
  o.type = 'sine';
  o.frequency.value = freq;
  g.gain.setValueAtTime(0, t);
  g.gain.linearRampToValueAtTime(0.32, t + 0.02);
  g.gain.exponentialRampToValueAtTime(0.0008, t + 1.5);
  o.connect(g).connect(ctx.destination);
  o.start(t);
  o.stop(t + 1.6);
}
/** "Nair C." falado é "Nair C": a inicial ajuda quem tem xará na sala. */
export const falado = (nome: string, sala: string | null, quem: string): string => `${nome.replace(/\.$/, '')}. ${sala ?? `Com ${quem}`}.`;
export function toca(texto: string): void {
  if (!ctx) return;
  nota(659.25, 0);
  nota(523.25, 0.42);
  const fala = globalThis.speechSynthesis;
  const voz = fala?.getVoices().find((v) => v.lang.toLowerCase().replace('_', '-').startsWith('pt'));
  if (!voz) return;
  const u = new SpeechSynthesisUtterance(texto);
  u.voice = voz;
  u.lang = voz.lang;
  u.rate = 0.92;
  setTimeout(() => fala.speak(u), 1300);
}
