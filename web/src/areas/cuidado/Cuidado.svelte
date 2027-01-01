<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { le, recado } from '../../nucleo/api';
  import { avisos, festa } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, diaFalado, horaDe, partes } from '../../nucleo/tempo';
  import { plural } from '../../nucleo/texto';
  import type { ItemReceita, Receita } from '../../nucleo/tipos';
  import Logo from '../../pecas/Logo.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Pin from '../../pecas/Pin.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import Segmento from '../../pecas/Segmento.svelte';
  import { porQueAMao } from '../../certificado/regra';
  import { Receituario } from '../../receita/estado.svelte';
  import { folhasProntas } from '../../receita/leitura';
  import { falta, novoItem, PRAZOS, prazoDe, PRONTOS, quando, VEZES, vezDe } from './regra';

  /** A prescrição da psicologia: prática, orientação e encaminhamento. A folha ao lado se escreve junto. */
  interface Props { inicial: Receita; onmudou: () => void; onsai: () => void; onnova?: (() => void) | undefined }
  const { inicial, onmudou, onsai, onnova }: Props = $props();
  // svelte-ignore state_referenced_locally
  const r = new Receituario(inicial);
  const nome = $derived(r.dados.paciente.nome_social ?? r.dados.paciente.nome);
  const quem = $derived(nome.split(' ')[0]!);
  const situacao = $derived(r.dados.situacao);
  const dia = $derived(r.dados.assinada_em ? partes(r.dados.assinada_em, sessao.fuso).dia : sessao.hoje);
  const faltam = $derived(r.linhas.filter((x) => falta(x)));
  const semNome = $derived(r.linhas.some((x) => x.nome.trim().length < 2));
  const prontas = $derived(folhasProntas(r.dados));
  const clinica = $derived(sessao.clinica!);
  let costumo = $state.raw<ItemReceita[]>([]);
  const sugere = $derived([...costumo, ...PRONTOS.map(novoItem).filter((p) => !costumo.some((c) => c.nome === p.nome))].filter((p) => !r.linhas.some((x) => x.nome === p.nome)).slice(0, 7));
  let aberto = $state<string | null>(null);
  let pop = $state.raw<{ q: 'assina' | 'cancela' | 'descarta' | 'papel' | 'celular'; de: Origem } | null>(null);
  let motivo = $state('');
  const salvo = $derived({ salvo: `Rascunho salvo às ${horaDe(r.salvoEm, sessao.fuso)}`, salvando: 'Salvando', sem_conexao: 'Sem conexão. Guardado neste computador', conflito: 'A prescrição mudou em outro lugar', recusado: r.recusa || 'Não foi salva' }[r.estado]);
  $effect(() => {
    if (situacao !== inicial.situacao) untrack(onmudou);
  });
  onMount(() => {
    if (r.minha) le<{ itens: { item: ItemReceita }[] }>('/receitas/costumo').then((x) => (costumo = x.itens.map((c) => c.item)), () => {});
    aberto = r.minha ? (faltam[0]?.chave ?? null) : null;
    return () => r.larga();
  });
  function poe(i: ItemReceita): void {
    aberto = r.poeItem(i);
    if (!i.nome) setTimeout(() => document.getElementById(`cuida-${aberto}`)?.focus(), 60);
  }
  async function descarta(fecha: () => void): Promise<void> {
    try {
      await r.descarta();
      fecha();
      avisos.mostra('Rascunho descartado');
      onmudou();
      onsai();
    } catch (e) {
      fecha();
      avisos.ruim(recado(e));
    }
  }
</script>

<svelte:window onbeforeunload={(e) => (r.pendente || r.linhas.some((x) => x.nome.trim().length < 2 && x.instrucao.trim())) && e.preventDefault()} onpagehide={() => r.despede()} ononline={() => r.acorda()} />

<div class="fora"><div class="duas">
  <div class="escreve">
    {#if situacao === 'cancelada'}<p class="erro">Cancelada: {r.dados.cancelada_motivo}. Fica no histórico e não vale mais.</p>{/if}
    {#if r.minha}<p class={['miudo', { ruim: r.estado !== 'salvo' && r.estado !== 'salvando' }]} role="status">{semNome && r.estado === 'salvo' ? 'Diga o que é, e o item fica guardado' : salvo}</p>{/if}
    <ol>
      {#each r.linhas as x, n (x.chave)}
        <li class={['cartao item sobe', { aberto: aberto === x.chave }]} style:--i={n}>
          {#if r.minha && aberto === x.chave}
            <div class="pilha">
              <label class="campo"><span>O que</span><input id="cuida-{x.chave}" class="entrada" maxlength="160" value={x.nome} placeholder="Caminhada, diário, encaminhamento" oninput={(e) => r.mexe(x.chave, { nome: e.currentTarget.value })} /></label>
              <label class="campo"><span>Como fazer</span><textarea class="entrada" rows="3" maxlength="1500" value={x.instrucao} oninput={(e) => r.mexe(x.chave, { instrucao: e.currentTarget.value })}></textarea></label>
              <Segmento nome="Quando" cheio opcoes={VEZES} valor={vezDe(x)} onmuda={(v) => r.mexe(x.chave, VEZES.find((y) => y.v === v)!.faz)} />
              <Segmento nome="Até quando" cheio opcoes={PRAZOS} valor={prazoDe(x)} onmuda={(v) => r.mexe(x.chave, PRAZOS.find((y) => y.v === v)!.faz)} />
              <div class="linha"><button class="bt solto" onclick={() => avisos.mostra(`${x.nome || 'O item'} saiu`, r.tira(x.chave))}>Tirar</button><span class="cresce"></span><button class="bt" onclick={() => (aberto = null)}>Pronto</button></div>
            </div>
          {:else}
            <button class="fechado" disabled={!r.minha} onclick={() => (aberto = x.chave)}><b>{x.nome || 'Sem nome ainda'}</b><span>{x.instrucao || 'Falta dizer como fazer.'}</span>{#if quando(x)}<small>{quando(x)}</small>{/if}</button>
          {/if}
        </li>
      {/each}
    </ol>
    {#if r.minha}
      <section class="poe" aria-label="Pôr na prescrição">
        <button class="bt" onclick={() => poe(novoItem())}>Escrever {r.linhas.length ? 'outro item' : 'do zero'}</button>
        {#if sugere.length}<p class="miudo">Ou comece por um destes e mude o que quiser</p><div class="chips">{#each sugere as s, n (s.nome)}<button class="pilula sobe" style:--i={n} title={s.instrucao} onclick={() => poe(s)}>{s.nome}</button>{/each}</div>{/if}
      </section>
      <p class="miudo">Psicólogo não prescreve remédio: a Silvea recusa nome e dose. Se for o caso, encaminhe ao psiquiatra.</p>
    {/if}
  </div>
  <aside>
    <article class="papel" aria-label="Como a folha sai">
      <header><Logo t={18} /><b>{clinica.nome}</b><span><b>Prescrição</b>{diaCheio(dia)}</span></header>
      <p class="de"><b>{r.dados.paciente.nome}</b></p>
      <ol>{#each r.linhas as x, n (x.chave)}<li><b>{n + 1}. {x.nome || '...'}</b><p>{x.instrucao || 'Falta dizer como fazer.'}</p>{#if quando(x)}<small>{quando(x)}</small>{/if}</li>{:else}<li class="nada">O que você combinar com {quem} aparece aqui.</li>{/each}</ol>
      <footer><b>{r.dados.profissional.nome}</b>{#if r.dados.profissional.conselho}<span>{r.dados.profissional.conselho}</span>{/if}</footer>
    </article>
    {#if r.minha}
      {#await import('../../cadastro/Falta.svelte') then { default: Falta }}<Falta paciente={r.dados.paciente.id} {nome} papel="a prescrição" />{/await}
      <button class="bt tinta todo" disabled={!r.linhas.length || faltam.length > 0} onclick={(e) => { const de = origemDe(e); void r.guardaTudo().then((ok) => { if (ok) pop = { q: 'assina', de }; else avisos.ruim(r.recusa || 'Ainda não salvou. Espere um instante.'); }); }}>Assinar</button>
      {#if faltam.length}<p class="miudo">Falta {falta(faltam[0]!)} em {faltam[0]!.nome || 'um item'}.</p>{/if}
      <button class="bt solto" onclick={(e) => (pop = { q: 'descarta', de: origemDe(e) })}>Descartar</button>
    {:else}
      {#if situacao === 'assinada'}
        <p class="miudo">Assinada {diaFalado(dia, sessao.hoje)}. {porQueAMao(r.dados.aviso_certificado)}</p>
        <button class="bt tinta todo" disabled={!prontas.length} onclick={(e) => (pop = { q: 'papel', de: origemDe(e) })}>Ver e imprimir</button>
        {#if sessao.pode('VerDocumentos')}<button class="bt todo" onclick={(e) => (pop = { q: 'celular', de: origemDe(e) })}>Mostrar no celular</button>{/if}
      {/if}
      {#if onnova}<button class="bt todo" onclick={onnova}>Outra prescrição</button>{/if}
      {#if situacao === 'assinada' && r.dados.profissional.id === sessao.eu?.usuario.profissional_id}<button class="bt solto critico" onclick={(e) => (pop = { q: 'cancela', de: origemDe(e) })}>Cancelar prescrição</button>{/if}
    {/if}
  </aside>
</div></div>

{#if pop?.q === 'assina'}
  <Pop capa="assina" titulo="Assinar a prescrição" sub="{plural(r.linhas.length, 'item', 'itens')} para {nome}" de={pop.de} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<div class="pilha"><ul class="vai">{#each r.linhas as x (x.chave)}<li>{x.nome}</li>{/each}</ul><Pin acao="Assinar" foco onassina={async (pin) => { await r.assina(pin, []); aberto = null; fecha(); festa.mostra('Prescrição assinada', `Pronta para ${quem} levar`); }} /></div>{/snippet}
  </Pop>
{:else if pop?.q === 'papel'}{const de = $derived(pop.de)}{#await import('../../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Prescrição de {nome}" folhas={prontas} {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'celular'}{const de = $derived(pop.de)}{#await import('../../pecas/PopLink.svelte') then { default: PopLink }}<PopLink assunto="receita" id={r.id} {nome} {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'descarta'}
  <Pop titulo="Descartar este rascunho?" sub="Ele some da ficha. Logo depois, dá para desfazer." de={pop.de} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<div class="linha"><button class="bt cresce" data-foco onclick={fecha}>Continuar escrevendo</button><button class="bt critico cresce" onclick={() => descarta(fecha)}>Descartar</button></div>{/snippet}
  </Pop>
{:else if pop?.q === 'cancela'}
  <Pop titulo="Cancelar a prescrição" sub="Não dá para desfazer. Ela fica no histórico como cancelada." de={pop.de} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<div class="pilha"><label class="campo"><span>Por que cancelar?</span><input class="entrada" maxlength="500" data-foco bind:value={motivo} /></label><Pin acao="Cancelar prescrição" pronto={motivo.trim().length >= 3} onassina={async (pin) => { await r.cancela(pin, motivo.trim()); fecha(); avisos.mostra('Prescrição cancelada'); }} /></div>{/snippet}
  </Pop>
{:else if r.outro}
  {const o = r.outro}
  <Pop titulo="A prescrição mudou em outro lugar" sub="Pode ser outra aba ou outro computador seu." tipo="centro" onfecha={() => {}}>
    {#snippet children()}<div class="pilha"><p class="apoio">Aqui: {r.linhas.map((x) => x.nome).join(', ') || 'vazia'}.</p><p class="apoio">No servidor: {o.itens.map((x) => x.nome).join(', ') || 'vazia'}.</p>
      <div class="linha quebra">{#if o.situacao === 'rascunho'}<button class="bt tinta cresce" data-foco onclick={() => r.resolve(true)}>Ficar com a daqui</button>{/if}<button class="bt cresce" onclick={() => r.resolve(false)}>Usar a do servidor</button></div></div>{/snippet}
  </Pop>
{/if}

<style>
  .fora {
    container: cuidado / inline-size;
  }
  .duas {
    display: grid;
    gap: 22px;
  }
  .escreve,
  aside {
    display: grid;
    align-content: start;
    gap: 12px;
    min-width: 0;
  }
  @container cuidado (min-width: 720px) {
    .duas {
      grid-template-columns: minmax(0, 1.3fr) minmax(280px, 1fr);
      gap: 32px;
    }
  }
  .escreve ol {
    display: grid;
    gap: 10px;
  }
  .item {
    padding: 0;
  }
  .item.aberto {
    padding: 16px;
    border-color: var(--cor);
  }
  .fechado {
    display: grid;
    gap: 3px;
    width: 100%;
    padding: 14px 16px;
    border-radius: inherit;
    text-align: left;
  }
  .fechado:not(:disabled):hover {
    background: var(--nevoa);
  }
  .fechado:disabled {
    color: inherit;
    opacity: 1;
  }
  .fechado span {
    color: var(--tinta-2);
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  b {
    font-weight: 600;
  }
  .poe {
    display: grid;
    justify-items: start;
    gap: 8px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .ruim {
    color: var(--critico);
  }
  .papel {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 380px;
    padding: 22px;
    border: 1px solid var(--linha-forte);
    border-radius: 4px;
    font-size: 12.5px;
    line-height: 1.45;
  }
  .papel header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-bottom: 12px;
    border-bottom: 2px solid var(--cor);
  }
  .papel header > b {
    flex: 1;
    font-size: 14px;
  }
  .papel header span {
    text-align: right;
  }
  .papel header span b {
    display: block;
  }
  .papel ol {
    display: grid;
    gap: 12px;
  }
  .papel li {
    overflow-wrap: anywhere;
  }
  .nada {
    color: var(--tinta-3);
  }
  .papel footer {
    display: grid;
    width: 66%;
    margin-top: auto;
    padding-top: 6px;
    border-top: 1px solid var(--tinta);
  }
  .vai {
    display: grid;
    gap: 4px;
  }
</style>
