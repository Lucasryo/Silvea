import type { Falta } from '../acesso/tipos';
import type { Jeito, Sistema } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import { pal } from '../areas/palavras.svelte';
import { AoVivo } from './aovivo';
import { le, pede, quandoPedirSenha, quandoPerderSessao } from './api';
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
  /** As profissões que esta pessoa vê: quem atende, a própria; os outros, todas as da clínica, a principal primeiro. */
  get areas(): AreaId[] {
    const e = this.eu;
    // Servidor de antes desta versão não diz a área.
    const a = e?.area ?? (e?.modulos.includes('veterinaria') ? 'veterinaria' : 'medica');
    return e?.usuario.profissional_id || !e?.areas?.length ? [a] : e.areas;
  }
  get jeito(): Jeito {
    return this.eu?.jeito ?? 'equipe';
  }
  /** O pedaço que diz o que cada profissão tem. Vem junto com a sessão, e a tela de entrar não o carrega. */
  sistemas = $state.raw<typeof import('../areas/sistemas') | null>(null);
  /** O sistema desta sessão: menu, consulta e palavras da profissão. */
  get sistema(): Sistema {
    return this.sistemas!.SISTEMAS[this.areas[0]!];
  }
  veste(c: Clinica): void {
    this.clinica = c;
    document.title = 'Silvea';
  }
  /** A senha com que se acabou de entrar, só enquanto falta trocar a que outra pessoa deu. */
  recebida = '';
  async abre(): Promise<void> {
    const [eu, sistemas] = await Promise.all([le<Eu>('/eu'), this.sistemas ?? import('../areas/sistemas')]);
    this.sistemas = sistemas;
    if (!eu.senha_provisoria) this.recebida = '';
    this.eu = eu;
    pal.bicho = this.sistema.id === 'veterinaria';
    pal.ato = this.sistema.ato;
    pal.sozinho = this.jeito === 'sozinho';
    pal.conselho = this.sistema.conselho ?? '';
    pal.receita = this.areas.some((a) => sistemas.SISTEMAS[a].receita);
    pal.apoio = (eu.areas ?? this.areas).includes('medica') ? 'Enfermagem' : 'Auxiliar';
    this.veste(eu.clinica);
  }
  /** Com segundo fator ligado, a senha certa ainda não abre: volta o que falta. */
  async entra(email: string, senha: string): Promise<Falta | null> {
    const falta = await pede<Falta | undefined>('POST', '/entrar', { email, senha }, { publica: true });
    this.recebida = senha;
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
    this.recebida = '';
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
quandoPedirSenha(() => {
  if (sessao.eu) sessao.eu = { ...sessao.eu, senha_provisoria: true };
});
document.addEventListener('visibilitychange', () => aoVivo.visivel(!document.hidden));
