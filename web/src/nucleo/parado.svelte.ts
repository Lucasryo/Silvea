import { noAparelho } from './caixa';
import type { Ajuste } from '../gestao/tipos';
import { le } from './api';
import { avisos } from './avisos.svelte';
import { lembra, passou, type Lembranca } from './parado';
import type { Id } from './tipos';

const MEXEU = 'silvea.mexeu';
const TRAVA = 'silvea.travada';
const SINAIS = ['pointerdown', 'pointermove', 'keydown', 'wheel', 'touchstart'] as const;
const AVISO = 30_000;

/**
 * O computador parado se cobre sozinho. O tempo vale para todas as abas: mexer numa mantém as outras, travar uma trava todas.
 * Só liga quando o servidor diz que o ajuste vale (`cumpre`), porque é ele que confere o PIN na volta.
 */
class Parado {
  travada = $state(false);
  /** Minutos. Zero é sem trava. */
  limite = $state(0);
  /** Os ajustes que o sistema cumpre: a busca só leva a estes. */
  valem = $state.raw(new Set<string>());
  #eu: Id | null = null;
  #ultimo = 0;
  #gravou = 0;
  #avisou = false;
  #daSenha = false;
  #presos = new Set<symbol>();

  /** Antes de desenhar qualquer coisa: se a aba voltou travada, ou velha demais, nada da clínica aparece. */
  async liga(eu: Id): Promise<void> {
    if (this.#eu === eu) return;
    this.#eu = eu;
    // Navegador que não guarda esquece a trava ao recarregar: sem a senha agora há pouco, a tela começa travada.
    this.travada = noAparelho.le(TRAVA) === eu || (!this.#daSenha && !noAparelho.dura());
    this.#ultimo = this.#lembrado() ?? Date.now();
    await this.le();
    if (!this.limite) this.travada = false;
    else this.#confere();
  }
  /** Quem acabou de entrar com a senha não começa travado pelo que outra vez deixou. As outras abas seguem travadas. */
  entrou(): void {
    this.#eu = null;
    this.#daSenha = true;
    this.travada = false;
    noAparelho.tira(TRAVA);
    noAparelho.tira(MEXEU);
  }
  async le(): Promise<void> {
    try {
      const l = (await le<{ itens: Ajuste[] }>('/ajustes')).itens.filter((x) => x.cumpre);
      this.valem = new Set(l.map((x) => x.chave));
      const a = l.find((x) => x.chave === 'parado_min');
      this.limite = a ? Number(a.valor) : 0;
    } catch {
      /* sem resposta vale o que já se sabia */
    }
  }
  #lembrado(): number | null {
    return lembra(noAparelho.le(MEXEU), this.#eu);
  }
  /** Gravar a consulta, por exemplo, é estar aqui sem tocar em nada. Devolve o que solta. */
  segura(): () => void {
    const s = Symbol();
    this.#presos.add(s);
    return () => {
      this.#presos.delete(s);
      this.#mexeu();
    };
  }
  #mexeu(): void {
    if (this.travada || !this.#eu) return;
    // Acordou de um sono longo: o toque que acorda não vale como presença.
    if (this.#vencido()) return this.trava();
    this.#ultimo = Date.now();
    this.#avisou = false;
    if (this.#ultimo - this.#gravou < 3000) return;
    this.#gravou = this.#ultimo;
    noAparelho.poe(MEXEU, `${this.#eu} ${this.#ultimo}` satisfies Lembranca);
  }
  #vencido = (antes = 0): boolean => !this.#presos.size && passou(Math.max(this.#ultimo, this.#lembrado() ?? 0), Date.now() + antes, this.limite);
  #confere(): void {
    if (this.travada || !this.limite) return;
    if (this.#vencido()) return this.trava();
    if (!this.#avisou && !avisos.atual && !document.hidden && this.#vencido(AVISO)) {
      this.#avisou = true;
      avisos.mostra('A tela vai travar em 30 segundos.', () => this.#mexeu(), 'Continuar');
    }
  }
  trava(): void {
    if (!this.#eu || !this.limite) return;
    noAparelho.poe(TRAVA, this.#eu);
    this.travada = true;
  }
  solta(): void {
    noAparelho.poe(TRAVA, `livre ${this.#eu}`);
    this.#ultimo = Date.now();
    this.#gravou = 0;
    this.travada = false;
    this.#mexeu();
    void this.le();
  }
  /** Os ouvidos. Devolve o que desliga. */
  vigia(): () => void {
    const mexeu = (): void => this.#mexeu();
    const confere = (): void => this.#confere();
    const outra = (e: StorageEvent): void => {
      if (e.key !== TRAVA) return;
      if (e.newValue === this.#eu && this.limite) this.travada = true;
      else if (e.newValue === `livre ${this.#eu}` && this.travada) {
        this.#ultimo = Date.now();
        this.travada = false;
      }
    };
    for (const s of SINAIS) addEventListener(s, mexeu, { capture: true, passive: true });
    document.addEventListener('visibilitychange', confere);
    addEventListener('storage', outra);
    const t = setInterval(confere, 5000);
    return () => {
      for (const s of SINAIS) removeEventListener(s, mexeu, { capture: true });
      document.removeEventListener('visibilitychange', confere);
      removeEventListener('storage', outra);
      clearInterval(t);
    };
  }
}
export const parado = new Parado();
