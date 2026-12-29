<script lang="ts">
  import { naFolha, pal } from '../areas/palavras.svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { passos, previaDe, type Aberto } from './passos.svelte';
  import { alcanca, lugarDe, motivosDe, oQueFica, oQuePede, type Previa, TIRA } from './regra';

  /** Antes de voltar um passo, a pessoa vê o que volta, o que vai junto e o que fica. Foi o servidor que experimentou: não é palpite. */
  const { a, onfecha }: { a: Aberto & { previa: Previa }; onfecha: () => void } = $props();
  /** O motivo é obrigatório, digitar não: um toque responde o de sempre. */
  let nova = $state.raw<Previa | null>(null);
  const p = $derived(nova ?? a.previa);
  const motivos = $derived(motivosDe(p.alvo, pal.outra));
  const marcados = new SvelteSet<string>();
  const pede = $derived(oQuePede(p, marcados));
  const ocupado = $derived(!p.pode && !!p.no_lugar?.opcoes?.length);
  let em = $state.raw<unknown>(undefined);
  let motivo = $state('');
  let indo = $state(false);
  let erro = $state('');
  const pronto = $derived((!pede.motivo || motivo.trim().length > 2) && (!ocupado || em !== undefined));
  const acao = $derived(a.refaz ? 'Fazer de novo' : 'Desfazer');

  async function tira(fecha: () => void, acao: string, id: string): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await passos.tiraDeUso(acao, id);
      fecha();
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
  async function faz(fecha: () => void, pin?: string): Promise<void> {
    indo = true;
    erro = '';
    try {
      await passos.confirma(a.id, a.refaz, p, { ...(marcados.size && { junto: [...marcados] }), ...(motivo.trim() && { motivo: motivo.trim() }), ...(pin && { pin }), ...(em !== undefined && { em }) });
      fecha();
    } catch (e) {
      nova = previaDe(e) ?? nova;
      // O campo do PIN já diz o próprio erro: aqui embaixo ele sairia repetido.
      erro = previaDe(e) ? 'Alguém mexeu nisto agora. Confira de novo.' : pin ? '' : recado(e);
      if (pin && !previaDe(e)) throw e;
    } finally {
      indo = false;
    }
  }
</script>

{#snippet lista(nome: string, itens: string[], tom: 'volta' | 'fica', i: number)}
  {#if itens.length}
    <section class="sobe" style:--i={i}>
      <h3>{nome}</h3>
      <ul>{#each itens as t (t)}<li><i class={tom}></i><span>{t}</span></li>{/each}</ul>
    </section>
  {/if}
{/snippet}

<Pop titulo={naFolha(p.titulo)} sub={[p.quem ?? `O ${pal.dono}, pelo celular`, p.quando].join(', ')} de={a.de} tipo={a.de ? 'lado' : 'centro'} largura={430} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if p.pode || ocupado}
        {#if ocupado}
          <p class="nao"><span>{p.por_que_nao} {p.no_lugar?.texto ?? ''}</span></p>
          <div class="opcoes" role="radiogroup" aria-label="Outro lugar">
            {#each p.no_lugar?.opcoes ?? [] as o, i (o.texto)}<button type="button" class={['sobe', { sim: em === o.em }]} style:--i={i} role="radio" aria-checked={em === o.em} onclick={() => (em = o.em)}>{o.texto}</button>{/each}
          </div>
        {/if}
        {@render lista('O que volta', p.volta, 'volta', 0)}
        {#if p.junto.length}
          <section class="sobe" style:--i={1}>
            <h3>Vai junto</h3>
            <ul>
              {#each p.junto as j (j.id)}
                <li>
                  <label class={{ travado: j.obrigatorio || !j.pode }}>
                    <input type="checkbox" checked={j.obrigatorio || marcados.has(j.id)} disabled={j.obrigatorio || !j.pode} onchange={(e) => (e.currentTarget.checked ? marcados.add(j.id) : marcados.delete(j.id))} />
                    <span>{j.frase}{#if !j.pode && j.por_que_nao}<small>{j.por_que_nao}</small>{:else if j.obrigatorio}<small>Um depende do outro.</small>{/if}</span>
                  </label>
                </li>
              {/each}
            </ul>
          </section>
        {/if}
        {@render lista('O que fica', oQueFica(p, marcados), 'fica', 2)}
        {#if pede.motivo}<label class="campo sobe"><span>Por quê?</span><input class="entrada" maxlength="300" data-foco bind:value={motivo} /></label>
          <Chips nome="Motivos comuns" mostra={false} opcoes={motivos.map((m) => ({ v: m, t: m }))} valor={motivo} onmuda={(m) => (motivo = m)} />{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if !pronto && !erro}<p class="miudo" role="status">{pede.motivo && motivo.trim().length < 3 ? 'Escolha ou escreva o motivo.' : 'Escolha uma das opções.'}</p>{/if}
        {#if pede.pin}<Pin {acao} {pronto} onassina={(pin) => faz(fecha, pin)} />
        {:else}<button class="bt tinta todo" data-foco={!pede.motivo || undefined} disabled={!pronto || indo} onclick={() => faz(fecha)}>{acao}</button>{/if}
      {:else}
        <p class="nao"><span>{p.por_que_nao ?? 'Este passo não volta.'}</span></p>
        {#if p.no_lugar}
          {const para = $derived(lugarDe(p.no_lugar.acao))}
          {#if p.no_lugar.acao === 'refazer'}<button class="bt tinta todo" data-foco onclick={() => { fecha(); void passos.volta(a.id, true); }}>{p.no_lugar.texto}</button>
          {:else if p.no_lugar.id && TIRA[p.no_lugar.acao]}{const n = $derived(p.no_lugar)}<button class="bt tinta todo" data-foco disabled={indo} onclick={() => tira(fecha, n.acao, n.id!)}>{n.texto}</button>
          {:else if para && !alcanca(p.no_lugar.acao, (x) => sessao.pode(x))}<p class="apoio">Quem cuida do financeiro faz isto: {p.no_lugar.texto.toLowerCase()}. Peça a essa pessoa.</p>
          {:else if para}<button class="bt tinta todo" data-foco onclick={() => { fecha(); rota.vai(para); }}>{p.no_lugar.texto}</button>
          {:else}<p class="apoio">No lugar: {p.no_lugar.texto}.</p>{/if}
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {/if}
      <button class="bt solto todo" onclick={fecha}>Deixar como está</button>
    </div>
  {/snippet}
</Pop>

<style>
  h3 {
    margin-bottom: 8px;
    font-size: 13px;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  li,
  label:not(.campo) {
    display: flex;
    gap: 10px;
    line-height: 1.4;
  }
  li > span,
  label:not(.campo) > span {
    flex: 1;
  }
  small {
    display: block;
    color: var(--tinta-2);
  }
  label:not(.campo) {
    flex: 1;
    align-items: flex-start;
    min-height: 34px;
    padding: 8px 10px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    cursor: pointer;
  }
  label:has(:checked) {
    border-color: var(--cor);
    background: var(--suave);
  }
  .travado {
    cursor: default;
  }
  input[type='checkbox'] {
    width: 17px;
    height: 17px;
    margin-top: 1px;
    accent-color: var(--cor);
  }
  i {
    flex: none;
    width: 6px;
    height: 6px;
    margin-top: 7px;
    border-radius: 50%;
    background: var(--cor);
  }
  i.fica {
    background: var(--linha-forte);
  }
  .nao {
    display: flex;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .opcoes {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .opcoes button {
    min-height: 36px;
    padding: 0 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    font-weight: 550;
  }
  .opcoes .sim {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
</style>
