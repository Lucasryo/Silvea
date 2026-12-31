import { untrack } from 'svelte';
import { vigia } from '../dinheiro/fonte.svelte';
import { le } from '../nucleo/api';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import { partes, somaDias } from '../nucleo/tempo';
import type { AgendaResposta, Compromisso, Id } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import { livres } from './grade';
import { quemCabe, type Cabe } from './vaga';
import { faixaNoDia } from './visao.svelte';
import type { Aberta } from './vagas.svelte';

/**
 * O dia da vaga e as cinco semanas seguintes, lidos uma vez: quem vem mais tarde pode adiantar. Depois, cada aviso troca
 * só o horário que mudou. Numa clínica grande, esta leitura passa de 1 MB.
 */
export class Perto {
  /** Já respondeu, ou já falhou: a lista de espera aparece mesmo sem a agenda. */
  leu = $state(false);
  #veio = $state.raw<Pick<AgendaResposta, 'compromissos' | 'bloqueios'>>({ compromissos: [], bloqueios: [] });
  /** O que mudou desde a última leitura. */
  #novos = $state.raw<ReadonlyMap<Id, Compromisso>>(new Map());
  /** O que mudou desde o último pedido: é o que continua valendo quando a resposta dele chega. */
  #noCaminho = new Map<Id, Compromisso>();
  #etiqueta = '';
  #vez = 0;
  #falhou = false;
  readonly #de: string;
  readonly #ate: string;
  constructor(inicio: string) {
    this.#de = partes(inicio, sessao.fuso).dia;
    this.#ate = somaDias(this.#de, 35);
  }
  readonly compromissos = $derived.by(() => {
    const m = new Map(this.#veio.compromissos.map((c) => [c.id, c]));
    for (const c of this.#novos.values()) if ((m.get(c.id)?.versao ?? 0) < c.versao) m.set(c.id, c);
    // O aviso é da clínica inteira: o que foi para depois das cinco semanas fica de fora, como na leitura.
    return [...m.values()].filter((c) => !this.#novos.has(c.id) || partes(c.inicio, sessao.fuso).dia <= this.#ate);
  });
  get bloqueios(): AgendaResposta['bloqueios'] {
    return this.#veio.bloqueios;
  }
  /** Devolve como parar de ouvir. */
  liga(): () => void {
    const para = [
      aoVivo.ouve('compromisso', (d) => {
        const c = d as Compromisso;
        this.#noCaminho.set(c.id, c);
        this.#novos = new Map(this.#novos).set(c.id, c);
        if (this.#falhou) void this.#busca();
      }),
      // O fio que caiu e voltou, o horário fechado, a marcação desfeita.
      vigia([], () => void this.#busca()),
    ];
    void this.#busca();
    return () => {
      this.#vez++;
      para.forEach((f) => f());
    };
  }
  async #busca(): Promise<void> {
    const vez = ++this.#vez;
    const etiqueta = { v: this.#etiqueta };
    const noCaminho = (this.#noCaminho = new Map<Id, Compromisso>());
    this.#falhou = false;
    try {
      const r = await le<AgendaResposta | undefined>(`/agenda?de=${this.#de}&ate=${this.#ate}`, { etiqueta });
      if (vez !== this.#vez) return;
      this.#etiqueta = etiqueta.v;
      if (r) this.#veio = r;
      this.#novos = new Map(noCaminho);
    } catch {
      if (vez !== this.#vez) return;
      this.#falhou = true;
    }
    this.leu = true;
  }
}

/** Quem pode ficar com a vaga. */
export function quemServe(v: Aberta, perto: Perto): Cabe[] {
  const { dia, min } = partes(v.inicio, sessao.fuso);
  // O horário ao lado também pode estar livre: quem precisa de mais tempo do que quem saiu ainda cabe.
  const ocupa = [
    ...perto.compromissos.filter((c) => c.situacao !== 'cancelado' && c.situacao !== 'faltou' && (c.profissional_id === v.profissional_id || (v.sala_id && c.sala_id === v.sala_id))),
    ...perto.bloqueios.filter((b) => (!b.profissional_id && !b.sala_id) || b.profissional_id === v.profissional_id || (v.sala_id && b.sala_id === v.sala_id)),
  ].flatMap((x) => faixaNoDia(x.inicio, x.fim, dia, sessao.fuso) ?? []);
  const pedaco = livres(agenda.abertas(v.profissional_id, dia), ocupa).find((f) => f.de <= min && f.ate > min);
  // O relógio anda a cada dez segundos: a conta é a da hora em que algo mudou.
  return quemCabe({ ...v, de: v.de.compromisso_id, ...(pedaco && { livre_min: pedaco.ate - min }) }, agenda.espera, perto.compromissos, agenda.prof(v.profissional_id), sessao.hoje, sessao.fuso, untrack(() => sessao.agora));
}
