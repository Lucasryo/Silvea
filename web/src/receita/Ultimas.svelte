<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { busca, le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';

  /** Na psicologia, as prescrições: a mesma lista, sem falar de remédio. */
  const { cuidado = false }: { cuidado?: boolean } = $props();
  /** O que a pessoa já escreveu, para achar de novo sem lembrar o nome do paciente. */
  interface Uma { id: Id; paciente_id: Id; paciente: string; situacao: 'rascunho' | 'assinada' | 'cancelada'; remedios: string[]; criada_em: string; assinada_em: string | null }
  type Qual = 'todas' | Uma['situacao'];
  const DIZ = { rascunho: { t: 'Rascunho', tom: 'atencao' }, assinada: { t: 'Assinada', tom: 'feito' }, cancelada: { t: 'Cancelada', tom: 'critico' } };
  let qual = $state<Qual>('todas');
  let v = $state.raw<Uma[] | null>(null);
  let mais = $state<string | null>(null);
  let erro = $state('');
  async function traz(cursor: string | null = null): Promise<void> {
    const q = qual;
    erro = '';
    try {
      const l = await le<Lista<Uma>>(`/receitas${busca({ situacao: q === 'todas' ? null : q, cursor })}`);
      if (q !== qual) return;
      v = [...(cursor ? v! : []), ...l.itens];
      mais = l.cursor ?? null;
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    void qual;
    void traz();
  });
  const abre = (r: Uma): void => rota.vai(`/${cuidado ? 'prescricao' : 'receita'}/${r.id}`);
  const nomes = (r: Uma): string => (r.remedios.length > 2 ? `${r.remedios.slice(0, 2).join(', ')} e mais ${r.remedios.length - 2}` : r.remedios.join(', ') || (cuidado ? 'Em branco' : 'Sem remédio ainda'));
  const dia = (r: Uma): string => { const q = r.assinada_em ?? r.criada_em; return `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, ${horaDe(q, sessao.fuso)}`; };
</script>

<section aria-labelledby="t-ultimas">
  <header><h2 id="t-ultimas">O que você já escreveu</h2><Abas nome={cuidado ? 'Quais prescrições' : 'Quais receitas'} valor={qual} onmuda={(x) => (qual = x)} opcoes={[{ v: 'todas', t: 'Todas' }, { v: 'rascunho', t: 'Rascunhos' }, { v: 'assinada', t: 'Assinadas' }, { v: 'cancelada', t: 'Canceladas' }]} /></header>
  {#if v?.length}
    <Tabela nome="O que você já escreveu" vez={v}>
      {#snippet alto()}<th>{pal.Um}</th><th>{cuidado ? 'O quê' : 'Remédios'}</th><th class="larga">Quando</th><th>Situação</th>{/snippet}
      {#snippet linhas()}
        {#each v! as r (r.id)}
          <tr data-id={r.id} class="toca" onclick={naLinha(() => abre(r))}>
            <td class="um"><button class="nome" aria-label="Abrir a {cuidado ? 'prescrição' : 'receita'} de {r.paciente}" onclick={() => abre(r)}>{r.paciente}</button></td>
            <td class="tres remedios">{nomes(r)}</td>
            <td class="larga apagado">{dia(r)}</td>
            <td class="quatro"><span class={['etiqueta', DIZ[r.situacao].tom]}>{DIZ[r.situacao].t}</span></td>
          </tr>
        {/each}
      {/snippet}
    </Tabela>
    {#if mais}<button class="bt solto" onclick={() => traz(mais)}>Ver mais antigas</button>{/if}
  {:else if v}<p class="nada">{qual === 'todas' ? `A primeira ${cuidado ? 'prescrição' : 'receita'} que você escrever aparece aqui.` : 'Nenhuma por aqui.'}</p>
  {:else if !erro}<Osso n={4} alto={46} />{/if}
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => traz()}>Tentar de novo</button></p>{/if}
</section>

<style>
  section {
    margin-top: 28px;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    margin-bottom: 10px;
  }
  h2 {
    font-size: 16px;
  }
  @media (min-width: 761px) {
    td.remedios.remedios {
      width: 50%;
      min-width: 160px;
      max-width: 0;
    }
  }
  .nada {
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
</style>
