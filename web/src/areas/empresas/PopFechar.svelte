<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { avisos, festa } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../../nucleo/tempo';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import { falta, itensDe, mudou, pct } from './regra';
  import type { Pendencia } from './tipos';
  import type { Vistoria } from './visita.svelte';

  /** O relatório em resumo, antes de assinar. O que impede de fechar aparece primeiro, e cada linha leva ao lugar. */
  const { x, de, onfecha, onvai }: { x: Vistoria; de: Origem; onfecha: () => void; onvai: (item: string | null) => void } = $props();
  let erro = $state('');
  let indo = $state(false);
  const c = $derived(x.conta!);
  const itens = $derived(itensDe(x.v!.roteiro));
  const acertar = $derived(itens.filter((i) => x.r[i.id]?.vale === 'nao'));
  const faltam = $derived(acertar.filter((i) => falta(x.r[i.id])));
  const antesDoDia = $derived(acertar.filter((i) => x.r[i.id]!.ate && x.r[i.id]!.ate! < x.dia));
  const melhorou = $derived(x.antes ? itens.filter((i) => mudou(x.antes!, x.r, i.id) === 'melhorou').length : 0);
  const piorou = $derived(x.antes ? itens.filter((i) => mudou(x.antes!, x.r, i.id) === 'piorou').length : 0);
  /** Está certo no roteiro e a pendência de antes continua aberta. */
  const soltas = $derived(x.v!.pendencias.filter((p) => p.situacao === 'aberta' && p.item_id && x.r[p.item_id]?.vale === 'sim'));
  const eu = sessao.eu!.usuario;
  const pode = $derived(c.sim + c.nao + c.nao_se_aplica > 0 && !faltam.length && !antesDoDia.length && eu.tem_conselho !== false);
  async function acertou(p: Pendencia): Promise<void> {
    try {
      x.trocaPendencia(await pede<Pendencia>('PATCH', `/empresas/pendencias/${p.id}`, { versao: p.versao, situacao: 'resolvida' }, { repete: true }));
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  async function fechar(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      const nome = x.v!.empresa.nome;
      await x.fecha();
      fecha();
      festa.mostra('Visita fechada', `O relatório de ${nome} está pronto.`);
      scrollTo({ top: 0 });
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo="Fechar a visita" sub="{x.v!.empresa.nome}, {diaCheio(x.dia)}" {de} tipo="gaveta" largura={460} {onfecha}>
  <div class="pilha">
    <div class="conta"><b>{c.conforme_pct === null ? 'Sem conta' : pct(c.conforme_pct)}</b><p>{c.conforme_pct === null ? 'Nenhum item certo nem a acertar ainda.' : `certo: ${c.sim} de ${c.sim + c.nao} itens que se aplicam`}{#if melhorou || piorou}<small>{[melhorou ? `${melhorou} ${melhorou === 1 ? 'melhorou' : 'melhoraram'}` : '', piorou ? `${piorou} ${piorou === 1 ? 'piorou' : 'pioraram'}` : ''].filter(Boolean).join(' e ')} desde {diaCurto(x.v!.anterior!.dia)}</small>{/if}</p></div>
    {#if faltam.length || antesDoDia.length}
      <section class="pare"><h3>{faltam.length ? `Falta completar ${faltam.length === 1 ? 'um item' : `${faltam.length} itens`}` : 'Prazo antes do dia da visita'}</h3>
        <ul>{#each faltam.length ? faltam : antesDoDia as i (i.id)}<li><button onclick={() => onvai(i.id)}><span>{i.texto}</span><small>{falta(x.r[i.id]) || `Está para ${diaCurto(x.r[i.id]!.ate!)}`}</small></button></li>{/each}</ul></section>
    {/if}
    {#if acertar.length > faltam.length}
      <section><h3>Vira pendência, com prazo</h3><ul>{#each acertar.filter((i) => !falta(x.r[i.id])) as i (i.id)}{const r = $derived(x.r[i.id]!)}<li><button onclick={() => onvai(i.id)}><span>{r.nota?.trim() || i.texto}</span><small>{r.quem}, até {diaCurto(r.ate!)}</small></button></li>{/each}</ul></section>
    {/if}
    {#if soltas.length}<section><h3>Você marcou certo, e a pendência continua aberta</h3><ul>{#each soltas as p (p.id)}<li class="solta"><span class="cresce">{p.texto}<small>{p.quem}, até {diaCurto(p.ate)}</small></span><button class="bt" onclick={() => acertou(p)}>Acertou</button></li>{/each}</ul></section>{/if}
    {#if c.sem_resposta}<div class="solta"><p class="apoio cresce">{c.sem_resposta === 1 ? 'Um item ficou' : `${c.sem_resposta} itens ficaram`} sem resposta. O relatório diz isso, e a conta não inclui {c.sem_resposta === 1 ? 'esse item' : 'esses itens'}.</p><button class="bt" onclick={() => onvai(x.ids.find((i) => !x.r[i]) ?? null)}>Responder</button></div>{/if}
    <div class="assina"><small>Quem assina</small><b>{eu.nome}</b>{#if eu.tem_conselho === false}<p class="erro">Falta o seu registro no conselho. Quem põe é a gerência, em Equipe.</p>{/if}
      <p>Depois de fechar, nada aqui muda. Se algo ficou errado, o certo é fazer outra visita.</p></div>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </div>
  {#snippet pe(fecha)}<button class="bt" onclick={fecha}>Continuar respondendo</button><button class="bt tinta" disabled={!pode || indo} onclick={() => fechar(fecha)}>{indo ? 'Fechando' : 'Fechar e assinar'}</button>{/snippet}
</Pop>

<style>
  .pilha {
    gap: 18px;
  }
  .conta {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .conta > b {
    font-size: 34px;
    font-weight: 650;
    letter-spacing: -0.03em;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  h3 {
    margin-bottom: 4px;
    font-size: 14px;
    font-weight: 600;
  }
  li {
    border-top: 1px solid var(--linha);
  }
  li button:not(.bt) {
    width: 100%;
    min-height: 48px;
    padding: 8px 0;
  }
  li span {
    display: block;
  }
  .solta {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
  }
  .pare {
    padding: 12px 14px 4px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .pare h3,
  .pare small {
    color: var(--atencao);
    font-weight: 600;
  }
  .pare li {
    border-color: rgb(165 67 11 / 0.18);
  }
  .assina {
    padding-top: 14px;
    border-top: 1px solid var(--linha-forte);
  }
  .assina b {
    font-size: 16px;
    font-weight: 600;
  }
  .assina p:last-child {
    margin-top: 4px;
    color: var(--tinta-2);
  }
</style>
