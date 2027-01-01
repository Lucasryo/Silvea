<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { busca, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { diaCheio, diaCurto, partes, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Lista } from '../nucleo/tipos';
  import Data from '../pecas/novas/Data.svelte';
  import { ficouCom, FUSO, mudaPlano, pagou, type Vai } from './dados';
  import type { Movimento, TipoMovimento } from './empresa';
  import EscolhePlano from './EscolhePlano.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { posso } from './posso.svelte';

  /** Quanto esta clínica paga, o combinado com ela e como esse valor mudou desde que chegou. */
  interface Props { c: ClinicaDaPlataforma; planos: Plano[]; vai: Vai; ocupado: boolean; /** Chega com o desconto já aberto. */ desconta_ja?: boolean; onmudou: (c: ClinicaDaPlataforma) => void }
  type Desconto = NonNullable<ClinicaDaPlataforma['desconto']>;
  const { c, planos, vai, ocupado, desconta_ja = false, onmudou }: Props = $props();
  const UM: Record<TipoMovimento, string> = { nova: 'Começou a pagar', voltou: 'Voltou', cresceu: 'Passou a pagar mais', encolheu: 'Passou a pagar menos', perdida: 'Deixou de pagar' };
  const manda = $derived(posso('cobranca'));
  /** O campo que se abre leva o foco: o botão que o abriu some, e quem usa o teclado ficaria sem lugar. */
  const foca = (n: HTMLElement): void => n.focus();
  const doPlano = $derived(planos.find((p) => p.id === c.plano.id)?.preco ?? 0);
  const peloPlano = $derived(c.valor ?? doPlano);
  /** Com as pessoas a mais, que têm preço à parte: combinar outro valor não mexe nelas. */
  /** Paga no cartão, no dia em que assinou: o dia do contrato não vale para ela, e o valor de lá só muda em Assinaturas. */
  const sozinha = $derived(!!c.em_dia?.sozinha);
  const deAntes = $derived(c.de_antes ? ficouCom(c.de_antes) : '');
  /** Só guarda o preço, e o cartão cobra o que ela assinou: passar para o plano de agora não mudaria nada. */
  const soOPreco = $derived(sozinha && !!c.de_antes && !c.de_antes.leva.length && !Object.keys(c.de_antes.limites).length);
  const cheio = $derived(peloPlano + c.a_mais_valor);
  const hoje = partes(Date.now(), FUSO).dia;
  const ACERTE = 'O cartão continua no valor antigo até você acertar em Assinaturas.';
  const aumento = $derived(c.em_dia?.aumento ?? null);
  /** Quem já paga sobe com 30 dias de aviso, como dizem os termos. Até lá, vale o preço de agora. */
  const sobeDepois = (v: number): boolean => !sozinha && !!c.em_dia?.mes && v + c.a_mais_valor > cheio;
  let preco = $state<string | null>(null);
  let dia = $state(10);
  async function combina(): Promise<void> {
    const v = preco!.trim() ? leReais(preco!) : doPlano;
    if (v === null) return void avisos.ruim('Escreva o valor só com números.');
    if (c.desconto && v + c.a_mais_valor < c.desconto.valor) return void avisos.ruim(`O desconto de ${reais(c.desconto.valor)} é maior do que essa mensalidade. Tire o desconto antes.`);
    if (await vai({ valor: v === doPlano ? -1 : v, dia_vence: dia }, `${c.nome}: ${reais(v + c.a_mais_valor)} por mês${sozinha ? `. ${ACERTE}` : sobeDepois(v) ? `, a partir de ${diaCurto(somaDias(hoje, 30))}. A gerência foi avisada.` : `, no dia ${dia}.`}`, { valor: c.valor ?? -1, dia_vence: c.dia_vence })) preco = null;
  }
  const mov = new Fonte<Lista<Movimento>>(() => `/plataforma/financeiro/movimentos${busca({ clinica: c.id })}`);
  onMount(() => void mov.olha());
  // svelte-ignore state_referenced_locally
  let dando = $state(desconta_ja && !c.desconto);
  const dia_pago = $derived(pagou(c, hoje));
  /** O plano escolhido, que só vale depois de ler o que muda. */
  let novo = $state<string | null>(null);
  const efeito = $derived(novo ? mudaPlano(c, planos, novo) : null);
  let menos = $state('');
  let ate = $state<Dia>(somaDias(hoje, 90));
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  async function desconta(d: Desconto | null, volta = true): Promise<void> {
    const antes = c.desconto ?? null;
    indo = true;
    erro = '';
    try {
      const n = d ? await pede<ClinicaDaPlataforma>('POST', `/plataforma/clinicas/${c.id}/desconto`, { versao: c.versao, ...d }, { repete: false }) : await pede<ClinicaDaPlataforma>('DELETE', `/plataforma/clinicas/${c.id}/desconto${busca({ versao: c.versao })}`, undefined, { repete: false });
      if (n?.id) onmudou(n);
      dando = false;
      avisos.mostra(`${d ? `${reais(d.valor)} a menos por mês${d.ate ? `, até ${diaCheio(d.ate)}` : ''}.` : 'Desconto tirado.'}${sozinha ? ` ${ACERTE}` : ''}`, volta ? () => void desconta(antes, false) : undefined);
      void mov.olha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  function manda_desconto(e: SubmitEvent): void {
    e.preventDefault();
    const v = leReais(menos);
    if (!v || v > cheio) return void (erro = `Escreva um valor até ${reais(cheio)}.`);
    void desconta({ valor: v, ate, motivo: motivo.trim() });
  }
  const itens = $derived((mov.v?.itens ?? []).filter((m) => m.clinica.id === c.id));
</script>

<div class="tudo">
  <section>
    <p class="paga">Paga {reais(c.desconto ? cheio - c.desconto.valor : cheio)} por mês{sozinha ? '' : `, no dia ${c.dia_vence}`}. <span class={['etiqueta', dia_pago.tom]}>{dia_pago.t}</span></p>
    <p class="apoio">{c.valor === null ? `É o preço do plano ${c.plano.nome}.` : `${c.de_antes?.valor ? 'É o preço que o plano tinha quando ela entrou.' : 'Valor combinado.'} O plano ${c.plano.nome} custa ${reais(doPlano)}.`}{#if c.a_mais}{' '}{plural(c.a_mais, 'pessoa', 'pessoas')} a mais {c.a_mais === 1 ? 'soma' : 'somam'} {reais(c.a_mais_valor)}.{/if}{#if c.desconto}{' '}Já com {reais(c.desconto.valor)} de desconto{c.desconto.ate ? ` até ${diaCheio(c.desconto.ate)}` : ''}: {c.desconto.motivo}{/if}</p>
    {#if aumento}<p class="apoio"><b>Passa a {reais(aumento.para)} em {diaCheio(aumento.em)}.</b> {aumento.avisados ? 'A gerência recebeu o aviso por e-mail.' : 'Ninguém de lá confirmou o e-mail: avise por telefone ou WhatsApp.'} Para desistir, combine o valor de agora.</p>{/if}
    {#if sozinha}<p class="apoio">Quem cobra é o Stripe. Se mudar o valor aqui, acerte também em <a href="#assinaturas">Assinaturas</a>.</p>{/if}
    {#if manda && preco === null && !dando}<div class="linha quebra"><button class="bt" onclick={() => { preco = noCampo(peloPlano); dia = c.dia_vence; }}>Combinar outro valor</button>{#if c.desconto}<button class="bt" disabled={indo} onclick={() => desconta(null)}>Tirar o desconto</button>{:else}<button class="bt" onclick={() => { menos = motivo = erro = ''; dando = true; }}>Dar desconto por um tempo</button>{/if}<a class="bt solto" href="#cobranca">Ver as mensalidades</a></div>{/if}
    {#if preco !== null}<form class="pilha caixa surge" onsubmit={(e) => { e.preventDefault(); void combina(); }}><div class="par"><label class="campo"><span>{c.a_mais ? 'Só o plano, por mês' : 'Por mês'}</span><input class="entrada" inputmode="decimal" data-foco {@attach foca} bind:value={preco} /></label>{#if !sozinha}<label class="campo"><span>Vence no dia</span><input class="entrada" type="number" min="1" max="28" required bind:value={dia} /></label>{/if}</div>{#if sobeDepois(leReais(preco) ?? 0)}<p class="apoio" role="status">Subir pede 30 dias de aviso. A gerência recebe um e-mail agora, e o preço novo vale a partir de {diaCurto(somaDias(hoje, 30))}.</p>{/if}<div class="linha quebra"><button class="bt tinta" disabled={ocupado}>Guardar</button>{#if c.valor !== null}<button type="button" class="bt" onclick={() => (preco = noCampo(doPlano))}>Preço do plano</button>{/if}<button type="button" class="bt solto" onclick={() => (preco = null)}>Desistir</button></div></form>{/if}
    {#if dando}<form class="pilha caixa surge" onsubmit={manda_desconto}><div class="par"><label class="campo"><span>Quanto a menos por mês</span><input class="entrada" inputmode="decimal" required data-foco {@attach foca} bind:value={menos} /></label><div class="campo"><span>Até quando</span><Data nome="Último dia do desconto" valor={ate} min={hoje} curto onmuda={(d) => (ate = d)} /></div></div><label class="campo"><span>Por quê</span><input class="entrada" required minlength="3" maxlength="200" bind:value={motivo} /></label>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<div class="linha"><button class="bt tinta" disabled={indo}>Dar o desconto</button><button type="button" class="bt solto" onclick={() => (dando = false)}>Desistir</button><small class="apoio">Acaba sozinho no dia, também no cartão de quem assina.</small></div></form>{/if}
  </section>
  <section><h2>Plano</h2><EscolhePlano {planos} valor={novo ?? c.plano.id} atual={c.plano.id} usuarios={c.usuarios} a_mais={c.a_mais} leva={c.de_antes?.leva_ids} parado={ocupado || !manda} troca onmuda={(p) => (novo = p === c.plano.id ? null : p)} />
    {#if deAntes}<p class="antes"><span>O plano mudou, e ela continua com o que tinha: {deAntes}.</span>{#if manda && !soOPreco}<button class="bt" disabled={ocupado} onclick={() => vai({ segue_o_plano: true }, `${c.nome} agora segue o plano ${c.plano.nome} como ele está.`, null)}>Passar para o plano de agora</button>{/if}</p>{/if}
    {#if efeito}<div class="pilha caixa surge" role="group" aria-label="O que muda no plano"><ul class="muda">{#each efeito.linhas as l (l)}<li>{l}</li>{/each}</ul><div class="linha quebra"><button class="bt tinta" disabled={ocupado} onclick={async () => { if (await vai({ plano: novo! }, `${c.nome} agora está no plano ${efeito.nome}.`, c.de_antes ? null : { plano: c.plano.id })) novo = null; }}>Mudar para {efeito.nome}</button><button class="bt solto" onclick={() => (novo = null)}>Deixar como está</button></div></div>{/if}</section>
  <section><h2>Como o valor mudou</h2>
    {#if itens.length}<ol>{#each itens as m, i (m.id ?? i)}<li><time>{diaCurto(partes(m.quando, FUSO).dia)}</time><span class="cresce">{UM[m.tipo]}{m.motivo ? `. ${m.motivo}` : ''}</span><b>{m.de ? `${reais(m.de)} para ` : ''}{reais(m.para ?? 0)}</b></li>{/each}</ol>
    {:else if mov.v}<p class="apoio">O valor não mudou este mês.</p>{:else if mov.erro}<p class="erro" role="alert">{mov.erro} <button class="bt link" onclick={mov.olha}>Tentar de novo</button></p>{/if}
  </section>
</div>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
  }
  h2 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  .muda {
    display: grid;
    gap: 6px;
  }
  .paga {
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.025em;
  }
  section > .linha {
    margin-top: 12px;
  }
  .caixa {
    margin-top: 12px;
    padding: 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .par {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  li {
    display: flex;
    gap: 14px;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  time {
    width: 64px;
    flex: none;
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
    text-align: right;
  }
  .antes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
    margin-top: 10px;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .antes span {
    flex: 1 1 240px;
  }
  .muda li {
    padding: 0;
    border: 0;
  }
</style>
