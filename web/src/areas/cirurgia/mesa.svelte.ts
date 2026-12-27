import { vigia } from '../../dinheiro/fonte.svelte';
import { ehErro, le, pede, recado, semConexao } from '../../nucleo/api';
import { avisos } from '../../nucleo/avisos.svelte';
import { espera } from '../../nucleo/espera';
import { copia } from '../../nucleo/guarda';
import { uuid7 } from '../../nucleo/id';
import { sessao } from '../../nucleo/sessao.svelte';
import type { Id } from '../../nucleo/tipos';
import { Caderno, type Anotado } from './caderno.svelte';
import type { Checagem, Cirurgia, Parada, Ponto } from './regra';

/** Uma cirurgia aberta: o que veio do servidor, o que ainda está subindo e o relógio de segundo em segundo. */
export class Mesa {
  c = $state.raw<Cirurgia | null>(null);
  /** Só o que impede de ler a ficha. Ação que não deu certo sai no recado da tela, perto de quem tocou. */
  erro = $state('');
  indo = $state(false);
  agora = $state(sessao.agora);
  /** Marcas do roteiro que ainda não subiram: item e como ele deve ficar. Ficam nesta aba, como as anotações, até o servidor confirmar. */
  #marcas = $state.raw<Record<string, boolean>>({});
  readonly id: Id;
  caderno!: Caderno;
  #solta: (() => void)[] = [];
  #t: ReturnType<typeof setTimeout> | undefined;
  #guarda;
  #falhas = 0;
  #subindo = false;
  constructor(id: Id, aoMudar: () => void) {
    this.id = id;
    this.caderno = new Caderno(id, (p) => {
      if (this.c?.linha) this.c = { ...this.c, linha: [...this.c.linha.filter((x) => x.id !== p.id), p] };
      aoMudar();
    });
    this.#guarda = copia<Record<string, boolean>>(`cirurgia.${id}.marcas`, () => 0);
    this.#marcas = this.#guarda.le() ?? {};
    addEventListener('online', this.#acorda);
    const relogio = setInterval(() => this.#anda(), 1000);
    this.#solta = [() => clearInterval(relogio), () => clearTimeout(this.#t), () => this.caderno.encerra(), () => removeEventListener('online', this.#acorda), vigia(['cirurgia'], () => void this.busca())];
    void this.busca();
  }
  #anda(): void {
    // A sessão acerta o relógio pelo do servidor, mas só anda de dez em dez segundos.
    const d = sessao.agora - Date.now();
    this.agora = Date.now() + (Math.abs(d) > 15_000 ? d : 0);
  }
  readonly linha = $derived.by<Ponto[]>(() => {
    const la = this.c?.linha ?? [], ja = new Set(la.map((p) => p.id));
    return [...la, ...this.caderno.pontos.filter((p) => !ja.has(p.id))].sort((a, b) => a.quando.localeCompare(b.quando));
  });
  readonly checagem = $derived.by<Checagem>(() => {
    const s = this.c?.checagem ?? { antes: [], pausa: [], fim: [] };
    const de = (q: Parada): string[] => [...new Set([...s[q], ...Object.keys(this.#marcas).filter((k) => k.startsWith(`${q}.`)).map((k) => k.slice(q.length + 1))])].filter((i) => this.#marcas[`${q}.${i}`] ?? true);
    return { antes: de('antes'), pausa: de('pausa'), fim: de('fim') };
  });
  readonly presas = $derived(this.caderno.presos.length + Object.keys(this.#marcas).length);
  readonly semRede = $derived(this.caderno.semRede && this.presas > 0);
  busca = async (): Promise<void> => {
    try {
      this.c = await le<Cirurgia>(`/cirurgias/${this.id}`);
      this.erro = '';
      if (Object.keys(this.#marcas).length) void this.#sobe();
    } catch (e) {
      // Com a ficha já na tela, falta de rede não apaga nada: quem avisa é a linha do que está guardado.
      if (!this.c || !semConexao(e)) this.erro = recado(e);
    }
  };
  /** Muda a ficha. Se outra pessoa mudou antes, lê de novo e repete: cada campo é de quem mexe nele. */
  async muda(corpo: Record<string, unknown>): Promise<boolean> {
    this.indo = true;
    try {
      try {
        this.c = await pede<Cirurgia>('PATCH', `/cirurgias/${this.id}`, { versao: this.c!.versao, ...corpo }, { repete: true });
      } catch (e) {
        if (!ehErro(e, 'versao_antiga')) throw e;
        this.c = await le<Cirurgia>(`/cirurgias/${this.id}`);
        this.c = await pede<Cirurgia>('PATCH', `/cirurgias/${this.id}`, { versao: this.c.versao, ...corpo });
      }
      return true;
    } catch (e) {
      avisos.ruim(recado(e));
      return false;
    } finally {
      this.indo = false;
    }
  }
  marca(q: Parada, item: string): void {
    this.#poe({ ...this.#marcas, [`${q}.${item}`]: !this.checagem[q].includes(item) });
    void this.#sobe();
  }
  #poe(m: Record<string, boolean>): void {
    this.#marcas = m;
    if (Object.keys(m).length) this.#guarda.poe(m);
    else this.#guarda.tira();
  }
  readonly #acorda = (): void => {
    this.#falhas = 0;
    // Sem a ficha na tela ainda não se sabe a versão: lê primeiro, e as marcas sobem em seguida.
    if (this.c) void this.#sobe();
    else void this.busca();
  };
  /** O peso entra na ficha do animal, com a hora, e só então o item do roteiro se marca. */
  async pesa(kg: number, conferido: boolean): Promise<void> {
    await pede('POST', `/pacientes/${this.c!.paciente.id}/avaliacoes`, { id: this.#pesagem, ficha: 'sinais_animal', valores: { peso: kg }, nota: null, atendimento_id: this.c!.atendimento_id, ...(conferido && { conferido }) }, { repete: true });
    this.#pesagem = uuid7();
    await this.busca();
    if (!this.checagem.antes.includes('peso')) this.marca('antes', 'peso');
  }
  #pesagem = uuid7();
  async #sobe(): Promise<void> {
    clearTimeout(this.#t);
    if (this.#subindo || !this.c) return;
    this.#subindo = true;
    try {
      for (let vez = 0; Object.keys(this.#marcas).length && vez < 8; vez++) {
        const leva = this.#marcas;
        try {
          this.c = await pede<Cirurgia>('PATCH', `/cirurgias/${this.id}`, { versao: this.c!.versao, checagem: this.checagem }, { repete: true, tentativas: 1 });
        } catch (e) {
          if (ehErro(e, 'falta_o_peso')) {
            const { 'antes.peso': _, ...resto } = this.#marcas;
            this.#poe(resto);
            avisos.ruim(recado(e));
            continue;
          }
          if (!ehErro(e, 'versao_antiga')) throw e;
          this.c = await le<Cirurgia>(`/cirurgias/${this.id}`);
          continue;
        }
        this.#falhas = 0;
        this.#poe(Object.fromEntries(Object.entries(this.#marcas).filter(([k, v]) => leva[k] !== v)));
      }
    } catch (e) {
      if (semConexao(e) || ehErro(e, 'cheio')) {
        this.caderno.semRede = true;
        this.#t = setTimeout(() => void this.#sobe(), espera(this.#falhas++, 1500, 20_000));
      } else {
        this.#poe({});
        avisos.ruim(recado(e));
      }
    } finally {
      this.#subindo = false;
    }
  }
  anota(p: Anotado): void {
    this.caderno.anota(p, this.agora);
    navigator.vibrate?.(20);
  }
  async tira(p: Ponto): Promise<void> {
    if (p.preso && this.caderno.tira(p.id)) return;
    try {
      await pede('DELETE', `/cirurgias/${this.id}/linha/${p.id}`);
      if (this.c) this.c = { ...this.c, linha: (this.c.linha ?? []).filter((x) => x.id !== p.id) };
      avisos.mostra('Anotação tirada');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  fecha(): void {
    this.#solta.forEach((f) => f());
  }
}
