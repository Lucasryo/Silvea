<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import type { DadosRegra, Regra, Regras } from '../gestao/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Trecho from '../pecas/Trecho.svelte';
  import { AREAS, comLimite, dizLimite } from './frase';
  import PopPeca from './PopPeca.svelte';

  /** A regra aberta: cada trecho se troca, e embaixo dela está o que aconteceria hoje, antes de guardar. */
  interface Props { regra: Regra | null; pecas: Regras['pecas']; numero: number; onpronto: (r: Regra, nova: boolean) => void; onvelha: () => void; onsai: () => void }
  const { regra, pecas, numero, onpronto, onvelha, onsai }: Props = $props();
  type Corpo = Pick<DadosRegra, 'quando' | 'limite' | 'acao' | 'exceto' | 'profissional_id'>;
  const so = (r: Corpo): Corpo => ({ quando: r.quando, limite: r.limite, acao: r.acao, exceto: r.exceto, profissional_id: r.profissional_id });
  // svelte-ignore state_referenced_locally
  let d = $state<Corpo>(regra ? so(regra) : { quando: 'espera', limite: 20, acao: 'quem', exceto: null, profissional_id: null });
  const q = $derived(pecas.quando.find((x) => x.id === d.quando)!);
  const acao = $derived(pecas.acoes.find((x) => x.id === d.acao));
  const exceto = $derived(pecas.exceto.find((x) => x.id === d.exceto));
  const mudou = $derived(!regra || JSON.stringify(so(regra)) !== JSON.stringify(d));
  type Parte = 'quando' | 'limite' | 'acao' | 'exceto' | 'quem';
  let pop = $state.raw<{ q: Parte | 'historia'; de: Origem } | null>(null);
  let erro = $state('');
  let indo = $state(false);
  type Teste = { frase: string; cumpre: boolean; de_hoje: boolean; casos: { caso: string; acontece: boolean; porque: string }[] };
  let teste = $state.raw<Teste | null>(null);
  let excecao = $state(false);
  let valor = $state<number | null>(null);
  let id = uuid7();

  function escolheQuando(x: string | null): void {
    const n = pecas.quando.find((p) => p.id === x)!;
    d.quando = n.id;
    d.limite = n.faixa?.inicial ?? null;
    // Só fica o que combina: peça de outra área sai junto.
    if (!acao?.areas.includes(n.area)) d.acao = pecas.acoes.find((a) => a.areas.includes(n.area))!.id;
    if (exceto && !exceto.areas.includes(n.area)) d.exceto = null;
    valor = null;
  }
  let vez = 0;
  $effect(() => {
    const corpo = { ...$state.snapshot(d), ...((valor !== null || excecao) && { caso: { valor: valor ?? (d.limite ?? 0) + (q.faixa?.passo ?? 0), excecao } }) };
    const meu = ++vez;
    const t = setTimeout(() => {
      pede<Teste>('POST', '/regras/testar', corpo).then((r) => { if (meu === vez) teste = r; }, () => { if (meu === vez) teste = null; });
    }, 180);
    return () => clearTimeout(t);
  });
  async function guarda(): Promise<void> {
    indo = true;
    erro = '';
    try {
      const antes = regra && so(regra);
      const r = regra ? await pede<Regra>('PATCH', `/regras/${regra.id}`, { versao: regra.versao, ...d }) : await pede<Regra>('POST', '/regras', { id, ...d }, { repete: true });
      onpronto(r, !regra);
      avisos.mostra(regra ? 'Regra mudada.' : 'Regra criada e ligada.', () => void pede<Regra>('PATCH', `/regras/${r.id}`, { versao: r.versao, ...(antes ?? { ligada: false }) }).then((n) => onpronto(n, false), (e: unknown) => avisos.ruim(recado(e))));
      id = uuid7();
    } catch (e) {
      if (ehErro(e, 'versao_antiga')) onvelha();
      erro = recado(e);
    }
    indo = false;
  }
  onMount(() => void agenda.pronta);
  const quem = $derived(d.profissional_id ? `os pacientes de ${agenda.prof(d.profissional_id)?.curto ?? 'um profissional'}` : 'todos os pacientes');
  const area = (v: string): string => AREAS.find((a) => a.v === v)?.t ?? '';
  const abre = (x: Parte | 'historia') => (e: Event): void => void (pop = { q: x, de: origemDe(e) });
  function voltaPara(x: DadosRegra): void {
    d = so(x);
  }
</script>

<section class="painel" aria-label={regra ? `Regra ${numero}` : 'Regra nova'}>
  <div class="linha larga"><span class="apoio">{regra ? `Regra ${numero}` : 'Regra nova'}</span>
    <span class="linha">{#if regra && regra.historico.length > 1}<button class="bt solto" onclick={abre('historia')}><Icone nome="historia" t={16} />Versão {regra.versao}</button>{/if}<button class="bt solto so fecha" aria-label="Fechar" onclick={onsai}><Icone nome="x" t={18} /></button></span></div>
  <p class="frase">Quando <Trecho onabre={abre('quando')}>{comLimite(q, d.limite)}</Trecho>, <Trecho onabre={abre('acao')}>{acao?.texto}</Trecho>, {exceto ? 'exceto se ' : ''}<Trecho fraco={!exceto} onabre={abre('exceto')}>{exceto?.texto ?? 'sem exceção'}</Trecho>, para <Trecho onabre={abre('quem')}>{quem}</Trecho>.</p>
  {#if q.faixa && d.limite !== null}
    {const f = $derived(q.faixa)}
    <div class="numero"><span>{f.nome}</span><Passo nome={f.nome} texto={dizLimite(q.id, d.limite)} menos={d.limite > f.min} mais={d.limite < f.max} onmenos={() => (d.limite = Math.max(f.min, d.limite! - f.passo))} onmais={() => (d.limite = Math.min(f.max, d.limite! + f.passo))} /></div>
  {/if}
  <div class="teste">
    <div class="linha larga"><h3>{teste?.de_hoje ? 'Na agenda de hoje' : 'Num caso assim'}</h3><small>Nada é enviado nem gravado</small></div>
    {#if exceto}<div class="linha"><button class="pilula" aria-pressed={!excecao} onclick={() => (excecao = false)}>Caso comum</button><button class="pilula" aria-pressed={excecao} onclick={() => (excecao = true)}>{exceto.sim.replace(/\.$/, '')}</button></div>{/if}
    {#if teste}
      {#if teste.casos.length}
        <ul>{#each teste.casos as c, i (i)}<li class={['surge', { sim: c.acontece }]}><i><Icone nome={c.acontece ? 'certo' : 'menos'} t={15} /></i><span><b>{c.caso}</b>{c.porque}</span></li>{/each}</ul>
      {:else}<p class="apoio">Hoje ninguém cairia nesta regra. {#if !excecao}<button class="trecho" onclick={() => (valor = (d.limite ?? 0) + (q.faixa?.passo ?? 1))}>Ver um caso inventado</button>{/if}</p>{/if}
      {#if !teste.cumpre}<p class="aviso"><Icone nome="relogio" t={18} /><span>Esta regra fica escrita, e nenhuma tela obedece a ela ainda.</span></p>{/if}
    {/if}
  </div>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if mudou}<div class="linha surge"><button class="bt tinta cresce" disabled={indo} onclick={guarda}>{regra ? 'Guardar a mudança' : 'Criar a regra'}</button>{#if regra}<button class="bt" onclick={() => (d = so(regra))}>Voltar</button>{/if}</div>{/if}
</section>

{#if pop?.q === 'quando'}<PopPeca titulo="Quando acontecer" de={pop.de} valor={d.quando} opcoes={AREAS.flatMap((a) => pecas.quando.filter((x) => x.area === a.v).map((x) => ({ id: x.id, texto: alta(x.texto), grupo: area(x.area), miudo: x.cumpre ? undefined : 'ainda sem efeito' })))} onfecha={() => (pop = null)} onescolhe={escolheQuando} />
{:else if pop?.q === 'acao'}<PopPeca titulo="O sistema vai" de={pop.de} valor={d.acao} opcoes={pecas.acoes.filter((a) => a.areas.includes(q.area)).map((a) => ({ id: a.id, texto: alta(a.texto), miudo: a.fez }))} onfecha={() => (pop = null)} onescolhe={(x) => (d.acao = x!)} />
{:else if pop?.q === 'exceto'}<PopPeca titulo="Exceto se" de={pop.de} valor={d.exceto} opcoes={[{ id: null, texto: 'Sem exceção' }, ...pecas.exceto.filter((a) => a.areas.includes(q.area)).map((a) => ({ id: a.id, texto: alta(a.texto) }))]} onfecha={() => (pop = null)} onescolhe={(x) => { d.exceto = x; excecao = false; }} />
{:else if pop?.q === 'quem'}<PopPeca titulo="Vale para" de={pop.de} valor={d.profissional_id} opcoes={[{ id: null, texto: 'Todos os pacientes' }, ...agenda.profissionais.map((p) => ({ id: p.id as string | null, texto: `Os pacientes de ${p.nome}` }))]} onfecha={() => (pop = null)} onescolhe={(x) => (d.profissional_id = x as Id | null)} />
{:else if pop?.q === 'historia' && regra}
  <Pop titulo="Como já foi" sub="Voltar põe a frase na tela. Só vale quando você guardar." de={pop.de} largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<ol>{#each [...regra.historico].reverse() as v (v.versao)}{const vq = $derived(pecas.quando.find((x) => x.id === v.dados.quando))}<li><div class="cresce"><b>{v.quem}, {diaFalado(partes(v.quando, sessao.fuso).dia, sessao.hoje)} às {horaDe(v.quando, sessao.fuso)}</b><span>{vq ? comLimite(vq, v.dados.limite) : ''}, {pecas.acoes.find((x) => x.id === v.dados.acao)?.texto}{v.dados.ligada ? '' : ' (desligada)'}</span></div>{#if v.versao !== regra.versao}<button class="bt" onclick={() => { voltaPara(v.dados); fecha(); }}>Voltar</button>{:else}<span class="etiqueta cor">agora</span>{/if}</li>{/each}</ol>{/snippet}
  </Pop>
{/if}

<style>
  .painel {
    display: grid;
    gap: 18px;
    padding: 18px 22px 22px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .linha .bt.solto {
    font-size: 13px;
  }
  .fecha {
    margin-right: -10px;
  }
  .frase {
    font-size: 18px;
    font-weight: 500;
    line-height: 1.75;
    letter-spacing: -0.02em;
  }
  .numero {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .numero :global(.passo) {
    background: #fff;
  }
  .teste {
    display: grid;
    gap: 12px;
    padding-top: 16px;
    border-top: 1px solid var(--linha-forte);
  }
  h3 {
    font-size: 14px;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .teste .pilula {
    background: #fff;
  }
  .teste .pilula[aria-pressed='true'] {
    background: var(--suave);
  }
  ul li {
    display: flex;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--r);
    background: #fff;
  }
  ul li + li {
    margin-top: 6px;
  }
  ul li.sim {
    background: var(--feito-suave);
  }
  ul i {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    flex: none;
    border-radius: 50%;
    background: var(--linha);
  }
  .sim i {
    background: var(--feito);
    color: #fff;
  }
  b {
    display: block;
    font-weight: 600;
  }
  .aviso {
    display: flex;
    gap: 10px;
    font-size: 13px;
    color: var(--tinta-2);
  }
  ol li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 0;
    border-bottom: 1px solid var(--linha);
  }
  ol span {
    font-size: 13px;
  }
</style>
