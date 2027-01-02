import { doOutro, naoEhDele, podeSerDele } from '../atendimento/ditas';
import { le, pede } from '../nucleo/api';
import { semAcento } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';
import type { Agora } from './frase';
import { deFora, deixaFora, ficouDeFora, mesmoNome, volta, type DeFora, type Ficou, type NaReceita, type Trechos } from './ficou';

/** O que o servidor leu no texto salvo, com a lista inteira de marcas. `respondidas`: as alergias que alguém já disse que não são desta pessoa. */
interface Relido { trocados: Trocado[]; alergias: string[]; respondidas: string[]; soltos: Solto[] }
/** O remédio do texto que não saiu em receita porque a pessoa tem alergia a ele: a Silvea propõe a linha, e quem escreve é a pessoa. */
export interface Trocado { nome: string; trecho: string; linha: string }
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
  #trechos = $state.raw<Trechos | null>(null);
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
    if (!this.consulta || !this.texto.trim()) return void (this.#servidor = this.#trechos = null);
    try {
      await salva?.();
      const pega = <T>(q: string): Promise<Partial<T>> => le<Partial<T>>(`/atendimentos/${this.consulta}/${q}`, { tentativas: 1 });
      const [r, t] = await Promise.all([pega<Relido>('relido'), pega<Trechos>('trechos').catch(() => null)]);
      const { trocados = [], alergias = [], respondidas = [], soltos = [] } = r;
      for (const s of alergias) podeSerDele(this.paciente, s);
      this.#servidor = { trocados, alergias, respondidas, soltos };
      this.#trechos = t?.faltam ? { fora: [], respondidos: [], ...t, faltam: t.faltam } : null;
    } catch {
      this.#servidor = this.#trechos = null;
    }
  }
  /** O que o texto manda tomar agora deste remédio. */
  agora = (nome: string): Agora | null => {
    const x = this.#lido?.itens.find((y) => mesmoNome(y.nome, nome));
    if (x) return { nome: x.nome, como: x.como, trecho: x.trecho };
    // Com duas leituras, o texto não deixou de mandar tomar: vale a frase inteira, e a pergunta está logo ao lado.
    const q = this.#lido?.naoLi.find((y) => y.itens.some((i) => mesmoNome(i.nome, nome)));
    return q ? { nome: q.nome, como: q.como, trecho: q.frase } : null;
  };
  get soltos(): Solto[] {
    return this.#servidor?.soltos ?? [];
  }
  /** O que saiu da receita por causa da alergia: não se pergunta, propõe-se a linha. */
  get trocados(): Trocado[] {
    return this.#servidor?.trocados ?? [];
  }
  /** O que o texto diz e a receita não, e espera a pessoa. Segura a assinatura. */
  ficou(receita: (string | NaReceita)[]): Ficou[] {
    return this.#lido ? ficouDeFora(this.#lido, this.#trechos, receita.map((x) => (typeof x === 'string' ? { nome: x } : x)), this.onde) : [];
  }
  /** O que só a leitura da tela diz, na hora: serve para saber o que saiu da receita junto com um item. */
  daqui(receita: NaReceita[]): Ficou[] {
    return this.#lido ? ficouDeFora(this.#lido, null, receita, this.onde) : [];
  }
  /** O que o texto diz e não é para tomar agora, com o motivo: a pessoa vê, e põe na receita se for. */
  fora(receita: NaReceita[], comAlergia = true): DeFora[] {
    const a = comAlergia ? this.trocados.map((t) => ({ trecho: t.trecho, diz: 'tem alergia na ficha', itens: [{ nome: t.nome, como: '', trecho: t.trecho }] })) : [];
    return [...a, ...deFora(this.#trechos?.fora ?? this.#lido?.fora ?? [], receita)];
  }
  /** "Não é para a receita": fica guardado na consulta, e nenhuma tela pergunta de novo enquanto o pedaço for o mesmo. */
  async naoVai(l: Ficou[]): Promise<void> {
    for (const x of l) deixaFora(this.onde, x);
    if (!this.consulta || !l.length) return;
    try {
      await pede('POST', `/atendimentos/${this.consulta}/trechos`, { trechos: l.slice(0, 40).map((x) => x.frase ?? x.trecho) }, { repete: true });
      await this.rele();
    } finally {
      // Quem guarda a resposta é a consulta: desfeita lá, a pergunta volta aqui.
      for (const x of l) volta(this.onde, x);
    }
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
