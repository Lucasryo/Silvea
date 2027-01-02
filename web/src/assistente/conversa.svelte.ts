import { pal } from '../areas/palavras.svelte';
import { agenda } from '../agenda/estado.svelte';
import { passos } from '../desfazer/passos.svelte';
import type { Caso } from '../faz/caso.svelte';
import type { Ajuste, Contexto, Faz, Passo } from '../faz/entende';
import type { Aberto, Mundo } from '../faz/mundo';
import type { Mensagem } from '../gestao/tipos';
import { casa, pareceP } from '../menu/frase';
import { le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import { doSistema, TELAS } from '../nucleo/telas';
import { hora, partes, somaDias } from '../nucleo/tempo';
import { plural, primeiro } from '../nucleo/texto';
import type { Compromisso, Dia, Id, Instante, Lista, PacienteCurto } from '../nucleo/tipos';
import type { Quem } from '../pergunta/quem';
import type { Resposta } from '../pergunta/responde';
import { falta, pedeFim, type Fim } from '../painel/fim';
import { prontos, type Atalho } from './atalhos';
import { jeito } from './jeito.svelte';
import { sozinho, tituloDe } from './regra';
import type { Segue } from './seguimento';

type Motor = typeof import('./motor');
type Sabe = typeof import('../pergunta/sabe');
type Regras = typeof import('../faz/regras');

export interface Linha { n: string; v: string }
export interface DoLote { id: Id; quem: { id: Id; nome: string }; hora: string; texto: string; /** Mudar de dia: o horário de agora e para onde ele vai. */ muda?: { c: Compromisso; inicio: string } }
/** O que fica guardado de cada fala. O servidor não olha dentro: quem escreve e lê é esta tela. */
export type Conteudo =
  | { t: 'fala'; texto: string }
  | { t: 'diz'; texto: string; sugere?: string[]; tela?: { raiz: string; nome: string }; /** Abre Fechar o dia. */ fecha?: true }
  | { t: 'resposta'; pergunta: string; frase: string; sub: string; linhas: { nome: string; sub: string; valor?: string }[]; mais: number; fonte: string; quem?: { id: Id; nome: string } }
  | { t: 'pedido'; faz: Faz; titulo: string; frase: string; campos: Linha[]; fim: 'aberto' | 'feito' | 'levado' | 'deixado'; diz: string; horario?: Id; conta?: Id; passo?: Id; quem?: { id: Id; nome: string }; ia?: true }
  | { t: 'lote'; dia: Dia; nomes: string[]; fim: 'aberto' | 'feito' | 'deixado'; prontas: number; /** O dia para onde todos vão. Sem ele, o lote é de mensagem. */ muda?: Dia; /** Quem não coube e fica onde está. */ nao?: string[] }
  /** O cartão desceu para junto da frase que o mudou: aqui não resta nada para ler. */
  | { t: 'mudou' };

export class Fala {
  /** Nulo é a Silvea lendo. */
  c = $state.raw<Conteudo | null>(null);
  /** Vivo só enquanto a página está aberta: é o cartão em que se mexe. */
  caso = $state.raw<Caso | null>(null);
  resposta = $state.raw<Resposta | null>(null);
  lote = $state.raw<DoLote[] | null>(null);
  tira = $state.raw<Id[]>([]);
  indo = $state(false);
  erro = $state('');
  /** Veio de um toque num atalho, e não de uma frase escrita agora: o cartão espera outro toque. */
  espera = false;
  /** Nasceu agora, à vista de quem pediu: só estas se movem. Conversa antiga abre parada. */
  fresca = false;
  /** O que a Silvea está fazendo neste instante, de verdade. */
  etapa = $state('');
  constructor(readonly id: Id, readonly quem: 'pessoa' | 'silvea', readonly em: Instante, c: Conteudo | null = null) {
    this.c = c;
  }
}
export interface NaLista { id: Id; titulo: string; mexido_em: Instante }
type Pedido = Extract<Conteudo, { t: 'pedido' }>;
const pedidoDe = (f: Fala | undefined): Pedido | null => (f?.c?.t === 'pedido' ? f.c : null);

/** "…e emite o comprovante", "…e já imprime": sai junto do horário, então o papel abre assim que ele existir. */
const COM_PAPEL = /[\s,]+(?:e |já |depois )*(?:emit\w*|imprim\w*|mand\w*|ger\w+|entreg\w*|d[aáê]|faz|tir\w+)(?: (?:para|pra) (?:ela|ele|mim))? (?:o |a |um |uma )?comprovante\b.*$/i;

/** A conversa de agora. Mora fora da tela: quem vai à agenda e volta encontra tudo como deixou. */
class Conversa {
  id = $state<Id>(uuid7());
  falas = $state.raw<Fala[]>([]);
  titulo = $state('');
  /** Quem a conversa vem falando. É o "ela" da próxima frase. */
  pessoa = $state.raw<{ id: Id; nome: string } | null>(null);
  indo = $state(false);
  lista = $state.raw<NaLista[] | null>(null);
  cursor = $state<string | null>(null);
  /** O papel que a tela abre. */
  papel = $state.raw<Compromisso | null>(null);
  /** A frase saiu para a IA ler. É a única espera longa, e dá para parar: nada foi feito ainda. */
  naIa = $state(false);
  #corta: AbortController | null = null;
  /** Não deu para guardar no servidor: a conversa continua, e a tela diz. */
  solta = $state(false);
  #dono = '';
  #guardado = new Map<Id, string>();
  #fila: Promise<unknown> = Promise.resolve();
  #ultimaPergunta = '';

  /** Nulo enquanto desce. Dentro de um pedido ele já está aqui: `manda` espera. */
  #m = $state.raw<Motor | null>(null);
  /** O que é pergunta desce junto com o motor, em outro pedaço. */
  #s = $state.raw<Sabe | null>(null);
  get #sabe(): Sabe {
    return this.#s!;
  }
  get #motor(): Motor {
    return this.#m!;
  }
  /** Os cartões vêm à parte: só quem pede alguma coisa precisa deles. */
  #regras!: Regras;
  async #carrega(): Promise<void> {
    const [m, s, r] = await Promise.all([this.#m ?? import('./motor'), this.#s ?? import('../pergunta/sabe'), this.#regras ?? import('../faz/regras'), jeito.abre()]);
    this.#regras = r;
    this.#s = s;
    this.#m = m;
  }
  pode(faz: Faz): boolean {
    return Boolean(this.#m?.podePedir(faz, this.#m.contexto()));
  }
  /** Pergunta de consulta, que só lê. */
  eDuvida(x: string): boolean {
    return Boolean(this.#s?.exemplos().includes(x));
  }

  /** Outra pessoa entrou neste aparelho: a conversa anterior não é dela. */
  comeca(): void {
    const eu = sessao.eu!.usuario.id;
    jeito.comeca(eu);
    void this.#carrega().catch(() => {});
    if (this.#dono === eu) return;
    this.#dono = eu;
    this.lista = null;
    this.nova();
  }
  /** Os atalhos da casa que servem a esta pessoa, e que ela ainda não tem. */
  get prontos(): Atalho[] {
    const m = this.#m;
    if (!m) return [];
    const c = m.contexto();
    return prontos((x) => (typeof x === 'string' ? this.#sabe.sabe(x) : m.podePedir(x.faz, c)), c.atesta).filter((a) => !jeito.v.atalhos.some((b) => b.id === a.id || b.nome === a.nome));
  }
  /** O que ela mais pede, já em forma de atalho. */
  get costuma(): string[] {
    const ja = new Set(jeito.v.atalhos.flatMap((a) => a.passos));
    return (this.#m?.costuma(this.#dono) ?? []).map((x) => (x.quem ? `${x.frase} para ___` : x.frase)).filter((x) => !ja.has(x));
  }
  /** O que a Silvea faria com esta frase, sem fazer nada. Nulo é que ela não entendeu. */
  async leria(texto: string): Promise<string | null> {
    await this.#carrega();
    const t = texto.replace(/_{2,}/g, ' ').replace(/\s+/g, ' ').trim();
    const c = this.#motor.contexto();
    if (!t) return null;
    if (this.#motor.paraTodos(t, c) !== null && this.#motor.podePedir('mensagem', c)) return 'Mensagem para todos do dia';
    if ((pareceP(t) && this.#sabe.sabe(t)) || this.#sabe.deAlguem(t)) return 'Pergunta';
    const l = (await this.#motor.lePedido(t.replace(COM_PAPEL, ''), c)).passos;
    if (l.length) return l.map((p) => this.#regras.caso(p, { ...c, aberto: null })).map((x) => x.r.titulo(x)).join(' e ');
    return this.#sabe.sabe(t) ? 'Pergunta' : null;
  }
  /** Um atalho com vários pedidos: um depois do outro, cada um por si, sem emendar no cartão de cima. */
  async roda(passos: string[], espera: boolean): Promise<void> {
    const onde = this.id;
    for (const p of passos) {
      if (this.id !== onde) return;
      await this.manda(p, { solto: passos.length > 1, espera });
    }
  }
  /** A última frase escrita, para a seta para cima. */
  get ultima(): string {
    const c = this.falas.findLast((x) => x.quem === 'pessoa')?.c;
    return c?.t === 'fala' ? c.texto : '';
  }
  para(): void {
    this.#corta?.abort();
  }
  nova(): void {
    this.para();
    this.id = uuid7();
    this.falas = [];
    this.titulo = '';
    this.pessoa = null;
    this.papel = null;
    this.solta = false;
    this.indo = false;
    this.#guardado.clear();
    this.#ultimaPergunta = '';
  }

  /* ---------- a lista ---------- */
  async busca(mais = false): Promise<void> {
    const r = await le<Lista<NaLista>>(`/assistente/conversas${mais && this.cursor ? `?cursor=${encodeURIComponent(this.cursor)}` : ''}`).catch(() => null);
    if (!r) return void (this.lista ??= []);
    this.lista = mais ? [...(this.lista ?? []), ...r.itens] : r.itens;
    this.cursor = r.cursor ?? null;
  }
  async abre(id: Id): Promise<void> {
    const r = await le<{ id: Id; titulo: string; falas: { id: Id; quem: 'pessoa' | 'silvea'; conteudo: Conteudo; criado_em: Instante }[] }>(`/assistente/conversas/${id}`);
    this.nova();
    this.id = r.id;
    this.titulo = r.titulo;
    this.falas = r.falas.map((f) => {
      this.#guardado.set(f.id, JSON.stringify(f.conteudo));
      return new Fala(f.id, f.quem, f.criado_em, f.conteudo);
    });
    this.pessoa = this.falas.map((f) => (f.c?.t === 'resposta' ? f.c.quem : pedidoDe(f)?.quem)).findLast(Boolean) ?? null;
  }
  async apaga(x: NaLista): Promise<void> {
    try {
      await pede('DELETE', `/assistente/conversas/${x.id}`, undefined, { repete: true });
    } catch (e) {
      return avisos.ruim(recado(e));
    }
    this.lista = (this.lista ?? []).filter((y) => y.id !== x.id);
    if (this.id === x.id) this.nova();
    avisos.mostra('Conversa apagada. O que ela fez na clínica continua feito.', () => void pede('POST', `/assistente/conversas/${x.id}/voltar`).then(() => this.busca(), (e) => avisos.ruim(recado(e))));
  }
  /** Manda só o que mudou, uma vez por vez. Quem guarda é o servidor: nada de paciente fica no aparelho. */
  guarda(): void {
    const id = this.id, titulo = this.titulo;
    if (!titulo) return;
    const muda = this.falas.flatMap((f) => {
      const t = f.c && JSON.stringify(f.c);
      return t && this.#guardado.get(f.id) !== t ? [{ id: f.id, quem: f.quem, conteudo: f.c!, t }] : [];
    });
    if (!muda.length) return;
    for (const f of muda) this.#guardado.set(f.id, f.t);
    this.#fila = this.#fila.then(async () => {
      try {
        for (let i = 0; i < muda.length; i += 20)
          await pede('POST', `/assistente/conversas/${id}/falas`, { titulo, falas: muda.slice(i, i + 20).map(({ id: k, quem, conteudo }) => ({ id: k, quem, conteudo })) }, { repete: true });
        if (this.id === id) this.solta = false;
        const x = { id, titulo, mexido_em: new Date(sessao.agora).toISOString() };
        if (this.lista) this.lista = [x, ...this.lista.filter((y) => y.id !== id)];
      } catch {
        for (const f of muda) this.#guardado.delete(f.id);
        if (this.id === id) this.solta = true;
      }
    });
  }

  /* ---------- falar ---------- */
  #poe(quem: Fala['quem'], c: Conteudo | null = null): Fala {
    const f = new Fala(uuid7(), quem, new Date(sessao.agora).toISOString(), c);
    f.fresca = true;
    this.falas = [...this.falas, f];
    return f;
  }
  get #mesa(): Fala | undefined {
    return this.falas.findLast((f) => (f.caso || f.lote) && (f.c?.t === 'pedido' || f.c?.t === 'lote') && f.c.fim === 'aberto');
  }
  get #feito(): Fala | undefined {
    return this.falas.findLast((f) => {
      const p = pedidoDe(f);
      return p?.fim === 'feito' && !(p.passo && passos.desfeitos.has(p.passo));
    });
  }

  /** Quem a pessoa apontou com o arroba nesta frase. Vale sobre o que o nome acharia: não há dúvida de quem é. */
  #apontados: Quem[] = [];
  /** O nome inteiro confunde a leitura ("Nair Domingos" não é um domingo): as regras e a IA leem só o primeiro. */
  #curto(texto: string): string {
    return this.#apontados.reduce((t, q) => t.replaceAll(q.nome, primeiro(q.nome)), texto);
  }
  #apontado(dito: string | undefined): Quem | undefined {
    const v = this.#apontados;
    return dito ? v.find((q) => casa(q.nome, dito.split(' ')[0]!)) : v.length === 1 ? v[0] : undefined;
  }
  async manda(dito: string, { solto = false, espera = false, apontados = [] as Quem[] } = {}): Promise<void> {
    const texto = dito.replace(/_{2,}/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 600);
    if (!texto || this.indo) return;
    this.indo = true;
    this.titulo ||= tituloDe(texto);
    this.#poe('pessoa', { t: 'fala', texto });
    const f = this.#poe('silvea');
    f.espera = espera;
    const onde = this.id;
    try {
      await this.#carrega();
      this.#apontados = apontados;
      await this.#entende(this.#curto(texto), f, solto);
    } catch (e) {
      f.c = { t: 'diz', texto: recado(e) };
    }
    if (this.id !== onde) return;
    this.indo = false;
    this.guarda();
  }
  async #entende(texto: string, f: Fala, solto: boolean): Promise<void> {
    const c = this.#motor.contexto();
    if (!solto && (await this.#emendou(texto, f, c))) return;
    return this.#novo(texto, f, c);
  }
  /** A frase continua o que já está na conversa: responde o cartão, muda uma parte ou mexe no que acabou de sair. */
  async #emendou(texto: string, f: Fala, c: Contexto): Promise<boolean> {
    const mesa = this.#mesa, feito = this.#feito;
    const comHorario = this.falas.findLast((x) => pedidoDe(x)?.fim === 'feito' && pedidoDe(x)?.horario && !passos.desfeitos.has(pedidoDe(x)?.passo ?? ''));
    const s = this.#motor.segue(texto, { mesa: Boolean(mesa), feito: Boolean(feito), horario: Boolean(comHorario) });
    if (s) return await this.#segue(s, f, mesa, feito, comHorario), true;
    // Falou de algo já feito, mas aqui nada foi: diz isso, em vez de "não sei fazer".
    const deQue = this.#motor.segue(texto, { mesa: true, feito: true, horario: true });
    if (deQue === 'desfaz') return this.#diz(f, 'Nada desta conversa para desfazer. Os seus últimos passos estão na setinha de voltar, no alto.');
    if (deQue === 'comprovante' || deQue === 'desmarca') return this.#diz(f, `Ainda não marquei nada nesta conversa. Diga de quem é o horário${deQue === 'desmarca' ? ' que sai da agenda' : ', e eu procuro'}.`);
    const oi = this.#motor.cortesia(texto);
    if (oi) return this.#diz(f, oi);

    // Uma emenda no que está na mesa, ou no horário que acabou de sair: "às 15h", "com o Davi".
    const resposta = mesa?.caso && this.#resposta(mesa.caso, texto);
    if (resposta) {
      this.#desce(mesa, f, mesa.caso!);
      await resposta();
      this.#lembraQuem(f.caso!);
      this.#foto(f, 'aberto');
      await this.#talvez(f, this.#querem.has(f.caso!));
      return true;
    }
    const a = this.#motor.ajuste(texto, c);
    if (a && mesa?.caso) return await this.#emenda(mesa, a, f), true;
    if (a && comHorario && (a.dia || a.hora || a.turno || a.prof)) {
      const h = await this.#horario(pedidoDe(comHorario)!.horario!);
      if (h && c.pode('EditarAgenda') && ['marcado', 'confirmado'].includes(h.situacao)) {
        const era = partes(h.inicio, sessao.fuso);
        const p: Passo = { ...a, faz: 'remarcar', frase: texto, dela: { v: true, trecho: texto }, ...(!a.dia && { dia: { v: era.dia, trecho: '' } }), ...(!a.hora && !a.turno && { hora: { v: era.min, trecho: '' } }) };
        await this.#abre([p], f, { ...c, aberto: this.#este(h), horario: h });
        return true;
      }
    }
    return false;
  }
  #diz(f: Fala, texto: string): true {
    f.c = { t: 'diz', texto };
    return true;
  }
  /** O que falta para fechar o dia, pela mesma conta do Hoje. Fechar é na janela dele, com a gaveta contada por gente. */
  async #fimDoDia(f: Fala): Promise<void> {
    f.etapa = 'Conferindo o dia';
    const r = await le<Fim>('/painel/fim').catch(() => null);
    const resta = r && falta(r);
    f.c = { t: 'diz', texto: !r ? 'Não deu para conferir o dia agora. A janela de Fechar o dia tenta de novo.' : resta ? `Ainda há ${resta}. Em Fechar o dia você resolve um por um e confere a gaveta.` : 'Nenhum horário, consulta ou cobrança em aberto. Falta conferir a gaveta e quem vem no próximo dia.', fecha: true };
  }
  async #novo(texto: string, f: Fala, c: Contexto): Promise<void> {
    const dia = this.#motor.paraTodos(texto, c);
    if (dia !== null && this.#motor.podePedir('mensagem', c)) return this.#todos(dia || somaDias(c.hoje, 1), f);

    const todos = this.#motor.mudaTodos(texto, c);
    if (todos && this.#motor.podePedir('remarcar', c)) return this.#mudaTodos(todos, f);
    if (pedeFim(texto) && (c.pode('EditarAgenda') || c.pode('ReceberNoBalcao') || c.pode('EditarFinanceiro'))) return this.#fimDoDia(f);
    const outra = this.#ultimaPergunta && this.#motor.mesmaPergunta(this.#ultimaPergunta, texto);
    if (outra && (await this.#pergunta(outra, f))) return;
    // Ordem nunca recebe a resposta de uma pergunta: quem lê por cima acharia que foi feito.
    const ordem = this.#motor.ehOrdem(texto);
    if (((pareceP(texto) && !ordem) || this.#sabe.deAlguem(texto)) && (await this.#pergunta(texto, f))) return;

    const querPapel = COM_PAPEL.test(texto);
    f.etapa = 'Entendendo o pedido';
    const pedido = await this.#motor.lePedido(querPapel ? texto.replace(COM_PAPEL, '') : texto, c);
    if (pedido.passos.length) return this.#abre(pedido.passos, f, undefined, querPapel);
    const tela = texto.length < 40 ? doSistema(TELAS.filter((t) => t.pode() && t.raiz !== 'assistente')).find((t) => casa(t.nome, texto.replace(/^(?:abr\w+|ir para|vai para|mostra\w*|ver) (?:o |a |os |as )?/i, ''))) : undefined;
    if (tela) return void (f.c = { t: 'diz', texto: `${tela.nome} é uma tela. Quer ir para lá?`, tela: { raiz: tela.raiz, nome: tela.nome } });
    const fora = this.#motor.foraDaqui(texto, c);
    if (fora) return void (f.c = { t: 'diz', texto: this.#motor.porque(fora, c) });
    // Só um nome: quem é, com a ficha a um toque.
    if (this.#motor.podePedir('ficha', c) && /^[\p{L}'. -]{3,60}$/u.test(texto) && texto.split(' ').length < 5) {
      f.etapa = 'Procurando quem é';
      const { itens } = await le<Lista<PacienteCurto>>(`/pacientes?busca=${encodeURIComponent(texto)}`).catch(() => ({ itens: [] as PacienteCurto[] }));
      if (itens.length) return this.#abre([{ faz: 'ficha', frase: texto, quem: { v: texto, trecho: texto } }], f);
    }
    if (!ordem && / \S/.test(texto) && (await this.#pergunta(texto, f))) return;

    if (await this.#motor.podeIa()) {
      const antes = this.falas.slice(0, -2).flatMap((x) => (x.c ? [{ quem: x.quem, texto: diz(x.c) }] : []));
      const corta = (this.#corta = new AbortController());
      f.etapa = 'A IA está lendo a sua frase';
      this.naIa = true;
      const r = await this.#motor.leIa(texto, c, antes, Boolean(this.pessoa), corta.signal).catch(() => null);
      if (this.#corta === corta) this.naIa = false;
      if (corta.signal.aborted) return void (f.c = { t: 'diz', texto: 'Parei de ler, e nada foi feito. Escreva de outro jeito, ou peça de novo.' });
      if (r?.passos.length) return this.#abre(r.passos, f, undefined, querPapel, true);
      if (!ordem && r?.pergunta && (await this.#pergunta(emPalavras(r.pergunta), f))) return;
      if (!ordem && r?.fala) return void (f.c = { t: 'diz', texto: r.fala });
    }
    const abre = new Map(doSistema(TELAS.filter((t) => t.pode())).map((t) => [t.raiz, t.nome])), ve = (raiz: string): string | null => abre.get(raiz) ?? null;
    if (ordem) return void (f.c = { t: 'diz', ...this.#motor.naoSei(texto, ve, (m) => sessao.tem(m)) });
    const la = this.#motor.ondeVer(texto, ve);
    if (la) return void (f.c = { t: 'diz', ...la });
    f.c = { t: 'diz', texto: 'Essa eu ainda não sei fazer. Diga com o que fazer, para quem e quando. Por exemplo:', sugere: this.sugestoes() };
  }
  /** O que esta pessoa pode pedir, com a lacuna no lugar do nome: exemplo com paciente de verdade, um toque distraído marca. */
  sugestoes(): string[] {
    if (!this.#m) return [];
    const c = this.#motor.contexto();
    return [
      ...(this.#motor.podePedir('marcar', c) ? ['Marcar ___ na sexta às 10h'] : []), ...(this.#motor.podePedir('atestado', c) ? [c.atesta === 'texto' ? 'Atestado para ___' : 'Atestado de 2 dias para ___'] : []),
      ...this.#sabe.exemplos().filter((x) => !/pagou/.test(x)).slice(0, 2), ...(this.#motor.podePedir('tarefa', c) ? ['Me lembra de ligar para ___ às 15h'] : []),
    ].slice(0, 4);
  }

  async #pergunta(texto: string, f: Fala): Promise<boolean> {
    f.etapa = 'Procurando a resposta';
    const ap = this.#apontados[0];
    const r = await this.#motor.responde(texto, ap ? { ...ap, apontado: true } : this.pessoa && { id: this.pessoa.id, nome: this.pessoa.nome });
    if (!r) return false;
    this.#ultimaPergunta = texto;
    if (r === 'sem_acesso') f.c = { t: 'diz', texto: 'Seu acesso não inclui essa parte. A gerência pode mudar em Quem pode o quê.' };
    // Não soube exatamente: diz isso, e a pergunta que sabe fica a um toque.
    else if (r.sugere) f.c = { t: 'diz', texto: `${r.frase} ${r.sub}${r.sugere.length ? ' O que eu sei dizer é:' : ''}`, sugere: r.sugere };
    else {
      f.resposta = r;
      if (r.quem) this.pessoa = r.quem;
      // O que saiu da ficha de alguém não fica guardado aqui: quem abre a conversa depois pergunta de novo, e lê o de agora.
      const g = r.clinica ? { frase: r.quem ? `Respondi com a ficha de ${primeiro(r.quem.nome)}.` : 'Respondi com o catálogo de remédios.', sub: 'A ficha muda, então esta resposta não fica guardada.', linhas: [], mais: 0 } : { frase: r.frase, sub: r.sub, linhas: r.linhas.map(({ nome, sub, valor }) => ({ nome, sub, ...(valor && { valor }) })), mais: r.mais };
      f.c = { t: 'resposta', pergunta: texto, ...g, fonte: r.fonte, ...(r.quem && { quem: r.quem }) };
    }
    return true;
  }

  /* ---------- pedidos ---------- */
  async #mundo(c: Contexto): Promise<Mundo> {
    const p = this.pessoa;
    return { ...c, aberto: p ? { ...p, de: 'desta conversa', consulta: null } : await this.#motor.quemAberto() };
  }
  #este(h: Compromisso): Aberto {
    return { id: h.paciente.id, nome: h.paciente.nome, de: 'desta conversa', consulta: null };
  }
  /** O mesmo horário mudou mais abaixo: o canhoto que vale é o último. */
  mudouDepois(f: Fala): boolean {
    const h = pedidoDe(f)?.horario;
    if (!h) return false;
    return this.falas.slice(this.falas.indexOf(f) + 1).some((x) => {
      const p = pedidoDe(x);
      return p?.horario === h && p.fim === 'feito' && !passos.desfeitos.has(p.passo ?? '');
    });
  }
  async #horario(id: Id): Promise<Compromisso | null> {
    return agenda.comps.get(id) ?? (await le<Compromisso>(`/agenda/compromissos/${id}`).catch(() => null));
  }
  async #abre(l: Passo[], primeira: Fala, mundo?: Mundo, querPapel = false, daIa = false): Promise<void> {
    const m = mundo ?? (await this.#mundo(this.#motor.contexto()));
    const novas = l.map((p, i) => {
      const f = i ? this.#poe('silvea') : primeira;
      f.espera = primeira.espera;
      const ap = this.#apontado(p.quem?.v);
      // Apontou quem é: a pessoa entra pronta, sem busca por nome.
      const { quem: _, ...resto } = p;
      const trecho = ap && (p.quem?.trecho || ap.nome);
      f.caso = ap ? this.#regras.caso({ ...resto, dela: { v: true, trecho: trecho! } }, { ...m, aberto: { ...ap, de: 'da sua frase', consulta: m.aberto?.id === ap.id ? m.aberto.consulta : null } }) : this.#regras.caso(p, m);
      this.#foto(f, 'aberto', '', daIa);
      return f;
    });
    // Um depois do outro: o segundo já enxerga o que o primeiro marcou.
    for (const f of novas) {
      await f.caso!.olha();
      this.#lembraQuem(f.caso!);
      this.#foto(f, 'aberto');
      await this.#talvez(f, querPapel && f.caso!.faz === 'marcar');
    }
  }
  #lembraQuem(c: Caso): void {
    const q = c.v<{ id: Id; nome: string }>('quem');
    if (q) this.pessoa = q;
  }
  #foto(f: Fala, fim: Pedido['fim'], dito = '', daIa = Boolean(pedidoDe(f)?.ia), mais: Partial<Pedido> = {}): void {
    const c = f.caso!;
    const q = c.v<{ id: Id; nome: string }>('quem');
    f.c = {
      t: 'pedido', faz: c.faz, titulo: c.r.titulo(c), frase: c.p.frase, campos: c.campos.filter((x) => x.v !== null).map((x) => ({ n: x.nome, v: x.t })), fim, diz: dito,
      ...(c.horario && { horario: c.horario }), ...(c.conta && { conta: c.conta }), ...(q && { quem: { id: q.id, nome: q.nome } }), ...(daIa && { ia: true as const }), ...mais,
    };
  }
  /** Sem dúvida nenhuma, e com volta, faz na hora. O que a IA leu sempre espera o toque. */
  async #talvez(f: Fala, querPapel = false): Promise<void> {
    if (f.caso && !f.espera && !jeito.antes && !pedidoDe(f)?.ia && sozinho(f.caso)) await this.vai(f, false, querPapel);
    else if (querPapel && f.caso) this.#querem.add(f.caso);
  }
  /** Pediram o comprovante junto, mas ainda falta um toque: ele abre depois. */
  readonly #querem = new WeakSet<Caso>();

  /** A pessoa mexeu numa gota do cartão. Se com isso não falta mais nada nem dúvida, já faz. */
  async mexeu(f: Fala, k: string): Promise<void> {
    if (!f.caso) return;
    this.#lembraQuem(f.caso);
    this.#foto(f, 'aberto');
    if (k === 'quando' || k === 'quem') await this.#talvez(f, this.#querem.has(f.caso));
    this.guarda();
  }
  async vai(f: Fala, levar?: boolean, querPapel = false): Promise<void> {
    const c = f.caso;
    if (!c || c.indo || !c.pronto) return;
    const antes = passos.vez;
    const { r, dito } = await avisos.quieto(() => this.#regras.segue(c, levar ?? !c.r.aqui));
    if (r) this.#acabou(f, r, dito, antes, querPapel);
    this.guarda();
  }
  /** O servidor recusou e ofereceu outro jeito: marcar como encaixe, fechar mesmo com gente. */
  async outra(f: Fala): Promise<void> {
    const c = f.caso, s = c?.saida;
    if (!c || !s) return;
    const antes = passos.vez;
    c.indo = true;
    const { r, dito } = await avisos.quieto(() => s.faz().catch(() => false));
    c.indo = false;
    if (r) this.#acabou(f, 'feito', dito, antes);
    this.guarda();
  }
  #acabou(f: Fala, r: 'feito' | 'levado', dito: string, antes: number, querPapel = false): void {
    const c = f.caso!;
    querPapel ||= this.#querem.has(c);
    this.#motor.lembra(sessao.eu!.usuario.id, this.#motor.molde(c.p, c.m));
    if (r === 'feito' && c.p.vira) dito = 'Quem mexe na agenda é a recepção. Deixei o pedido com ela.';
    const p = r === 'feito' && passos.vez > antes ? passos.recente : null;
    this.#foto(f, r, dito, undefined, p?.pode ? { passo: p.id } : {});
    this.#lembraQuem(c);
    if (r === 'feito' && querPapel && c.horario) void this.comprovante(c.horario);
  }
  /** O código do Pix vai pronto numa mensagem. Quem manda é a pessoa, depois de olhar. */
  async mandaPix(p: { id: Id; nome: string }, codigo: string, valor: string): Promise<void> {
    if (this.indo) return;
    const dito = `Mandar o Pix para ${p.nome}`;
    const t = `Oi, ${primeiro(p.nome)}! Para pagar ${valor}, copie o código abaixo e cole no seu banco, em Pix copia e cola:\n\n${codigo}`;
    this.#poe('pessoa', { t: 'fala', texto: dito });
    const f = this.#poe('silvea');
    f.espera = true;
    this.indo = true;
    await this.#carrega();
    await this.#abre([{ faz: 'mensagem', frase: dito, dela: { v: true, trecho: '' }, texto: { v: t, trecho: '' } }], f, { ...this.#motor.contexto(), aberto: { ...p, de: 'desta conversa', consulta: null } }).finally(() => (this.indo = false));
    this.guarda();
  }
  deixa(f: Fala): void {
    if (f.c?.t === 'pedido') f.c = { ...f.c, fim: 'deixado' };
    if (f.c?.t === 'lote') f.c = { ...f.c, fim: 'deixado' };
    this.guarda();
  }
  /** Abre na tela da agenda, com tudo preenchido. */
  leva(f: Fala): void {
    void this.vai(f, true);
  }
  async desfaz(f: Fala): Promise<void> {
    const p = pedidoDe(f);
    if (p?.passo) await passos.volta(p.passo);
  }
  async comprovante(id: Id): Promise<void> {
    this.papel = await this.#horario(id);
    if (!this.papel) avisos.ruim('Não achei este horário na agenda.');
  }
  async #segue(s: Segue, f: Fala, mesa: Fala | undefined, feito: Fala | undefined, comHorario: Fala | undefined): Promise<void> {
    if (s === 'faz' && mesa) {
      if (mesa.lote) await this.vaiLote(mesa);
      else if (mesa.caso!.saida) await this.outra(mesa);
      else if (mesa.caso!.pronto) await this.vai(mesa);
      else return void (f.c = { t: 'diz', texto: mesa.caso!.nao || `Ainda falta: ${mesa.caso!.falta?.pede ?? mesa.caso!.falta?.nome ?? ''}` });
      const p = mesa.c;
      f.c = { t: 'diz', texto: (p?.t === 'pedido' || p?.t === 'lote') && p.fim !== 'aberto' ? 'Pronto.' : mesa.caso?.erro || mesa.erro || 'Não deu desta vez. Veja o cartão.' };
    } else if (s === 'deixa' && mesa) {
      this.deixa(mesa);
      f.c = { t: 'diz', texto: 'Tudo bem, deixei como estava.' };
    } else if (s === 'desfaz' && feito) {
      const p = pedidoDe(feito)!;
      if (!p.passo) return void (f.c = { t: 'diz', texto: 'Este não dá para desfazer daqui.' });
      const { r } = await avisos.quieto(() => passos.volta(p.passo!));
      void r;
      // Mudou ou saiu da agenda e voltou: diz onde o horário está agora, lido de novo.
      const h = p.horario && p.faz !== 'marcar' && passos.desfeitos.has(p.passo) ? await le<Compromisso>(`/agenda/compromissos/${p.horario}`).catch(() => null) : null;
      if (h) agenda.aplica(h);
      const era = h && partes(h.inicio, sessao.fuso);
      f.c = { t: 'diz', texto: passos.desfeitos.has(p.passo) ? `Desfeito: ${p.titulo.toLowerCase()}${p.quem ? `, ${p.quem.nome}` : ''}.${era ? ` O horário está na agenda: ${this.#motor.diaClaro(era.dia, sessao.hoje).toLowerCase()} às ${hora(era.min)}.` : ''}` : 'Antes de desfazer, veja o cartão que abriu.' };
    } else if (s === 'comprovante' && comHorario) {
      await this.comprovante(pedidoDe(comHorario)!.horario!);
      f.c = { t: 'diz', texto: 'O comprovante está aberto.' };
    } else if (s === 'desmarca' && comHorario) {
      const h = await this.#horario(pedidoDe(comHorario)!.horario!);
      if (!h || !this.#motor.contexto().pode('EditarAgenda')) return void (f.c = { t: 'diz', texto: 'Não achei este horário na agenda.' });
      const frase = this.falas.at(-2)?.c;
      await this.#abre([{ faz: 'desmarcar', frase: frase?.t === 'fala' ? frase.texto : '', dela: { v: true, trecho: '' } }], f, { ...this.#motor.contexto(), aberto: this.#este(h), horario: h });
    }
  }
  /** O cartão perguntou e a frase respondeu: "Com quem?", "Davi". Só vale para as opções que estavam à vista. */
  #resposta(c: Caso, texto: string): (() => Promise<void>) | null {
    const x = c.falta;
    if (!x?.opcoes?.length) return null;
    const v = x.opcoes.filter((o) => casa(o.t, texto.replace(/^(?:é |com |para |pra )?(?:o |a )?(?=\S)/i, '').replace(/[.!]+$/, '')));
    const o = v.length === 1 ? v[0] : undefined;
    if (!o) return null;
    if (x.jeito === 'quando') {
      const h = this.#motor.deOpcao(o.v);
      return () => c.muda(x.k, h, `${this.#motor.diaClaro(h.dia, sessao.hoje)} às ${hora(h.min)}`);
    }
    return () => c.muda(x.k, x.jeito === 'paciente' ? { id: o.v, nome: o.t } : o.v, o.t);
  }
  /** O cartão vai para baixo da frase nova: o de cima não fica pedindo resposta. */
  #desce(de: Fala, para: Fala, c: Caso): void {
    const daIa = Boolean(pedidoDe(de)?.ia);
    para.caso = c;
    para.espera ||= de.espera;
    this.#foto(para, 'aberto', '', daIa);
    de.caso = null;
    de.c = { t: 'mudou' };
  }
  /** O mesmo pedido, com o que mudou no lugar. O que a pessoa já tinha acertado à mão continua. */
  async #emenda(f: Fala, a: Ajuste, da: Fala): Promise<void> {
    const c = f.caso!;
    const q = c.v<{ dia: Dia; min: number }>('quando');
    const p: Passo = { ...c.p, ...a, frase: c.p.frase };
    if (a.hora && !a.dia && q) p.dia = { v: q.dia, trecho: c.p.dia?.trecho ?? '' };
    if (a.dia && !a.hora && !a.turno && c.p.hora) p.hora = c.p.hora;
    if (a.turno && !a.hora) delete p.hora;
    if ((a.area || a.qual) && !a.prof) delete p.prof;
    if (a.prof) delete p.qual;
    const novo = this.#regras.caso(p, { ...c.m, aberto: c.v<{ id: Id; nome: string }>('quem') ? { ...c.v<{ id: Id; nome: string }>('quem')!, de: 'desta conversa', consulta: c.m.aberto?.consulta ?? null } : c.m.aberto });
    await novo.olha();
    const mudou = new Set([...(a.dia || a.hora || a.turno ? ['quando'] : []), ...(a.prof || a.area || a.qual ? ['prof'] : []), ...(a.tipo ? ['tipo'] : [])]);
    for (const x of c.campos) if (x.de === 'você disse agora' && !mudou.has(x.k)) await novo.muda(x.k, x.v, x.t);
    if (this.#querem.has(c)) this.#querem.add(novo);
    this.#desce(f, da, novo);
    await this.#talvez(da, this.#querem.has(novo));
  }

  /* ---------- um pedido, muita gente ---------- */
  async #todos(dia: Dia, f: Fala): Promise<void> {
    f.etapa = 'Vendo quem falta confirmar';
    const [g, m] = await Promise.all([le<{ compromissos: Compromisso[] }>(`/agenda?de=${dia}&ate=${dia}`), le<Lista<Mensagem>>('/mensagens').catch(() => ({ itens: [] as Mensagem[] }))]);
    const ja = new Set(m.itens.filter((x) => x.assunto === 'confirmacao').map((x) => x.paciente?.id));
    const v = g.compromissos.filter((x) => x.situacao === 'marcado' && !ja.has(x.paciente.id) && Date.parse(x.inicio) > sessao.agora).sort((a, b) => a.inicio.localeCompare(b.inicio));
    // Quem tem dois horários no dia recebe uma mensagem só.
    const um = [...new Map(v.toReversed().map((x) => [x.paciente.id, x])).values()].sort((a, b) => a.inicio.localeCompare(b.inicio));
    const quando = this.#motor.diaClaro(dia, sessao.hoje).toLowerCase();
    if (!um.length) return void (f.c = { t: 'diz', texto: ja.size ? `Quem falta confirmar ${quando} já tem mensagem pronta, nos Recados.` : `Ninguém falta confirmar ${quando}.` });
    f.lote = um.map((x) => {
      const h = hora(partes(x.inicio, sessao.fuso).min);
      return { id: x.id, quem: x.paciente, hora: h, texto: `Oi, ${primeiro(x.paciente.nome)}! Seu horário aqui na ${sessao.clinica?.nome ?? 'clínica'} é ${quando} às ${h}, com ${agenda.prof(x.profissional_id)?.nome ?? ''}. Pode confirmar?` };
    });
    f.c = { t: 'lote', dia, nomes: um.map((x) => x.paciente.nome), fim: 'aberto', prontas: 0 };
  }
  /** A agenda de um dia para outro: a lista inteira fica à vista, e nada muda antes do toque. */
  async #mudaTodos(m: ReturnType<Motor['mudaTodos']> & object, f: Fala): Promise<void> {
    const dizDia = (d: Dia): string => this.#motor.diaClaro(d, sessao.hoje).toLowerCase();
    if (m.qual) return void this.#diz(f, `Não sei de quem é a agenda: "${m.qual}" não é o nome de uma só pessoa que atende aqui. Nada mudou. Diga o nome de quem atende.`);
    if (!m.de || !m.para) return void this.#diz(f, `${!m.de ? 'De que dia eles saem' : 'Para que dia eles vão'}? Diga os dois, um dia de cada vez. Por exemplo: remarca todos de amanhã para segunda.`);
    if (m.para < sessao.hoje || m.para === m.de) return void this.#diz(f, `Nada mudou: ${m.para === m.de ? 'os dois dias são o mesmo' : `${dizDia(m.para)} já passou`}.`);
    f.etapa = 'Vendo onde cada pessoa cabe';
    const { vao, nao } = await (await import('./remarca')).propoe({ ...m, de: m.de, para: m.para });
    if (!vao.length) return void this.#diz(f, nao.length ? `Nada mudou: não há vaga ${dizDia(m.para)} para ${nao.join('; ')}.` : `Ninguém marcado ${dizDia(m.de)}${m.prof ? ` com ${agenda.prof(m.prof)?.curto ?? ''}` : ''}.`);
    f.lote = vao;
    f.c = { t: 'lote', dia: m.de, muda: m.para, nomes: vao.map((x) => x.quem.nome), ...(nao.length && { nao }), fim: 'aberto', prontas: 0 };
  }
  async vaiLote(f: Fala): Promise<void> {
    if (!f.lote || f.indo || f.c?.t !== 'lote') return;
    f.indo = true;
    f.erro = '';
    const v = f.lote.filter((x) => !f.tira.includes(x.id));
    const nao: string[] = [];
    await avisos.quieto(async () => {
      for (const { muda, quem } of v) {
        if (!muda) continue;
        agenda.aplica(muda.c);
        if (!(await agenda.move(muda.c.id, { inicio: muda.inicio, profissional_id: muda.c.profissional_id, sala_id: muda.c.sala_id }, true).catch(() => false))) nao.push(quem.nome);
      }
      if (f.c?.t === 'lote' && !f.c.muda) for (const x of v) await pede('POST', '/mensagens', { id: uuid7(), paciente_id: x.quem.id, texto: x.texto, assunto: 'confirmacao' }, { repete: true }).catch(() => nao.push(x.quem.nome));
    });
    f.indo = false;
    if (nao.length && f.c.muda) f.erro = `${nao.join(', ')}: não deu para mudar, e continua${nao.length > 1 ? 'm' : ''} onde estava${nao.length > 1 ? 'm' : ''}. A hora pode ter sido ocupada agora.`;
    else if (nao.length) f.erro = `${nao.length === 1 ? `${nao[0]} pediu` : `${nao.join(', ')} pediram`} para não receber mensagem, ou a internet falhou. Ligue para confirmar.`;
    if (nao.length < v.length) f.c = { ...f.c, fim: 'feito', prontas: v.length - nao.length, nomes: v.filter((x) => !nao.includes(x.quem.nome)).map((x) => x.quem.nome) };
    this.guarda();
  }
}
export const conversa = new Conversa();

/** Uma linha com o que a fala disse: é o que vai como contexto quando a IA lê a próxima. */
export function diz(c: Conteudo): string {
  switch (c.t) {
    case 'fala': case 'diz': return c.texto;
    case 'resposta': return c.frase;
    case 'pedido': return `${c.titulo}: ${c.campos.map((x) => x.v).join(', ')}`;
    case 'lote': return c.muda ? `Mudar ${plural(c.nomes.length, 'horário', 'horários')} de dia` : `Confirmação para ${plural(c.nomes.length, pal.pessoa, pal.pessoas)}`;
    default: return '';
  }
}
const TEMA: Record<string, string> = { entrou: 'Quanto entrou', saiu: 'Quanto saiu', deve: 'Quem está devendo', confirmar: 'Quem falta confirmar', faltou: 'Quem faltou', atendidos: 'Quantos foram atendidos', livre: 'Tem horário livre', esperando: 'Quem espera', acabando: 'O que está acabando no estoque', quem_vem: 'Quem vem', proximo: 'Quem é o próximo paciente', repasse: 'Quanto de repasse' };
function emPalavras(p: { tema: string; de: Dia; ate: Dia; quem?: string }): string {
  const d = p.de.split('-');
  return `${TEMA[p.tema] ?? ''} ${p.de === p.ate ? `${d[2]}/${d[1]}` : p.de.slice(0, 7) === sessao.hoje.slice(0, 7) ? 'neste mês' : 'mes passado'}${p.quem ? ` com ${p.quem}` : ''}?`;
}
