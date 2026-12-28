<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo } from '../nucleo/dinheiro';
  import { duracao } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Trecho from '../pecas/Trecho.svelte';
  import type { Catalogo } from '../salas/catalogo.svelte';
  import { CORES, type Tipo } from '../salas/catalogo';
  import { guardaDuracao, guardaNome, mudaPreco, SO_O_VALOR } from '../salas/guarda';

  /** O que a clínica atende, já escrito com o que quase toda clínica tem. O preço é o que falta, então ele é o campo aberto. */
  const { c, atendem, onsegue }: { c: Catalogo; atendem: Id[]; /** Enter no último preço. */ onsegue: () => void } = $props();
  const v = $derived(c.em('tipos'));

  /** O que está no campo e ainda não foi guardado. Sem nada aqui, o campo mostra o que a clínica tem. */
  let escrito = $state<Record<Id, string>>({});
  let ruins = $state<Record<Id, string>>({});
  const campos: Record<Id, HTMLInputElement | undefined> = {};
  /** Uma gravação por vez em cada atendimento: a seguinte espera e parte da ficha já nova. */
  const indoJa: Record<Id, Promise<boolean> | undefined> = {};
  const ficha = (id: Id): Tipo | undefined => v.find((t) => t.id === id);

  async function poe(id: Id): Promise<boolean> {
    const x = escrito[id]?.trim();
    if (x === undefined) return (await indoJa[id]) ?? true;
    const valor = x ? leReais(x) : null;
    if (x && valor === null) {
      ruins[id] = SO_O_VALOR;
      return false;
    }
    await indoJa[id];
    const t = ficha(id);
    if (t && t.preco !== valor) {
      // O primeiro preço já se vê no campo, e o recado cobriria o botão de seguir. Trocar ou apagar avisa, com Desfazer.
      indoJa[id] = t.preco === null ? avisos.quieto(() => mudaPreco(c, t, valor)).then((q) => q.r) : mudaPreco(c, t, valor);
      // Não guardou: o que a pessoa escreveu continua no campo.
      if (!(await indoJa[id])) return false;
    }
    if (escrito[id]?.trim() === x) delete escrito[id];
    return true;
  }
  async function tira(id: Id): Promise<void> {
    await indoJa[id];
    const t = ficha(id);
    if (t && (await c.muda('tipos', t, { ativo: false }, `${t.nome} saiu da lista.`))) delete escrito[id];
  }
  /** Do preço para o próximo preço, como numa planilha. O nome e o tempo ficam no caminho de volta. */
  function anda(e: KeyboardEvent, id: Id): void {
    if (e.key !== 'Enter' && (e.key !== 'Tab' || e.shiftKey)) return;
    const depois = v[v.findIndex((t) => t.id === id) + 1];
    if (depois) campos[depois.id]?.focus();
    else if (e.key === 'Enter') onsegue();
    else return;
    e.preventDefault();
  }
  onMount(() => {
    // No celular o foco abriria o teclado por cima da lista.
    const falta = matchMedia('(hover: hover)').matches && v.find((t) => t.preco === null);
    if (falta) campos[falta.id]?.focus({ preventScroll: true });
  });

  export const temPreco = (): boolean => v.some((t) => t.preco !== null || Boolean(escrito[t.id]?.trim()));
  /** Guarda o que ainda está nos campos. Falso quando algum precisa de conserto, e o cursor vai para ele. */
  export async function salva(): Promise<boolean> {
    for (const { id } of v) {
      if (await poe(id)) continue;
      campos[id]?.focus();
      return false;
    }
    return nome.trim() || preco.trim() ? cria() : true;
  }

  let outro = $state(false);
  let campoNome = $state<HTMLInputElement>();
  let nome = $state('');
  let preco = $state('');
  let erro = $state('');
  let indo = $state(false);
  async function cria(): Promise<boolean> {
    const n = nome.trim();
    const p = preco.trim() ? leReais(preco) : null;
    erro = n.length < 2 ? 'Escreva o nome do atendimento.' : preco.trim() && p === null ? SO_O_VALOR : v.some((t) => semAcento(t.nome) === semAcento(n)) ? `${n} já está na lista.` : '';
    if (erro || indo) return false;
    indo = true;
    const cor = CORES.find((x) => !v.some((t) => t.cor?.toLowerCase() === x.v.toLowerCase()))?.v ?? null;
    const foi = await c.cria('tipos', n, { duracao_min: 30, cor, preparo: null, preco: p, retorno_dias: null, online: false, por_video: false, profissionais: atendem.map((id) => ({ id, duracao_min: null, preco: null })) }, `${n} entrou na lista.`);
    if (foi) {
      nome = preco = '';
      outro = false;
    }
    indo = false;
    return Boolean(foi);
  }

  const TEMPOS = [15, 20, 30, 40, 50, 60, 90, 120];
  let pop = $state.raw<{ q: 'nome' | 'dura'; id: Id; de: Origem } | null>(null);
  const alvo = $derived(pop && ficha(pop.id));
  let texto = $state('');
  let ruim = $state('');
  const abre = (q: 'nome' | 'dura', t: Tipo) => (e: Event): void => {
    texto = q === 'nome' ? t.nome : duracao(t.duracao_min);
    ruim = '';
    pop = { q, id: t.id, de: origemDe(e) };
  };
  async function guarda(x: string, fecha: () => void): Promise<void> {
    await indoJa[pop!.id];
    if (!pop || !alvo) return;
    ruim = (pop.q === 'nome' ? guardaNome : guardaDuracao)(c, alvo, x.trim()) ?? '';
    if (!ruim) fecha();
  }
  const eid = $props.id();
</script>

{#each v as t (t.id)}
  <div class="linha-preco surge">
    <div class="cresce">
      <b><Trecho nome="{t.nome}. Trocar o nome" onabre={abre('nome', t)}>{t.nome}</Trecho></b>
      <small><Trecho nome="{duracao(t.duracao_min)}. Trocar o tempo" onabre={abre('dura', t)}>{duracao(t.duracao_min)}</Trecho>{#if t.preco === 0}{' '}e não é cobrado{/if}</small>
    </div>
    <label class="quanto"><i aria-hidden="true">R$</i><input class="entrada" inputmode="decimal" maxlength="14" autocomplete="off" enterkeyhint="next" aria-label="Preço de {t.nome}, em reais" aria-invalid={ruins[t.id] ? 'true' : undefined} aria-describedby={ruins[t.id] ? `${eid}${t.id}` : undefined} bind:this={campos[t.id]} value={escrito[t.id] ?? noCampo(t.preco)} oninput={(e) => { escrito[t.id] = e.currentTarget.value; delete ruins[t.id]; }} onchange={() => void poe(t.id)} onkeydown={(e) => anda(e, t.id)} /></label>
    <button type="button" class="bt solto so" aria-label="Tirar {t.nome}" disabled={v.length < 2} onclick={() => tira(t.id)}><Icone nome="x" /></button>
    {#if ruins[t.id]}<p class="erro" id="{eid}{t.id}" role="alert">{ruins[t.id]}</p>{/if}
  </div>
{/each}
{#if outro}
  <form class="linha-preco surge" novalidate onsubmit={(e) => { e.preventDefault(); void cria(); }}>
    <input class="entrada cresce" maxlength="80" aria-label="Nome do atendimento" placeholder="Nome do atendimento" autocomplete="off" bind:this={campoNome} bind:value={nome} oninput={() => (erro = '')} />
    <label class="quanto"><i aria-hidden="true">R$</i><input class="entrada" inputmode="decimal" aria-label="Preço, em reais" maxlength="14" autocomplete="off" bind:value={preco} oninput={() => (erro = '')} /></label>
    <button class="bt" disabled={indo}>Incluir</button>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </form>
{:else}<button type="button" class="bt link outro" onclick={async () => { outro = true; await tick(); campoNome?.focus(); }}>Incluir outro atendimento</button>{/if}

{#if pop && alvo}
  <Pop capa="preco" titulo={pop.q === 'nome' ? 'Como se chama?' : 'Quanto tempo dura?'} sub={pop.q === 'nome' ? '' : alvo.nome} de={pop.de} largura={320} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      {#if pop!.q === 'dura'}<div class="tempos">{#each TEMPOS as m (m)}<button type="button" class="pilula" aria-pressed={alvo!.duracao_min === m} onclick={() => guarda(String(m), fecha)}>{duracao(m)}</button>{/each}</div>{/if}
      <form class="um" novalidate onsubmit={(e) => { e.preventDefault(); void guarda(texto, fecha); }}>
        <label class="campo cresce"><span class={{ 'so-leitor': pop!.q === 'nome' }}>{pop!.q === 'dura' ? 'Outro tempo' : 'Nome'}</span><input class="entrada" data-foco maxlength={pop!.q === 'nome' ? 80 : 14} autocomplete="off" aria-invalid={ruim ? 'true' : undefined} bind:value={texto} /></label>
        <button class="bt tinta">Guardar</button>
      </form>
      {#if ruim}<p class="erro" role="alert">{ruim}</p>{/if}
    {/snippet}
  </Pop>
{/if}

<style>
  .linha-preco {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
    min-height: 62px;
    padding: 9px 6px 9px 16px;
    border-bottom: 1px solid var(--linha);
  }
  .cresce {
    min-width: 0;
  }
  /* O nome quebra dentro do lugar dele: o preço e o X não descem de linha. */
  .linha-preco > .cresce {
    flex: 1 1 0;
    overflow-wrap: anywhere;
  }
  b,
  .linha-preco small {
    display: block;
  }
  b {
    font-size: 15px;
    font-weight: 600;
  }
  .linha-preco small {
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .quanto {
    position: relative;
    width: 128px;
    flex: none;
  }
  .quanto i {
    position: absolute;
    top: 50%;
    left: 12px;
    color: var(--tinta-3);
    font-style: normal;
    pointer-events: none;
    transform: translateY(-50%);
  }
  .quanto .entrada {
    padding-left: 36px;
  }
  .so {
    flex: none;
    color: var(--tinta-3);
  }
  form .bt {
    flex: none;
  }
  .linha-preco .erro {
    flex-basis: 100%;
  }
  .outro {
    margin: 4px 7px;
  }
  .tempos {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    margin-bottom: 14px;
  }
  .um {
    display: flex;
    align-items: flex-end;
    gap: 8px;
  }
  .um .entrada {
    min-width: 0;
  }
  .um .bt {
    min-height: var(--alvo-g);
  }
  .um + .erro {
    margin-top: 8px;
  }
  @media (max-width: 480px) {
    .quanto {
      width: 112px;
    }
    /* O nome novo precisa da linha inteira para se ler. */
    form.linha-preco > .cresce {
      flex-basis: 100%;
    }
    form .quanto {
      flex: 1;
    }
  }
  /* Celular estreito: o nome fica inteiro na linha dele, com o X, e o preço desce. */
  @media (max-width: 360px) {
    div.linha-preco > .cresce {
      flex-basis: calc(100% - 60px);
    }
    div .so {
      order: 1;
    }
    div .quanto {
      order: 2;
      margin-right: 10px;
      flex: 1;
    }
    .linha-preco .erro {
      order: 3;
    }
  }
</style>
