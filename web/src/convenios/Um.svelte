<script lang="ts">
  import { untrack } from 'svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe, mesFalado, primeiroDia, somaMes, ultimoDia } from '../dinheiro/mes';
  import type { Mes } from '../dinheiro/tipos';
  import { le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { fazGuia } from './guia';
  import type { Ficha, LinhaDele, Numeros } from './tipos';

  /** Um convênio por inteiro: o que rendeu, quem veio, o que o contrato manda e quem ele é. */
  const { id }: { id: Id } = $props();
  type Aba = 'extrato' | 'guias' | 'consultas' | 'regras' | 'cadastro';
  const ABAS: { v: Aba; t: string }[] = [{ v: 'extrato', t: 'Extrato' }, ...(fazGuia() ? [{ v: 'guias' as const, t: 'Para digitar' }] : []), { v: 'consultas', t: 'Consultas' }, { v: 'regras', t: 'Regras' }, { v: 'cadastro', t: 'Cadastro' }];
  const aba = $derived<Aba>(ABAS.find((a) => a.v === rota.pedacos[2])?.v ?? 'extrato');
  const noTempo = $derived(aba === 'extrato' || aba === 'consultas');
  const este = mesDe(sessao.hoje);
  let mes = $state<Mes>(este);
  let ano = $state(false);
  const de = $derived(ano ? primeiroDia(somaMes(este, -11)) : primeiroDia(mes));
  const ate = $derived(ano ? sessao.hoje : ultimoDia(mes));
  const quando = $derived(ano ? 'em doze meses' : `em ${mesFalado(mes, sessao.hoje)}`);
  let sujo = $state(false);
  /** Guardou ou outra pessoa mexeu: o formulário nasce de novo com o que vale. */
  let vez = $state(0);

  const f = new Fonte(() => le<Ficha>(`/convenios/${id}`));
  const m = new Fonte(async () => {
    const p = `de=${de}&ate=${ate}`, q = quando;
    const [n, l] = await Promise.all([le<Numeros>(`/convenios/${id}/numeros?${p}`), tudo<LinhaDele>(`/convenios/${id}/extrato?${p}&limite=3000`)]);
    return { n, l: l.itens, quando: q };
  });
  $effect(() => {
    void id;
    untrack(() => void f.busca());
  });
  $effect(() => {
    void [id, de, ate];
    if (noTempo) untrack(() => void m.busca());
  });
  /** Horário que muda só mexe nas consultas e nas faltas. O extrato pode ter muitas páginas, e o formulário aberto fica como está. */
  let ida = 0;
  async function soOsNumeros(): Promise<void> {
    const era = m.dado, v = ++ida;
    if (!era || m.indo) return m.busca();
    const n = await le<Numeros>(`/convenios/${id}/numeros?de=${de}&ate=${ate}`).catch(() => null);
    if (n && v === ida && m.dado === era) m.dado = { ...era, n };
  }
  $effect(() => vigia(['convenio', 'producao', 'glosa', 'caixa', 'compromisso'], (quais) => {
    if (quais.every((q) => q === 'compromisso')) return void (noTempo && soOsNumeros());
    if (noTempo) void m.busca();
    if (!sujo) void f.busca().then(() => vez++);
  }));
  const velha = (): void => void f.busca();
  const vai = (a: Aba): void => rota.vai(a === 'extrato' ? `/convenios/${id}` : `/convenios/${id}/${a}`, true);
</script>

<Faixa>
  <button class="bt solto volta" onclick={() => rota.vai('/convenios')}><Icone nome="esq" />Todos</button>
  <Abas naFaixa nome="Partes do convênio" opcoes={ABAS} valor={aba} onmuda={vai} />
  <span class="cresce"></span>
  {#if noTempo}
    <Segmento nome="Período" opcoes={[{ v: 'mes', t: 'Mês' }, { v: 'ano', t: '12 meses' }]} valor={ano ? 'ano' : 'mes'} onmuda={(v) => (ano = v === 'ano')} />
    {#if !ano}<EscolheMes {mes} max={este} onmuda={(x) => (mes = x)} />{/if}
  {/if}
</Faixa>

<div class="pagina pilha">
  {#if f.dado}
    {const x = $derived(f.dado)}
    <h1>{x.nome}{#if !x.ativo}<span class="etiqueta">Não atende mais</span>{/if}</h1>
    {#if aba === 'guias'}{#await import('./Guias.svelte') then { default: Guias }}<Guias so={id} />{/await}
    {:else if aba === 'regras'}{#await import('./Regras.svelte') then { default: Regras }}{#key `${id}${vez}`}<Regras f={x} bind:sujo onmudou={(y) => (f.dado = y)} onvelha={velha} />{/key}{/await}
    {:else if aba === 'cadastro'}{#await import('./Cadastro.svelte') then { default: Cadastro }}{#key `${id}${vez}`}<Cadastro f={x} bind:sujo onmudou={(y) => (f.dado = y)} onvelha={velha} />{/key}{/await}
    {:else if m.dado}
      {const d = $derived(m.dado)}
      <div class={['pilha parte', { indo: m.indo && d.quando !== quando }]}>
        {#if aba === 'consultas'}{#await import('./Consultas.svelte') then { default: Consultas }}<Consultas n={d.n} l={d.l} quando={d.quando} />{/await}
        {:else}{#await import('./ExtratoDele.svelte') then { default: ExtratoDele }}<ExtratoDele n={d.n} l={d.l} quando={d.quando} nome={x.nome} />{/await}{/if}
      </div>
    {:else if m.erro}<p class="erro" role="alert">{m.erro} <button class="bt link" onclick={m.busca}>Tentar de novo</button></p>
    {:else}<Osso n={5} />{/if}
  {:else if f.erro}<Vazio titulo="Não deu para abrir este convênio" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={6} />{/if}
</div>

<style>
  h1 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    color: var(--tinta-2);
    font-size: 14px;
    font-weight: 550;
    letter-spacing: 0;
  }
  .parte {
    gap: 22px;
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
</style>
