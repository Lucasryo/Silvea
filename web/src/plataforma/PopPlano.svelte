<script lang="ts">
  import { posso } from './posso.svelte';
  import { onMount } from 'svelte';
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
  import Segmento from '../pecas/Segmento.svelte';
  import { slugDe } from './dados';
  import { cartaoDe, doSite } from './noSite';
  import { paraQuem } from '../../ferramentas/site-planos.mjs';
  import { seAdministra, type Recurso } from './recursos';

  /** O preço, o limite e o que o plano leva, com o cartão do site ao vivo. Tirar um recurso mostra antes quais clínicas o perdem. */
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
  // svelte-ignore state_referenced_locally
  let para = $state(p?.para ?? '');
  // svelte-ignore state_referenced_locally
  let resolve = $state(p?.resolve ?? '');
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
  const igual = $derived(p && nome.trim() === p.nome && v === p.preco && n === p.usuarios_ate && mais === p.pessoa_a_mais && para.trim() === (p.para ?? '') && resolve.trim() === (p.resolve ?? '') && !saem.length && !entram.length);
  const elas = $derived(lista([...suas.slice(0, 3).map((c) => c.nome), ...(suas.length > 3 ? [`mais ${suas.length - 3}`] : [])]));
  const nomes = (ids: string[]): string => lista(ids.map((m) => todos?.find((r) => r.id === m)?.nome ?? m));
  /** Como o plano fica no site com o que está escrito agora, ao lado dos outros que já estão lá. */
  const vizinhos = $derived.by(() => {
    if (!p?.no_site) return [];
    const agora: Plano = { ...p, nome: nome.trim() || p.nome, preco: v ?? 0, usuarios_ate: n, pessoa_a_mais: mais, fora, para: para.trim() || null, resolve: resolve.trim() || null };
    return doSite(planos.map((x) => (x.id === p.id ? agora : x))).map(cartaoDe);
  });
  /** Quem já está no plano fica com o que tinha, a não ser que se diga o contrário. Só se pergunta quando alguém perderia. */
  let quem = $state<'fica' | 'muda'>('fica');
  const menos = $derived(!!p && !!suas.length && (!!saem.length || (n !== null && (p.usuarios_ate === null || n < p.usuarios_ate)) || (p.preco > 0 && (v ?? 0) > p.preco)));
  const grupos = $derived(GRUPOS.map((g) => ({ ...g, m: (todos ?? []).filter((r) => r.grupo === g.v) })).filter((g) => g.m.length));
  /** O que precisa de outro sai junto com ele, e volta trazendo o outro. O servidor faz a mesma conta. */
  const sobe = (id: string): string[] => { const d = todos?.find((r) => r.id === id)?.depende; return d ? [id, ...sobe(d)] : [id]; };
  const vira = (id: string): void => void (fora = fora.includes(id) ? fora.filter((x) => !sobe(id).includes(x)) : [...fora, ...(todos ?? []).map((r) => r.id).filter((x) => !fora.includes(x) && sobe(x).includes(id))]);
  type Escrito = Pick<Plano, 'versao' | 'nome' | 'preco' | 'usuarios_ate' | 'pessoa_a_mais' | 'fora'> & { para: string; resolve: string; quem_ja_esta: 'fica' | 'muda' | 'segue' };
  /** `desfaz` falso: a mudança apagou o que alguma clínica guardava, e o Desfazer não devolveria. */
  const poe = (id: string, c: Escrito): Promise<Plano & { desfaz?: boolean; /** Quantas clínicas receberam o aviso do preço que sobe. */ avisadas?: number }> => pede('PUT', `/plataforma/planos/${id}`, c, { repete: false });
  async function guarda(fecha: () => void): Promise<void> {
    const id = p?.id ?? slugDe(nome);
    // O Desfazer se toca com a janela já fechada, e aí `p` não existe mais.
    const era = p;
    if (!p && planos.some((x) => x.id === id)) return void (erro = 'Já existe um plano com este nome.');
    indo = true;
    erro = '';
    try {
      const g = await poe(id, { versao: p?.versao ?? 0, nome: nome.trim(), preco: v!, usuarios_ate: n, pessoa_a_mais: mais, fora, para: para.trim(), resolve: resolve.trim(), quem_ja_esta: menos ? quem : 'fica' });
      onplano(g);
      fecha();
      const volta = era && g.desfaz !== false;
      avisos.mostra(era ? `Plano ${g.nome} mudado${g.no_site ? ', e o site já mostra' : ''}.${g.avisadas ? ` ${plural(g.avisadas, 'clínica foi avisada', 'clínicas foram avisadas')} do preço, que vale daqui a 30 dias.` : ''}` : `Plano ${g.nome} criado.`, volta ? () => void poe(id, { versao: g.versao, nome: era.nome, preco: era.preco, usuarios_ate: era.usuarios_ate, pessoa_a_mais: era.pessoa_a_mais, fora: era.fora, para: era.para ?? '', resolve: era.resolve ?? '', quem_ja_esta: 'segue' }).then(onplano, (e: unknown) => avisos.ruim(recado(e))) : undefined);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="preco" titulo={p ? `Plano ${p.nome}` : 'Plano novo'} sub={p ? (suas.length ? `${plural(suas.length, 'clínica está nele', 'clínicas estão nele')}. ${manda ? 'O que melhora vale para todas, na hora.' : ''}` : 'Nenhuma clínica está nele.') : 'Nasce fora do site. Para vender por lá, ligue a chave dele em Planos e cupons.'} tipo="gaveta" {de} largura={520} {onfecha}>
  {#snippet children(fecha)}
    <form id="plano" onsubmit={(e) => { e.preventDefault(); void guarda(fecha); }}>
      {#if manda}
        <div class="pilha">
          <label class="campo"><span>Nome</span><input class="entrada" required minlength="2" maxlength="40" data-foco bind:value={nome} /></label>
          <div class="par"><label class="campo"><span>Preço por mês</span><input class="entrada" inputmode="decimal" required bind:value={preco} /></label><label class="campo"><span>Até quantas pessoas</span><input class="entrada" inputmode="numeric" pattern="[0-9]*" placeholder="Sem limite" bind:value={ate} /></label></div>
          {#if n !== null}<label class="campo surge"><span>Pessoa a mais, por mês</span><input class="entrada" inputmode="decimal" placeholder="Não vende" aria-invalid={maisRuim ? 'true' : undefined} aria-describedby="diz-pessoa" bind:value={pessoa} /><small id="diz-pessoa" class={{ foge: maisRuim }}>{maisRuim ? 'Escreva só o valor, como 80 ou 80,50. Vazio é não vender.' : 'Vazio, a clínica que encher só cresce trocando de plano. Quem já comprou continua no preço do dia da compra.'}</small></label>{/if}
          <p class="apoio">Quem tem valor combinado na ficha continua pagando o combinado, e quem assina pelo cartão paga o que assinou até trocar de plano.</p>
          {#if p?.no_site}
            <label class="campo"><span>Para quem é, no site</span><input class="entrada" maxlength="90" placeholder={paraQuem(n)} bind:value={para} /></label>
            <label class="campo"><span>O que resolve, no site</span><input class="entrada" maxlength="120" placeholder="Se quiser" bind:value={resolve} /></label>
          {/if}
        </div>
      {:else if p}<dl><div><dt>Preço por mês</dt><dd>{reais(p.preco)}</dd></div><div><dt>Pessoas</dt><dd>{p.usuarios_ate === null ? 'Sem limite' : `Até ${p.usuarios_ate}`}</dd></div>{#if p.usuarios_ate !== null}<div><dt>Pessoa a mais, por mês</dt><dd>{p.pessoa_a_mais === null ? 'Não vende' : reais(p.pessoa_a_mais)}</dd></div>{/if}</dl>{/if}
      {#if vizinhos.length}{#await import('./CartaoDoSite.svelte') then { default: CartaoDoSite }}<h2>Como fica no site</h2><CartaoDoSite planos={vizinhos} so={p!.id} />{/await}{/if}
      <h2>O que o plano leva</h2>
      {#if !todos}{#if !erro}<Osso n={6} />{/if}
      {:else}
        {#each grupos as g (g.v)}<h3>{g.t}</h3>{#each g.m as r (r.id)}{const leva = $derived(!fora.includes(r.id))}<div class={['um', { sai: !leva }]}><span class="cresce"><b>{r.nome}</b><small>{r.texto}</small></span>{#if manda}<Chave nome={r.nome} on={leva} onmuda={() => vira(r.id)} />{:else}<span class="etiqueta">{leva ? 'Leva' : 'Não leva'}</span>{/if}</div>{/each}{/each}
      {/if}
    </form>
  {/snippet}
  {#snippet pe()}
    <div class="pe">
      {#if menos}<div class="quem surge"><Segmento nome="Quem já está no plano" cheio opcoes={[{ v: 'fica', t: 'Quem já está fica como está' }, { v: 'muda', t: 'Muda para todas' }]} valor={quem} onmuda={(x) => (quem = x)} /></div>{/if}
      {#if menos && quem === 'fica'}<p class="surge"><b>{elas}</b> {suas.length > 1 ? 'continuam' : 'continua'} com o que {suas.length > 1 ? 'tinham' : 'tinha'}{entram.length ? ` e ${suas.length > 1 ? 'ganham' : 'ganha'} ${nomes(entram)}` : ''}. O novo vale para quem entrar no plano daqui em diante.</p>
      {:else if suas.length && menos && quem === 'muda' && !!p && (v ?? 0) > p.preco && !saem.length && !entram.length}<p class="surge">O preço sobe para {suas.length > 1 ? 'elas' : 'ela'} daqui a 30 dias, e a gerência recebe o aviso agora. Quem paga no cartão sobe em Assinaturas.</p>
      {:else if suas.length && (saem.length || entram.length)}<p class="surge"><b>{elas}</b> {[saem.length && `${suas.length > 1 ? 'perdem' : 'perde'} ${nomes(saem)}`, entram.length && `${suas.length > 1 ? 'ganham' : 'ganha'} ${nomes(entram)}`].filter(Boolean).join(', e ')}, na hora.{saem.length ? ' O que já foi feito fica guardado, e quem ganhou à parte continua com ele.' : ''}</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if manda}<button class="bt tinta todo" form="plano" disabled={indo || igual || v === null || maisRuim || nome.trim().length < 2}>{p ? 'Guardar o plano' : 'Criar o plano'}</button>{:else}<p class="apoio">Quem muda plano é o financeiro ou quem é dono.</p>{/if}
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
  .sai :is(b, small) {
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
  .quem {
    margin-bottom: 8px;
  }
</style>
