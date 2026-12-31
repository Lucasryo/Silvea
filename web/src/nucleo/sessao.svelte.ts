import { naAba, noAparelho } from './caixa';
import type { Falta } from '../acesso/tipos';
import type { Jeito, Sistema } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import { pal } from '../areas/palavras.svelte';
import { AoVivo } from './aovivo';
import { le, pede, quandoChegar, quandoPedirSenha, quandoPerderSessao, terminaDeGravar } from './api';
import { avisos } from './avisos.svelte';
import { esvaziaTodas } from './fila';
import { parado } from './parado.svelte';
import { temTrabalho } from './pecaVelha';
import { rota } from './rota.svelte';
import { partes } from './tempo';
import type { Clinica, Eu, Permissao } from './tipos';

/** Guarda do que ainda não subiu. Some ao sair: é dado de saúde. */
export const RASCUNHO = 'silvea.rascunho.';
/** Quem está nesta clínica, neste navegador. A sessão é uma só para todas as abas: trocou numa, as outras largam o que mostram. */
const QUEM = 'silvea.quem';
function esqueceRascunhos(): void {
  naAba.chaves(RASCUNHO).forEach(naAba.tira);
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
    if (this.eu && this.eu.usuario.id !== eu.usuario.id) return this.#larga('/');
    if (noAparelho.le(QUEM) !== eu.usuario.id) noAparelho.poe(QUEM, eu.usuario.id);
    this.sistemas = sistemas;
    if (!eu.senha_provisoria) this.recebida = '';
    this.eu = eu;
    pal.bicho = this.sistema.id === 'veterinaria';
    pal.ato = this.sistema.ato;
    pal.sozinho = this.jeito === 'sozinho';
    pal.conselho = this.sistema.conselho ?? '';
    pal.receita = this.areas.some((a) => sistemas.SISTEMAS[a].receita);
    pal.cuidado = Boolean(this.sistema.cuidado) && !pal.receita;
    pal.apoio = (eu.areas ?? this.areas).includes('medica') ? 'Enfermagem' : 'Auxiliar';
    this.veste(eu.clinica);
  }
  /** O acesso desta pessoa mudou sem ela sair, como a dona que passou a atender: o menu e os botões mudam na hora. */
  async mudou(usuario: string | null | undefined): Promise<void> {
    if (usuario && usuario === this.eu?.usuario.id) await this.abre();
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
  #avisou = 0;
  /** Sai depois de subir o que ainda faltava. Sem internet, avisa, e só o segundo toque deixa o texto para trás. */
  async sai(mesmoAssim = false): Promise<void> {
    const subiu = await esvaziaTodas();
    if (!subiu && !mesmoAssim && Date.now() - this.#avisou > 15_000) {
      this.#avisou = Date.now();
      return avisos.mostra('O que você escreveu ainda não foi salvo. Confira a internet antes de sair.', () => void this.sai(true), 'Sair mesmo assim');
    }
    // Quem guarda do próprio jeito já ouve a página fechar.
    dispatchEvent(new Event('pagehide'));
    await terminaDeGravar();
    await pede('POST', '/sair').catch(() => {});
    aoVivo.desliga();
    esqueceRascunhos();
    noAparelho.tira(QUEM);
    // Página nova: nada do que esteve aberto fica na memória.
    location.replace('/entrar');
  }
  /** O acesso venceu com algo escrito na tela: ela se cobre e pede a senha de novo, sem levar nada embora. */
  venceu = $state(false);
  perdeu(): void {
    if (this.venceu) return;
    if (this.eu && location.pathname !== '/entrar' && !this.#indo && temTrabalho()) this.venceu = true;
    else this.#porta();
  }
  /** A senha de quem estava, na tela coberta. Com segundo fator ligado, volta o que falta. */
  async entraDeNovo(senha: string): Promise<Falta | null> {
    const falta = await pede<Falta | undefined>('POST', '/entrar', { email: this.eu!.usuario.email, senha }, { publica: true });
    if (falta) return falta;
    await this.voltou();
    return null;
  }
  async voltou(): Promise<void> {
    await this.abre();
    if (this.#indo) return;
    this.venceu = false;
    if (parado.travada) parado.solta();
    // O que não subiu enquanto o acesso estava vencido sobe agora.
    void esvaziaTodas();
  }
  #porta(): void {
    if (location.pathname === '/entrar' || this.#indo) return;
    const volta = location.pathname + location.search;
    const porta = volta === '/' ? '/entrar' : `/entrar?volta=${encodeURIComponent(volta)}`;
    if (this.eu) return this.#larga(porta);
    this.recebida = '';
    rota.vai(porta, true);
  }
  #indo = false;
  /** Página nova: quem entrar depois não encontra na memória o que a pessoa de antes tinha aberto. */
  #larga(para: string): void {
    this.#indo = true;
    aoVivo.desliga();
    this.recebida = '';
    this.eu = null;
    // A tela sai antes, com o texto já na cópia desta aba. Só então a página troca, sem pergunta do navegador.
    setTimeout(() => location.replace(para));
  }
  /** Outra aba saiu, ou entrou com outra pessoa. */
  outraAba(quem: string | null): void {
    if (!this.eu || quem === this.eu.usuario.id) return;
    if (quem) this.#larga('/');
    else this.#porta();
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
addEventListener('storage', (e) => e.key === QUEM && sessao.outraAba(e.newValue));
// Saiu e tocou em voltar: há navegador que devolve a página como estava, com a ficha aberta na tela.
addEventListener('pageshow', (e) => e.persisted && sessao.outraAba(noAparelho.le(QUEM)));
document.addEventListener('visibilitychange', () => aoVivo.visivel(!document.hidden));
addEventListener('online', () => aoVivo.acorda());
// O roteador voltou e o aparelho nem soube que ele caiu: quem conta é o primeiro pedido que dá certo.
quandoChegar(() => aoVivo.chegou());
