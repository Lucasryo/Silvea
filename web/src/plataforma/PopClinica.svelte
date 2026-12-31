<script module lang="ts">
  export type Parte = 'resumo' | 'sistema' | 'dinheiro' | 'chamados' | 'limites' | 'ligacoes' | 'recursos';
</script>

<script lang="ts">
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { diaCheio } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import AbaResumo from './AbaResumo.svelte';
  import { cabem, saude, SITUACAO, type Mudanca } from './dados';
  import Saude from './Saude.svelte';
  import { nomeDoTipo, TIPOS } from './tipos';

  /** Tudo de uma clínica num lugar, em sete partes curtas. Cada parte só busca o dela quando alguém abre. */
  interface Props { c: ClinicaDaPlataforma; planos: Plano[]; parte?: string | null; de?: Origem | undefined; onfecha: () => void; faz: (c: ClinicaDaPlataforma, m: Mudanca, texto: string, volta: Mudanca | null) => Promise<boolean>; passo: (c: ClinicaDaPlataforma) => Promise<boolean>; onmudou: (c: ClinicaDaPlataforma) => void; onmexeu: () => void }
  const { c, planos, parte = null, de, onfecha, faz, passo, onmudou, onmexeu }: Props = $props();
  const PARTES: { v: Parte; t: string }[] = [{ v: 'resumo', t: 'Resumo' }, { v: 'dinheiro', t: 'Dinheiro' }, { v: 'recursos', t: 'Recursos' }, { v: 'limites', t: 'Limites' }, { v: 'chamados', t: 'Chamados' }, { v: 'sistema', t: 'Sistema' }, { v: 'ligacoes', t: 'Ligações' }];
  let ver = $state<Parte>('resumo');
  /** O atalho do resumo chega na outra parte com o que a pessoa quer já aberto. Trocar de parte pela aba não abre nada. */
  let ja = $state<'desconto' | 'pessoas' | 'todos' | null>(null);
  let avisa = $state.raw<Origem | null>(null);
  function leva(v: Parte, abre: typeof ja = null): void {
    ja = abre;
    ver = v;
  }
  $effect(() => void (ver = PARTES.find((p) => p.v === parte)?.v ?? 'resumo'));
  let ocupado = $state(false);
  const parada = $derived(c.situacao === 'suspensa' || c.situacao === 'encerrada');
  const s = $derived(saude(c, cabem(c, planos.find((p) => p.id === c.plano.id)?.usuarios_ate), Date.now()));
  async function vai(m: Mudanca, texto: string, volta: Mudanca | null): Promise<boolean> {
    ocupado = true;
    const foi = await faz(c, m, texto, volta);
    ocupado = false;
    return foi;
  }
</script>

<Pop titulo={c.nome} sub="{nomeDoTipo(c.areas.ids)}{c.area && ![nomeDoTipo(c.areas.ids), ...TIPOS.map((t) => nomeDoTipo([t]))].some((t) => t.toLowerCase().includes(c.area!.toLowerCase())) ? `, ${c.area.toLowerCase()}` : ''}. Cliente desde {diaCheio(c.desde)}" tipo="gaveta" {de} largura={640} {onfecha}>
  {#snippet children()}
    <div class="alto"><div class="linha quebra"><span class={['etiqueta', SITUACAO[c.situacao].tom]}>{SITUACAO[c.situacao].t}</span>{#if s.t !== c.aviso}<Saude {s} />{/if}</div>
      {#if c.aviso}<blockquote><small>{parada ? 'A gerência lê isto no lugar da tela de escrever' : 'Por que pede atenção'}</small>{c.aviso}</blockquote>{/if}</div>
    <div class="abas-ficha"><Abas nome="Partes da ficha" opcoes={PARTES} valor={ver} onmuda={(x) => leva(x)} /></div>
    {#key ver}<div class="surge">
      {#if ver === 'dinheiro'}{#await import('./AbaDinheiro.svelte')}<Osso n={5} />{:then { default: AbaDinheiro }}<AbaDinheiro desconta_ja={ja === 'desconto'} {c} {planos} {vai} {ocupado} {onmudou} />{/await}
      {:else if ver === 'chamados'}{#await import('./AbaChamados.svelte')}<Osso n={4} />{:then { default: AbaChamados }}<AbaChamados {c} />{/await}
      {:else if ver === 'limites'}{#await import('./AbaLimites.svelte')}<Osso n={6} />{:then { default: AbaLimites }}<AbaLimites {c} {onmexeu} pessoas_ja={ja === 'pessoas'} />{/await}
      {:else if ver === 'ligacoes'}{#await import('./AbaLigacoes.svelte')}<Osso n={4} />{:then { default: AbaLigacoes }}<AbaLigacoes {c} />{/await}
      {:else if ver === 'sistema'}{#await import('./AbaTipo.svelte')}<Osso n={6} />{:then { default: AbaTipo }}<AbaTipo {c} {planos} {onmudou} {onmexeu} />{/await}
      {:else if ver === 'recursos'}{#await import('./DaClinica.svelte')}<Osso n={5} />{:then { default: DaClinica }}<DaClinica {c} todos={ja === 'todos'} onmudou={onmexeu} />{/await}
      {:else}<AbaResumo {leva} onavisa={(e) => (avisa = origemDe(e))} {c} {planos} {vai} {passo} {onmudou} {ocupado} />{/if}
    </div>{/key}
  {/snippet}
</Pop>
{#if avisa}{#await import('./PopAviso.svelte') then { default: PopAviso }}<PopAviso casas={[c]} para={c.id} de={avisa!} onfecha={() => (avisa = null)} />{/await}{/if}

<style>
  .alto {
    display: grid;
    gap: 12px;
  }
  .abas-ficha {
    margin: 14px 0 18px;
    border-bottom: 1px solid var(--linha);
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }
  blockquote {
    margin: 0;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  small {
    display: block;
    margin-bottom: 2px;
    color: var(--atencao);
    font-size: 12.5px;
    font-weight: 550;
  }
</style>
