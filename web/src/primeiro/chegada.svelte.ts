import { le, pede } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Id } from '../nucleo/tipos';
import type { Respostas } from './respostas';

/** O que já aconteceu na clínica, em sim, não e quantos. Nada aqui se marca à mão. */
export interface Fatos {
  marcou: boolean; encerradas: number; receitou: boolean; papel_completo: boolean; /** O convênio da primeira guia que espera, enquanto a clínica não tratou de nenhuma. */ guia_de: Id | null; /** Há quantos dias a guia mais antiga espera. */ guia_ha?: number | null; recebeu_hoje: boolean; fechou: boolean;
  acabou_o_dia: boolean; equipe: number; dois_passos: boolean; pix_do_banco: boolean; marca_online: boolean;
}
export interface Marco { dia: number; pacientes: number; horarios: number; consultas: number; papeis: number; recebido: number | null }
export interface Chegada extends Respostas { respondido: boolean; versao: number; /** Quantas pessoas o plano aceita. Nulo é sem limite. */ cabem: number | null; /** Nulo enquanto falta o primeiro pagamento. */ dia: number | null; fatos: Fatos | null; marco: Marco | null; vistos: string[] }

/** Os primeiros dias da clínica, lidos uma vez e guardados enquanto a aba vive. `v` é nulo quando acabaram. */
class Comeco {
  v = $state.raw<Chegada | null>(null);
  /** Quem paga a consulta, que continua valendo depois dos primeiros dias. */
  recebe = $state<Respostas['recebe']>(null);
  /** Já se sabe: sem isto, a tela não decide o que mostrar. */
  veio = $state(false);
  /** A clínica já marcou ou atendeu alguém. Nulo enquanto o servidor não disse. */
  comecou = $state<boolean | null>(null);
  #de: Id | null = null;
  #indo: Promise<void> | null = null;
  andou = (de: Id): boolean => this.#de === de && this.comecou === true;
  olha(de: Id): Promise<void> {
    if (this.#de !== de) {
      this.veio = false;
      this.comecou = null;
    }
    this.#de = de;
    return (this.#indo ??= le<(Chegada | { recebe: Respostas['recebe']; acabou: true }) & { comecou: boolean }>('/primeiros-passos').then((v) => {
      this.v = 'acabou' in v ? null : v;
      this.recebe = v.recebe;
      this.comecou = v.comecou;
      this.veio = true;
    }, () => void (this.veio = true)).finally(() => (this.#indo = null)));
  }
  async responde(r: Respostas): Promise<void> {
    await pede('PUT', '/primeiros-passos', { com: r.com, recebe: r.recebe, vem: r.vem });
    this.recebe = r.recebe;
    if (this.v) this.v = { ...this.v, ...r, respondido: true };
    // O menu e as palavras seguem a resposta: só ela, ou com mais gente.
    if ((r.com === 'sozinho') !== (sessao.jeito === 'sozinho')) await sessao.abre();
  }
  /** Some já. Se o servidor não guardar, volta na próxima visita, e nada se perde. */
  vi(dica: string): void {
    if (!this.v || this.v.vistos.includes(dica)) return;
    this.v = { ...this.v, vistos: [...this.v.vistos, dica] };
    void pede('POST', '/primeiros-passos/visto', { dica }, { repete: true }).catch(() => {});
  }
}
export const comeco = new Comeco();
