import { doOutro, naoEhDele, podeSerDele } from '../atendimento/ditas';
import { le, pede } from '../nucleo/api';
import { semAcento } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';
import type { Agora } from './frase';
import { achouMais, ditoEm, ficouDeFora, mesmoNome, type Ficou } from './ficou';

/** O que o servidor leu no texto salvo, com a lista inteira de marcas. `respondidas`: as alergias que alguém já disse que não são desta pessoa. */
interface Relido { citados: { nome: string; trecho: string }[]; alergias: string[]; respondidas: string[]; soltos: Solto[] }
/** O item de uma receita desta consulta cuja frase mudou. `era`: o que a receita leva. */
export interface Solto { receita: Id; situacao: 'rascunho' | 'assinada'; item: number; nome: string; era: string }
const pedacos = (t: string): string => semAcento(t).split(/[^a-z0-9]+/).filter(Boolean).join('-');

/**
 * O texto da consulta, lido para a receita. É o mesmo na margem, no Ctrl K, na tela Receitas e ao encerrar: o remédio
 * escrito que não virou item e a alergia escrita que a ficha não tem aparecem por qualquer porta. A tela lê na hora, e o
 * servidor lê de novo: ele conhece as marcas todas, e é ele quem segura a assinatura.
 */
export class DoTexto {
  texto = $state('');
  /** Enquanto não leu, ninguém diz que está tudo certo. */
  estado = $state<'lendo' | 'pronto' | 'falhou'>('pronto');
  #m = $state.raw<typeof import('../atendimento/le') | null>(null);
  #servidor = $state.raw<Relido | null>(null);
  #vez = 0;
  #lido = $derived(this.#m && this.texto.trim() ? this.#m.leRemedios(this.texto) : null);
  /** `onde` guarda o que ficou de fora. `consulta` é a evolução que o servidor relê, quando a receita é de uma. */
  constructor(readonly paciente: Id, readonly onde: Id, readonly consulta: Id | null = null) {}
  /** `salva` sobe o que ainda não subiu: o servidor só relê o que tem. */
  async le(busca: () => Promise<string> | string, salva?: () => Promise<unknown>): Promise<void> {
    const vez = ++this.#vez;
    this.estado = 'lendo';
    try {
      const [t, m] = await Promise.all([busca(), import('../atendimento/le')]);
      // Sem os nomes do catálogo, o que tem dose se lê do mesmo jeito.
      await m.prontos().catch(() => {});
      this.texto = t;
      this.#m = m;
      await this.rele(salva);
      if (vez === this.#vez) this.estado = 'pronto';
    } catch {
      if (vez === this.#vez) this.estado = 'falhou';
    }
  }
  /** Sem o servidor, fica a leitura da tela: o que ela não viu, a assinatura ainda segura. */
  async rele(salva?: () => Promise<unknown>): Promise<void> {
    if (!this.consulta || !this.texto.trim()) return void (this.#servidor = null);
    try {
      await salva?.();
      const { citados = [], alergias = [], respondidas = [], soltos = [] } = await le<Partial<Relido>>(`/atendimentos/${this.consulta}/relido`, { tentativas: 1 });
      for (const s of alergias) podeSerDele(this.paciente, s);
      this.#servidor = { citados, alergias, respondidas, soltos };
    } catch {
      this.#servidor = null;
    }
  }
  /** O que o texto manda tomar agora deste remédio. */
  agora = (nome: string): Agora | null => {
    const x = this.#lido?.itens.find((y) => mesmoNome(y.nome, nome));
    return x ? { nome: x.nome, como: x.como, trecho: x.trecho } : null;
  };
  get soltos(): Solto[] {
    return this.#servidor?.soltos ?? [];
  }
  ficou(nomes: string[]): Ficou[] {
    const l = this.#lido;
    if (!l) return [];
    const tudo = [...ficouDeFora(l, nomes, this.onde), ...achouMais(l, this.#servidor?.citados ?? [], nomes, this.onde)];
    // Dois remédios na mesma frase são uma pergunta: pôs um na receita, a frase continua ali pelo outro.
    return tudo.filter((x, n) => tudo.findIndex((y) => y.trecho === x.trecho) === n);
  }
  /** Este pedaço é do que o servidor pergunta antes de assinar? */
  citou(x: Ficou): boolean {
    return Boolean(this.#servidor?.citados.some((c) => mesmoNome(c.nome, x.nome) || ditoEm(x.trecho, c.nome)));
  }
  /** O aviso do servidor que já está aqui, pedaço por pedaço: quem resolveu cada um já respondeu. */
  cobre(a: { id: string }): boolean {
    const l = this.#servidor?.citados.map((c) => pedacos(c.nome));
    return Boolean(l) && a.id.startsWith('citado:') && a.id.slice(7).split(',').every((n) => l!.includes(n));
  }
  alergias(ficha: string[]): { tem: string[]; nega: boolean } {
    const a = this.#m && this.texto.trim() ? this.#m.alergiasDitas(this.texto, ficha) : { tem: [], nega: false };
    const { alergias: mais = [], respondidas = [] } = this.#servidor ?? {};
    const dele = (s: string): boolean => !doOutro(this.paciente, s) && !ficha.some((f) => pedacos(f) === pedacos(s));
    const tela = a.tem.filter((s) => dele(s) && !mais.some((m) => mesmoNome(m, s)) && !respondidas.some((r) => pedacos(r) === pedacos(s)));
    const tem = [...tela, ...mais.filter(dele)];
    return { tem, nega: a.nega && !tem.length };
  }
  /** "Não é da Nair": fica guardado na consulta, e a receita não pergunta de novo. */
  async naoEhDele(s: string): Promise<void> {
    if (this.consulta) await pede('POST', `/atendimentos/${this.consulta}/alergias-de-outro`, { substancia: s }, { repete: true });
    naoEhDele(this.paciente, s);
    await this.rele();
  }
}
