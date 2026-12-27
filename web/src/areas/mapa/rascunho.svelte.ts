import { pede } from '../../nucleo/api';
import { uuid7 } from '../../nucleo/id';
import type { Id } from '../../nucleo/tipos';
import { leNumero } from '../numero';
import { pendentes } from '../pendente.svelte';
import type { Aplicacao, Ponto } from '../tipos';
import { somas } from './regra';

type Mao = { produto: string; lote: string; validade: string; quantidade: string; unidade: 'U' | 'ml' };
const LIMPA: Mao = { produto: '', lote: '', validade: '', quantidade: '', unidade: 'U' };

/** O mapa de hoje antes de guardar. Mora fora da janela: fechar, trocar de parte ou voltar depois encontra os pontos no lugar. */
export class RascunhoDoMapa {
  readonly paciente: Id;
  readonly atendimento: Id | null;
  #id = uuid7();
  desenho = $state<'rosto' | 'corpo'>('rosto');
  pontos = $state.raw<Ponto[]>([]);
  limites = $state<Record<string, string>>({});
  mao = $state<Mao>({ ...LIMPA });
  /** O que veio da vez passada já entrou: não passa por cima do que se mudou depois. */
  veio = false;

  constructor(paciente: Id, atendimento: Id | null) {
    this.paciente = paciente;
    this.atendimento = atendimento;
  }
  get mexido(): boolean {
    return this.pontos.length > 0 || Boolean(this.mao.produto.trim() && (this.mao.lote.trim() || this.mao.quantidade.trim()));
  }
  /** Diz à consulta se há mapa por guardar. */
  avisa(): void {
    if (!this.atendimento) return;
    if (!this.mexido) return pendentes.tira(this.atendimento, 'mapa');
    pendentes.poe(this.atendimento, {
      id: 'mapa', nome: 'Mapa de aplicação', parte: 'mapa',
      falta: this.pontos.length ? '' : 'Falta tocar no desenho onde aplicou.',
      guarda: () => this.guarda(), larga: () => this.limpa(),
    });
  }
  limpa(): void {
    this.#id = uuid7();
    this.pontos = [];
    Object.assign(this.mao, LIMPA);
    this.avisa();
  }
  async guarda(): Promise<Aplicacao> {
    const limites = somas(this.pontos).flatMap((s) => { const m = leNumero(this.limites[s.produto.toLowerCase()] ?? ''); return m ? [{ produto: s.produto, maximo: m, unidade: s.unidade }] : []; });
    const a = await pede<Aplicacao>('POST', `/pacientes/${this.paciente}/aplicacoes`, { id: this.#id, desenho: this.desenho, pontos: this.pontos, limites, atendimento_id: this.atendimento }, { repete: true });
    this.limpa();
    return a;
  }
}
const meio = new Map<string, RascunhoDoMapa>();
export function rascunhoDoMapa(paciente: Id, atendimento: Id | null): RascunhoDoMapa {
  const k = `${paciente}/${atendimento ?? ''}`;
  let r = meio.get(k);
  if (!r) meio.set(k, (r = new RascunhoDoMapa(paciente, atendimento)));
  return r;
}
