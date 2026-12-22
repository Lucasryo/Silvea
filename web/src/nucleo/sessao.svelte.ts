import type { Falta } from '../acesso/tipos';
import { AoVivo } from './aovivo';
import { le, pede, quandoPerderSessao } from './api';
import { parado } from './parado.svelte';
import { rota } from './rota.svelte';
import { partes } from './tempo';
import type { Clinica, Eu, Permissao } from './tipos';

/** Guarda do que ainda não subiu. Some ao sair: é dado de saúde. */
export const RASCUNHO = 'silvea.rascunho.';
function esqueceRascunhos(): void {
  for (const k of Object.keys(sessionStorage)) if (k.startsWith(RASCUNHO)) sessionStorage.removeItem(k);
}

class Sessao {
  clinica = $state<Clinica | null>(null);
  eu = $state<Eu | null>(null);
  /** Diferença entre o relógio do servidor e o deste computador. */
  #desvio = 0;
  agora = $state(Date.now());
  ligado = $state(true);
  #pode = $derived(new Set(this.eu?.permissoes ?? []));
  #modulos = $derived(new Set(this.eu?.modulos ?? []));

  fuso = $derived(this.clinica?.fuso ?? 'America/Sao_Paulo');
  hoje = $derived(partes(this.agora, this.fuso).dia);
  minuto = $derived(partes(this.agora, this.fuso).min);

  constructor() {
    setInterval(() => this.#anda(), 10_000);
  }
  #anda(): void {
    this.agora = Date.now() + this.#desvio;
  }
  acerta(doServidor: string): void {
    const d = Date.parse(doServidor) - Date.now();
    // Só corrige relógio errado de verdade, não a demora da rede.
    this.#desvio = Math.abs(d) > 5000 ? d : 0;
    this.#anda();
  }
  #como: Set<string> | null = null;
  pode(p: Permissao): boolean {
    return (this.#como ?? this.#pode).has(p);
  }
  /** Responde como se fosse outra pessoa, só enquanto `faz` roda: serve para mostrar o que ela veria. */
  como<T>(permissoes: string[], faz: () => T): T {
    this.#como = new Set(permissoes);
    try {
      return faz();
    } finally {
      this.#como = null;
    }
  }
  tem(modulo: string): boolean {
    return this.#modulos.has(modulo);
  }
  veste(c: Clinica): void {
    this.clinica = c;
    document.title = 'Silvea';
  }
  async abre(): Promise<void> {
    const eu = await le<Eu>('/eu');
    this.eu = eu;
    this.veste(eu.clinica);
  }
  /** Com segundo fator ligado, a senha certa ainda não abre: volta o que falta. */
  async entra(email: string, senha: string): Promise<Falta | null> {
    const falta = await pede<Falta | undefined>('POST', '/entrar', { email, senha }, { publica: true });
    if (falta) return falta;
    parado.entrou();
    await this.abre();
    return null;
  }
  async sai(): Promise<void> {
    await pede('POST', '/sair').catch(() => {});
    aoVivo.desliga();
    esqueceRascunhos();
    // Página nova: nada do que esteve aberto fica na memória.
    location.replace('/entrar');
  }
  perdeu(): void {
    if (location.pathname === '/entrar') return;
    aoVivo.desliga();
    this.eu = null;
    const volta = location.pathname + location.search;
    rota.vai(volta === '/' ? '/entrar' : `/entrar?volta=${encodeURIComponent(volta)}`, true);
  }
}
export const sessao = new Sessao();

export const aoVivo = new AoVivo({
  abre: () => new EventSource('/api/v1/ao-vivo'),
  confere: async () => {
    await le('/eu', { tentativas: 1 });
  },
  estado: (l) => (sessao.ligado = l),
});
quandoPerderSessao(() => sessao.perdeu());
document.addEventListener('visibilitychange', () => aoVivo.visivel(!document.hidden));
