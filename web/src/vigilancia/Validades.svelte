<script lang="ts">
  import { untrack } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { type Papel, type Papeis, prazo, TIPO_PAPEL } from './dados';
  import PopPapel from './PopPapel.svelte';

  /** Os papéis da casa em ordem de quem vence primeiro. O sistema lembra 60, 30 e 7 dias antes. */
  const { d }: { d: { readonly vez: number; busca: () => unknown } } = $props();
  let v = $state.raw<Papeis | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ p: Papel | null; de: Origem } | null>(null);
  async function busca(): Promise<void> {
    try {
      v = await le<Papeis>('/papeis-da-casa');
      erro = '';
      const q = rota.parametros.get('papel');
      if (q) {
        rota.vai('/vigilancia/validades', true);
        const p = v.itens.find((x) => x.id === q);
        if (p) pop = { p, de: origemDe(null) };
      }
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    void d.vez;
    untrack(() => void busca());
  });
  const TOM = { vencido: 'critico', '7': 'atencao', '30': 'atencao', '60': '' };
  const perto = $derived((v?.itens ?? []).filter((p) => p.aviso).length);
</script>

<div class="linha larga alto"><h2>{!v ? '' : !v.itens.length ? 'Nenhum papel ainda' : perto ? `${perto} para cuidar nos próximos 60 dias` : 'Nada vence nos próximos 60 dias'}</h2><button class="bt tinta" onclick={(e) => (pop = { p: null, de: origemDe(e) })}>Guardar validade</button></div>
{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
{#if v?.itens.length}
  <Tabela nome="Papéis com validade" vez={v.itens}>
    {#snippet alto()}<th>Papel</th><th class="larga">Número</th><th class="larga">Onde está</th><th>Validade</th><th><span class="so-leitor">Prazo</span></th>{/snippet}
    {#snippet linhas()}
      {#each v!.itens as p (p.id)}
        <tr data-id={p.id} class="toca" onclick={naLinha((e) => (pop = { p, de: origemDe(e.target as Element) }))}>
          <td class="um"><button class="nome" onclick={(e) => (pop = { p, de: origemDe(e) })}>{p.nome}{#if TIPO_PAPEL[p.tipo] !== p.nome}<span>{TIPO_PAPEL[p.tipo]}</span>{/if}</button></td>
          <td class="larga apagado">{p.numero ?? ''}</td>
          <td class="larga apagado">{p.onde ?? ''}</td>
          <td class="dois">{diaCheio(p.vence_em)}</td>
          <td class="quatro">{#if !p.ativo}<span class="etiqueta">Fora de uso</span>{:else if p.aviso}<span class={['etiqueta', TOM[p.aviso]]}>{prazo(p.faltam)}</span>{/if}</td>
        </tr>
      {/each}
    {/snippet}
  </Tabela>
{:else if v}<p class="apoio nada">{sessao.tem('vigilancia') ? "Alvará, licença sanitária, limpeza da caixa d'água, controle de pragas, manutenção, treinamento." : 'Registro no conselho, CNES, alvará, seguro, certificado digital.'} Guarde a data e onde o papel está, e o sistema avisa {sessao.tem('vigilancia') ? '60, 30 e 7 dias antes' : 'no Hoje, 30 dias antes'}.</p>
{:else if !erro}<Osso />{/if}
{#if pop && v}{#key pop}<PopPapel p={pop.p} ajuda={v.ajuda} tipos={v.tipos} de={pop.de} onmudou={() => void d.busca()} onfecha={() => (pop = null)} />{/key}{/if}

<style>
  .alto {
    min-height: var(--alvo-g);
    margin-bottom: 12px;
  }
  h2 {
    font-size: 16px;
  }
  .nada {
    max-width: 560px;
  }
</style>
