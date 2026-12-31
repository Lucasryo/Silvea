<script lang="ts">
  import { onMount } from 'svelte';
  import type { Plano } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, diaCurto, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { codigoDe, comSegundo, fala, ha, lugar, milhar, ORIGENS, pode, quando, type ErroInteiro, type EstadoErro, type Eu } from './console';
  import { FUSO } from './dados';
  import { explica, tituloDe } from './explica';

  /** Um defeito por inteiro: quando começou, quem pegou, onde quebrou e o que já foi feito. */
  const { id, de, eu, planos, onmudou, onfecha }: { id: Id; de?: Origem | undefined; eu: Eu; planos: Plano[]; onmudou: () => void; onfecha: () => void } = $props();
  let e = $state.raw<ErroInteiro | null>(null);
  let falha = $state('');
  let indo = $state(false);
  const carrega = (): Promise<void> => le<ErroInteiro>(`/plataforma/erros/${id}`).then((v) => void ((e = v), (falha = '')), (x: unknown) => void (falha = recado(x)));
  onMount(() => void carrega());
  const manda = $derived(pode(eu, 'operacao'));
  const x = $derived(e && explica(e));
  async function muda(m: { estado?: EstadoErro; na_proxima?: boolean; dono?: 'eu' | 'ninguem' }, disse: string, volta?: { estado: EstadoErro }): Promise<void> {
    indo = true;
    try {
      await pede('PATCH', `/plataforma/erros/${id}`, { versao: e!.versao, ...m }, { repete: false });
      await carrega();
      onmudou();
      avisos.mostra(disse, volta && (() => void muda(volta, 'Voltou como estava.')));
    } catch (x) {
      falha = recado(x);
      if (ehErro(x, 'versao_antiga')) await carrega();
    }
    indo = false;
  }
  /** Catorze dias, um por barra. Hora por hora ficaria só ruído. */
  const dias = $derived.by(() => {
    const m = new Map<string, number>();
    for (const h of e?.linha ?? []) {
      const d = partes(h.hora, FUSO).dia;
      m.set(d, (m.get(d) ?? 0) + h.vezes);
    }
    return Array.from({ length: 14 }, (_, i) => {
      const d = partes(Date.now() - (13 - i) * 86_400_000, FUSO).dia;
      return { d, n: m.get(d) ?? 0 };
    });
  });
  const topo = $derived(Math.max(1, ...dias.map((d) => d.n)));
  const ESTADO: Record<EstadoErro, string> = { aberto: 'Aberto', resolvido: 'Resolvido', ignorado: 'Ignorado' };
  const copia = (): Promise<void> => navigator.clipboard.writeText(`${e!.titulo}\n${ORIGENS[e!.origem]}, ${e!.onde}\n${e!.pilha ?? ''}\n${milhar(e!.vezes)} vezes, de ${quando(e!.primeira)} a ${quando(e!.ultima)}\nVersões ${e!.versao_primeira} a ${e!.versao_ultima}`).then(() => avisos.mostra('Copiado. Dá para colar onde o conserto vai ser feito.'), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

<Pop titulo={e ? tituloDe(e) : 'Erro'} sub={e?.clinicas ? `Em ${plural(e.clinicas, 'clínica', 'clínicas')}` : ''} {de} tipo="gaveta" largura={620} {onfecha}>
  {#snippet children()}
    {#if falha}<p class="erro" role="alert">{falha} <button class="bt link" onclick={carrega}>Atualizar</button></p>{/if}
    {#if !e}{#if !falha}<Osso n={5} />{/if}
    {:else}<div class="tudo">
      <section class={['explica', x!.tom]}>
        <dl><dt>O que a clínica sente</dt><dd>{x!.efeito}</dd><dt>O que fazer</dt><dd>{x!.faz}</dd></dl>
        {#if x!.ir}<a class="bt tinta" href="#{x!.ir.h}">{x!.ir.t}</a>{:else if x!.tom === 'nosso'}<button class="bt" onclick={copia}>Copiar tudo</button>{/if}
      </section>
      <p class="conta"><span class={['etiqueta', { feito: e.estado === 'resolvido', critico: e.estado === 'aberto' && !e.voltou_em, atencao: !!e.voltou_em }]}>{e.voltou_em ? `Voltou ${ha(e.voltou_em)}` : ESTADO[e.estado]}</span>
        <span>{plural(e.vezes, 'vez', 'vezes')}{e.clinicas ? `, em ${plural(e.clinicas, 'clínica', 'clínicas')}` : ''}. Começou {ha(e.primeira)}, na versão {e.versao_primeira.slice(0, 12)}. A última foi {ha(e.ultima)}{e.versao_ultima === e.rodando ? ', na versão que está no ar' : `, na versão ${e.versao_ultima.slice(0, 12)}`}.{#if e.resolvido_na} Resolvido a partir da versão depois de {e.resolvido_na.slice(0, 12)}.{/if}</span></p>

      {#if manda}<div class="linha quebra">
        {#if e.estado === 'aberto'}
          <button class="bt" data-foco disabled={indo} onclick={() => muda({ estado: 'resolvido' }, 'Resolvido. Se acontecer de novo, volta sozinho.', { estado: 'aberto' })}>Está resolvido</button>
          <button class="bt" disabled={indo} onclick={() => muda({ estado: 'resolvido', na_proxima: true }, 'Resolvido na próxima versão. Esta pode falhar sem reabrir.', { estado: 'aberto' })}>Resolvido na próxima versão</button>
          <button class="bt solto" disabled={indo} onclick={() => muda({ estado: 'ignorado' }, 'Ignorado. Continua contando, sem pedir atenção.', { estado: 'aberto' })}>Ignorar</button>
        {:else}<button class="bt" data-foco disabled={indo} onclick={() => muda({ estado: 'aberto' }, 'Aberto de novo.')}>Abrir de novo</button>{/if}
        <span class="cresce"></span>
        {#if e.dono?.id === eu.id}<button class="bt solto" disabled={indo} onclick={() => muda({ dono: 'ninguem' }, 'Não está mais com você.')}>Está com você. Largar</button>
        {:else}<button class="bt solto" disabled={indo} onclick={() => muda({ dono: 'eu' }, 'Está com você.')}>{e.dono ? `Está com ${e.dono.nome}. Pegar` : 'Pegar para mim'}</button>{/if}
      </div>{:else if e.dono}<p class="apoio">Está com {e.dono.nome}.</p>{/if}

      <section><h3>Catorze dias</h3>
        <ol class="dias">{#each dias as d, i (d.d)}<li title="{diaCurto(d.d)}: {plural(d.n, 'vez', 'vezes')}"><b>{d.n || ''}</b><i class={{ hoje: i === 13, nada: !d.n }} style:height="{d.n ? Math.max(4, (d.n / topo) * 72) : 2}px"></i><small>{i % 2 ? '' : diaCurto(d.d)}</small></li>{/each}</ol></section>

      {#if e.onde_foi.length || e.aparelhos.length}<div class="lado">
        {#if e.onde_foi.length}<section><h3>Em quem aconteceu</h3><ul class="barras">{#each e.onde_foi.slice(0, 6) as c (c.id)}<li><a href="#clinicas/{c.id}"><span class="corta">{c.nome}</span><b>{c.vezes}</b><i style:width="{(c.vezes / e!.onde_foi[0]!.vezes) * 100}%"></i></a></li>{/each}</ul></section>{/if}
        {#if e.aparelhos.length}<section><h3>Em que aparelho</h3><ul class="barras">{#each e.aparelhos as a (a.aparelho)}<li><span class="corta">{a.aparelho}</span><b>{a.vezes}</b><i style:width="{(a.vezes / e!.aparelhos[0]!.vezes) * 100}%"></i></li>{/each}</ul></section>{/if}
      </div>{/if}

      <section><h3 class="linha"><span class="cresce">Últimas vezes</span><a class="bt solto" href={lugar('registros', { erro: e.id, periodo: '7d' })}>Ver nos registros</a></h3>
        {#if e.vezes_recentes.length}<ul class="vezes">{#each e.vezes_recentes.slice(0, 8) as r (r.id)}<li><span>{ha(r.em) === 'agora' || Date.now() - Date.parse(r.em) < 86_400_000 ? comSegundo(r.em) : quando(r.em)}</span><span class="corta">{[r.clinica, r.aparelho].filter(Boolean).join(', ') || r.servidor}</span><code>{codigoDe(r.id)}</code></li>{/each}</ul>
        {:else}<p class="apoio">Nenhum pedido guardado. O registro fica 14 dias.</p>{/if}</section>

      <section><h3 class="linha"><span class="cresce">Registro técnico</span><button class="bt solto" onclick={copia}>Copiar tudo</button></h3>
        <div class="tecnico"><p>{e.titulo}</p><p class="apagado">{ORIGENS[e.origem]}, {e.onde}</p>{#if e.pilha}<ol>{#each e.pilha.split('\n') as l, i (i)}<li>{l}</li>{/each}</ol>{/if}</div></section>

      {#if e.passos.length}<section><h3>O que já foi feito</h3><ul class="vezes">{#each e.passos as p (p.id)}<li><span>{quando(p.quando)}</span><span class="cresce dois">{alta(fala({ ...p, clinica: null }, planos))}</span></li>{/each}</ul></section>{/if}
    </div>{/if}
  {/snippet}
</Pop>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
  }
  .conta {
    display: grid;
    justify-items: start;
    gap: 8px;
  }
  h3 {
    margin-bottom: 6px;
    font-size: 14px;
    font-weight: 600;
  }
  .dias {
    display: grid;
    grid-template-columns: repeat(14, 1fr);
    align-items: end;
    gap: 4px;
    height: 116px;
  }
  .dias li {
    display: grid;
    justify-items: center;
    gap: 3px;
  }
  .dias b,
  .dias small {
    min-height: 16px;
    color: var(--tinta-2);
    font-size: 11.5px;
    font-weight: 500;
    line-height: 16px;
  }
  .dias i {
    width: 100%;
    border-radius: 3px 3px 0 0;
    background: #b9babb;
  }
  .dias .hoje {
    background: var(--cor);
  }
  .dias .nada {
    background: var(--linha);
  }
  .explica {
    display: grid;
    justify-items: start;
    gap: 14px;
    padding: 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .explica.agora {
    border-color: var(--atencao);
    background: var(--atencao-suave);
  }
  dl {
    display: grid;
    gap: 2px;
  }
  dt {
    font-weight: 600;
  }
  dd {
    max-width: 62ch;
    line-height: 1.5;
  }
  dd + dt {
    margin-top: 10px;
  }
  .tecnico {
    display: grid;
    gap: 6px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 13px;
    line-height: 1.7;
    overflow-wrap: anywhere;
  }
  .apagado {
    color: var(--tinta-2);
  }
  .lado {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 24px;
  }
  .barras li,
  .barras a {
    position: relative;
    display: flex;
    gap: 10px;
    padding: 5px 0 8px;
  }
  .barras li:has(a) {
    padding: 0;
  }
  .barras a {
    align-items: center;
    width: 100%;
    min-height: var(--alvo);
  }
  .barras a:hover span {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .barras span {
    flex: 1;
    min-width: 0;
  }
  .barras b {
    font-weight: 600;
  }
  .barras i {
    position: absolute;
    left: 0;
    bottom: 3px;
    height: 2px;
    border-radius: 2px;
    background: var(--linha-forte);
  }
  .vezes li {
    display: flex;
    gap: 14px;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  .vezes li > :first-child {
    flex: none;
    min-width: 76px;
    color: var(--tinta-2);
  }
  .vezes .corta {
    flex: 1;
    min-width: 0;
  }
  code {
    font: inherit;
    font-weight: 600;
    letter-spacing: 0.02em;
  }
</style>
