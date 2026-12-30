<script lang="ts">
  import { posso } from './posso.svelte';
  import { onMount, tick } from 'svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import Chave from '../modulos/Chave.svelte';
  import { GRUPOS } from '../modulos/regra';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { lista, plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { slugDe } from './dados';
  import { difere, noSite, pessoasNoSite } from './noSite';
  import { seAdministra, type Recurso } from './recursos';

  /** O preço, o limite e o que o plano leva. Tirar um recurso mostra antes quais clínicas o perdem. */
  interface Props { p: Plano | null; planos: Plano[]; suas: ClinicaDaPlataforma[]; de: Origem; onfecha: () => void; onplano: (p: Plano) => void }
  const { p, planos, suas, de, onfecha, onplano }: Props = $props();
  // svelte-ignore state_referenced_locally
  let nome = $state(p?.nome ?? '');
  // svelte-ignore state_referenced_locally
  let preco = $state(noCampo(p?.preco ?? null));
  // svelte-ignore state_referenced_locally
  let ate = $state(p?.usuarios_ate?.toString() ?? '');
  // svelte-ignore state_referenced_locally
  let pessoa = $state(noCampo(p?.pessoa_a_mais ?? null));
  // svelte-ignore state_referenced_locally
  let fora = $state<string[]>([...(p?.fora ?? [])]);
  let todos = $state.raw<Recurso[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  onMount(() => {
    le<{ itens: Recurso[] }>('/plataforma/recursos').then((r) => (todos = r.itens.filter(seAdministra)), (e: unknown) => (erro = recado(e)));
  });
  const manda = $derived(posso('cobranca'));
  const v = $derived(leReais(preco));
  const n = $derived(ate.trim() ? Number(ate) : null);
  /** Sem limite de pessoas não há o que vender a mais: o campo some, e o valor vai vazio. */
  const mais = $derived(n === null || !pessoa.trim() ? null : leReais(pessoa));
  const maisRuim = $derived(n !== null && pessoa.trim() !== '' && !mais);
  const saem = $derived(fora.filter((m) => !p?.fora.includes(m)));
  const entram = $derived(p?.fora.filter((m) => !fora.includes(m)) ?? []);
  const igual = $derived(p && nome.trim() === p.nome && v === p.preco && n === p.usuarios_ate && mais === p.pessoa_a_mais && !saem.length && !entram.length);
  const nomes = (ids: string[]): string => lista(ids.map((m) => todos?.find((r) => r.id === m)?.nome ?? m));
  // svelte-ignore state_referenced_locally
  const site = p && noSite(p.id);
  const foge = $derived(p && difere({ id: p.id, fora, usuarios_ate: n }));
  const fogem = $derived(foge ? [...foge.falta, ...foge.sobra] : []);
  /** Só os que fogem do site. A lista para no toque: a linha que se acerta continua à vista. Plano que já chega diferente abre neles. */
  let so = $state.raw<string[] | null>(null);
  // svelte-ignore state_referenced_locally
  if (fogem.length) so = fogem;
  let guardar = $state<HTMLButtonElement>();
  function comoNoSite(): void {
    so = fogem;
    fora = [...site!.fora];
    ate = site!.ate?.toString() ?? '';
    // O botão tocado some: quem está no teclado segue para o que falta fazer.
    void tick().then(() => guardar?.focus({ preventScroll: true }));
  }
  const grupos = $derived(GRUPOS.map((g) => ({ ...g, m: (todos ?? []).filter((r) => r.grupo === g.v && (!so || so.includes(r.id))) })).filter((g) => g.m.length));
  const vira = (id: string): void => void (fora = fora.includes(id) ? fora.filter((x) => x !== id) : [...fora, id]);
  const poe = (id: string, c: Omit<Plano, 'id'>): Promise<Plano> => pede<Plano>('PUT', `/plataforma/planos/${id}`, c, { repete: false });
  async function guarda(fecha: () => void): Promise<void> {
    const id = p?.id ?? slugDe(nome);
    if (!p && planos.some((x) => x.id === id)) return void (erro = 'Já existe um plano com este nome.');
    indo = true;
    erro = '';
    try {
      const g = await poe(id, { versao: p?.versao ?? 0, nome: nome.trim(), preco: v!, usuarios_ate: n, pessoa_a_mais: mais, fora });
      onplano(g);
      fecha();
      avisos.mostra(p ? `Plano ${g.nome} mudado${difere(g) ? ', e agora é diferente do site' : difere(p) ? ', e igual ao site de novo' : ''}.` : `Plano ${g.nome} criado.`, p ? () => void poe(id, { ...p, versao: g.versao }).then(onplano, (e: unknown) => avisos.ruim(recado(e))) : undefined);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#snippet marca(id: string)}{#if foge?.falta.includes(id)}<small class="foge">O site não avisa que falta.</small>{:else if foge?.sobra.includes(id)}<small class="foge">O site diz que não vem.</small>{/if}{/snippet}

<Pop capa="preco" titulo={p ? `Plano ${p.nome}` : 'Plano novo'} sub={p ? (suas.length ? `${plural(suas.length, 'clínica está nele', 'clínicas estão nele')}. ${manda ? 'A mudança vale para todas, na hora.' : ''}` : 'Nenhuma clínica está nele.') : 'Depois é só escolher na ficha da clínica.'} tipo="gaveta" {de} largura={520} {onfecha}>
  {#snippet children(fecha)}
    <form id="plano" onsubmit={(e) => { e.preventDefault(); void guarda(fecha); }}>
      {#if manda}
        <div class="pilha">
          <label class="campo"><span>Nome</span><input class="entrada" required minlength="2" maxlength="40" data-foco bind:value={nome} /></label>
          <div class="par"><label class="campo"><span>Preço por mês</span><input class="entrada" inputmode="decimal" required bind:value={preco} /></label><label class="campo"><span>Até quantas pessoas</span><input class="entrada" inputmode="numeric" pattern="[0-9]*" placeholder="Sem limite" bind:value={ate} />{#if foge?.pessoas}<small class="foge">{pessoasNoSite(site!)}.</small>{/if}</label></div>
          {#if n !== null}<label class="campo surge"><span>Pessoa a mais, por mês</span><input class="entrada" inputmode="decimal" placeholder="Não vende" aria-invalid={maisRuim ? 'true' : undefined} aria-describedby="diz-pessoa" bind:value={pessoa} /><small id="diz-pessoa" class={{ foge: maisRuim }}>{maisRuim ? 'Escreva só o valor, como 80 ou 80,50. Vazio é não vender.' : 'Vazio, a clínica que encher só cresce trocando de plano. Quem já comprou continua no preço do dia da compra.'}</small></label>{/if}
          <p class="apoio">Quem tem valor combinado na ficha continua pagando o combinado.</p>
        </div>
      {:else if p}<dl><div><dt>Preço por mês</dt><dd>{reais(p.preco)}</dd></div><div><dt>Pessoas</dt><dd>{p.usuarios_ate === null ? 'Sem limite' : `Até ${p.usuarios_ate}`}{#if foge?.pessoas}<small class="foge">{pessoasNoSite(site!)}.</small>{/if}</dd></div>{#if p.usuarios_ate !== null}<div><dt>Pessoa a mais, por mês</dt><dd>{p.pessoa_a_mais === null ? 'Não vende' : reais(p.pessoa_a_mais)}</dd></div>{/if}</dl>{/if}
      <h2>O que o plano leva</h2>
      {#if !todos}{#if !erro}<Osso n={6} />{/if}
      {:else}
        {#if site}
          <div class="site" role="status">
            {#if so || fogem.length}<button class="pilula" type="button" aria-pressed={!!so} onclick={() => (so = so ? null : fogem)}>{fogem.length ? plural(fogem.length, 'diferente do site', 'diferentes do site') : 'Só o que mudou'}</button>{/if}
            <span class="cresce apoio">{foge ? '' : 'Igual à página de planos do site.'}</span>
            {#if foge && manda}<button class="bt" type="button" aria-label="Deixar igual ao site" onclick={comoNoSite}>Deixar igual<span class="longo">&nbsp;ao site</span></button>{/if}
          </div>
        {/if}
        {#each grupos as g (g.v)}<h3>{g.t}</h3>{#each g.m as r (r.id)}{const leva = $derived(!fora.includes(r.id))}<div class={['um', { sai: !leva }]}><span class="cresce"><b>{r.nome}</b><small>{r.texto}</small>{@render marca(r.id)}</span>{#if manda}<Chave nome={r.nome} on={leva} onmuda={() => vira(r.id)} />{:else}<span class="etiqueta">{leva ? 'Leva' : 'Não leva'}</span>{/if}</div>{/each}{/each}
      {/if}
    </form>
  {/snippet}
  {#snippet pe()}
    <div class="pe">
      {#if suas.length && (saem.length || entram.length)}<p class="surge"><b>{lista([...suas.slice(0, 3).map((c) => c.nome), ...(suas.length > 3 ? [`mais ${suas.length - 3}`] : [])])}</b> {[saem.length && `${suas.length > 1 ? 'perdem' : 'perde'} ${nomes(saem)}`, entram.length && `${suas.length > 1 ? 'ganham' : 'ganha'} ${nomes(entram)}`].filter(Boolean).join(', e ')}, na hora.{saem.length ? ' O que já foi feito fica guardado, e quem ganhou à parte continua com ele.' : ''}</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if manda}<button bind:this={guardar} class="bt tinta todo" form="plano" disabled={indo || igual || v === null || maisRuim || nome.trim().length < 2}>{p ? 'Guardar o plano' : 'Criar o plano'}</button>{:else}<p class="apoio">Quem muda plano é o financeiro ou quem é dono.</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .par {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
    gap: 12px;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    margin: 0;
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd {
    margin: 0;
    font-weight: 600;
  }
  h2 {
    margin-top: 22px;
    font-size: 15px;
    font-weight: 600;
  }
  h3 {
    padding: 14px 0 4px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
  }
  /* Fica à vista enquanto a lista corre, e tem sempre a mesma altura: a chave tocada não foge do dedo. */
  .site {
    position: sticky;
    /* O miolo da janela tem 13px de respiro em cima, e a lista não pode aparecer por ali. */
    top: -13px;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: calc(var(--alvo) + 12px);
    border-bottom: 1px solid var(--linha);
    background: var(--papel);
  }
  .um {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    padding: 6px 0;
    border-bottom: 1px solid var(--linha);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 550;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .foge {
    color: var(--atencao);
    font-weight: 500;
  }
  .sai :is(b, small:not(.foge)) {
    color: var(--tinta-3);
  }
  .pe {
    display: grid;
    gap: 10px;
    width: 100%;
  }
  .pe b {
    display: inline;
  }
  .site .bt {
    gap: 0;
  }
  @media (max-width: 420px) {
    .longo {
      display: none;
    }
  }
</style>
