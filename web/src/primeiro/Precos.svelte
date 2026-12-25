<script lang="ts">
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { duracao } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Trecho from '../pecas/Trecho.svelte';
  import type { Catalogo } from '../salas/catalogo.svelte';
  import { CORES } from '../salas/catalogo';
  import { guardaDuracao, guardaNome, guardaPreco } from '../salas/guarda';

  /** O que a clínica atende, numa frase por atendimento, já escrita com o que quase toda clínica tem. Falta acertar o tempo e o preço. */
  const { c, atendem }: { c: Catalogo; atendem: Id[] } = $props();
  const v = $derived(c.em('tipos'));
  const semPreco = $derived(v.filter((t) => t.preco === null).length);
  type Parte = 'nome' | 'dura' | 'preco';
  let pop = $state.raw<{ q: Parte; id: Id; de: Origem } | null>(null);
  const alvo = $derived(v.find((t) => t.id === pop?.id));
  let escrito = $state('');
  let ruim = $state('');
  let nome = $state('');
  let preco = $state('');
  let erro = $state('');
  let indo = $state(false);
  const TEMPOS = [15, 20, 30, 40, 50, 60, 90, 120];
  const TITULO: Record<Parte, string> = { nome: 'Como se chama?', dura: 'Quanto tempo dura?', preco: 'Quanto custa?' };

  const abre = (q: Parte, t: (typeof v)[number]) => (e: Event): void => {
    escrito = q === 'nome' ? t.nome : q === 'dura' ? duracao(t.duracao_min) : noCampo(t.preco);
    ruim = '';
    pop = { q, id: t.id, de: origemDe(e) };
  };
  function guarda(e: SubmitEvent, fecha: () => void): void {
    e.preventDefault();
    if (!pop || !alvo) return;
    const faz = { nome: guardaNome, dura: guardaDuracao, preco: guardaPreco }[pop.q];
    ruim = faz(c, alvo, escrito.trim()) ?? '';
    if (!ruim) fecha();
  }
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const n = nome.trim();
    const p = preco.trim() ? leReais(preco) : null;
    if (n.length < 2) return void (erro = 'Escreva o nome do atendimento.');
    if (preco.trim() && p === null) return void (erro = 'Escreva só o valor, como 400 ou 80,50.');
    if (v.some((t) => semAcento(t.nome) === semAcento(n))) return void (erro = `${n} já está na lista.`);
    indo = true;
    const cor = CORES.find((x) => !v.some((t) => t.cor?.toLowerCase() === x.v.toLowerCase()))?.v ?? null;
    if (await c.cria('tipos', n, { duracao_min: 30, cor, preparo: null, preco: p, retorno_dias: null, online: false, por_video: false, profissionais: atendem.map((id) => ({ id, duracao_min: null, preco: null })) }, `${n} entrou na lista.`)) nome = preco = erro = '';
    indo = false;
  }
</script>

{#each v as t (t.id)}
  <div class="linha-preco surge">
    <p><Trecho nome="{t.nome}. Trocar o nome" onabre={abre('nome', t)}>{t.nome}</Trecho> dura <Trecho nome="{duracao(t.duracao_min)}. Trocar o tempo" onabre={abre('dura', t)}>{duracao(t.duracao_min)}</Trecho> {t.preco === 0 ? 'e' : 'e custa'} <Trecho nome="Preço de {t.nome}: {t.preco === null ? 'falta dizer' : t.preco ? reais(t.preco) : 'não é cobrado'}. Trocar" fraco={t.preco === null} onabre={abre('preco', t)}>{t.preco === null ? 'quanto?' : t.preco ? reais(t.preco) : 'não é cobrado'}</Trecho></p>
    <button type="button" class="bt solto so" aria-label="Tirar {t.nome}" disabled={v.length < 2} onclick={() => c.muda('tipos', t, { ativo: false }, `${t.nome} saiu da lista.`)}><Icone nome="x" /></button>
  </div>
{/each}
<form class="outro" onsubmit={cria}>
  <input class="entrada cresce" maxlength="80" aria-label="Outro atendimento" placeholder="Outro atendimento" autocomplete="off" bind:value={nome} oninput={() => (erro = '')} />
  <input class="entrada quanto" inputmode="decimal" aria-label="Preço do outro atendimento" placeholder="Preço" maxlength="14" autocomplete="off" bind:value={preco} oninput={() => (erro = '')} />
  <button class="bt" disabled={indo || nome.trim().length < 2}>Incluir</button>
</form>
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if semPreco}<p class="miudo">Sem preço também dá para marcar.</p>{/if}

{#if pop && alvo}
  <Pop capa="preco" titulo={TITULO[pop.q]} sub={pop.q === 'nome' ? '' : alvo.nome} de={pop.de} largura={320} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      {#if pop!.q === 'dura'}<div class="tempos">{#each TEMPOS as m (m)}<button type="button" class="pilula" aria-pressed={alvo!.duracao_min === m} onclick={() => { guardaDuracao(c, alvo!, String(m)); fecha(); }}>{duracao(m)}</button>{/each}</div>{/if}
      <form class="um" novalidate onsubmit={(e) => guarda(e, fecha)}>
        <label class="campo cresce"><span class={{ 'so-leitor': pop!.q !== 'dura' }}>{pop!.q === 'dura' ? 'Outro tempo' : TITULO[pop!.q]}</span><input class="entrada" data-foco maxlength={pop!.q === 'nome' ? 80 : 14} inputmode={pop!.q === 'preco' ? 'decimal' : 'text'} placeholder={pop!.q === 'preco' ? 'R$ 0,00' : ''} autocomplete="off" aria-invalid={ruim ? 'true' : undefined} bind:value={escrito} /></label>
        <button class="bt tinta">Guardar</button>
      </form>
      {#if ruim}<p class="ruim" role="alert">{ruim}</p>{/if}
      {#if pop!.q === 'preco' && alvo!.preco !== 0}<button type="button" class="bt solto nao" onclick={() => { guardaPreco(c, alvo!, '0'); fecha(); }}>Não é cobrado</button>{/if}
    {/snippet}
  </Pop>
{/if}

<style>
  .linha-preco {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 54px;
    padding: 6px 8px 6px 16px;
    border-bottom: 1px solid var(--linha);
  }
  .linha-preco p {
    flex: 1;
    min-width: 0;
    font-size: 15.5px;
    line-height: 1.75;
  }
  .so {
    flex: none;
    color: var(--tinta-3);
  }
  .outro {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 8px 10px 14px;
  }
  .outro .bt {
    flex: none;
  }
  .outro .cresce {
    min-width: 0;
  }
  .quanto {
    width: 96px;
    flex: none;
    text-align: right;
  }
  .erro,
  .miudo {
    padding: 0 16px 12px;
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
  .ruim {
    margin-top: 8px;
    color: var(--critico);
    font-size: 13px;
  }
  .nao {
    margin: 8px 0 0 -13px;
  }
  @media (max-width: 480px) {
    .quanto {
      width: 78px;
    }
  }
</style>
