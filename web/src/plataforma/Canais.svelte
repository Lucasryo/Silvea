<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { ha, type Canal } from './console';

  /** Para onde o alerta sai. O endereço é segredo: entra uma vez, fica cifrado e não volta para a tela. */
  const { manda }: { manda: boolean } = $props();
  let v = $state.raw<Canal[] | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: 'novo' | Canal; de: Origem } | null>(null);
  let nome = $state('');
  let tipo = $state<Canal['tipo']>('slack');
  let endereco = $state('');
  let nivel = $state<Canal['nivel']>('mal');
  let falha = $state('');
  let indo = $state(false);
  const olha = (): Promise<void> => le<{ itens: Canal[] }>('/plataforma/canais').then((r) => void ((v = r.itens), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void olha());
  const TIPO: Record<Canal['tipo'], string> = { slack: 'Slack', discord: 'Discord', outro: 'Outro sistema' };
  const DICA: Record<Canal['tipo'], string> = { slack: 'https://hooks.slack.com/services/...', discord: 'https://discord.com/api/webhooks/...', outro: 'https://exemplo.com/avisos' };
  async function faz(f: () => Promise<unknown>, disse: string, fecha?: () => void): Promise<void> {
    indo = true;
    falha = '';
    try {
      await f();
      fecha?.();
      avisos.mostra(disse);
    } catch (e) {
      if (fecha) falha = recado(e);
      else avisos.ruim(recado(e));
    }
    await olha();
    indo = false;
  }
  function abre(q: 'novo' | Canal, e: Event): void {
    nome = endereco = falha = '';
    nivel = q === 'novo' ? 'mal' : q.nivel;
    pop = { q, de: origemDe(e) };
  }
  /** O servidor responde bem mesmo quando o canal recusa: quem diz se chegou é a resposta, e não a falta de erro. */
  const prova = (c: Canal): Promise<void> => faz(async () => {
    const r = await pede<{ chegou: boolean; erro: string | null }>('POST', `/plataforma/canais/${c.id}/provar`, undefined, { repete: false });
    if (!r.chegou) throw new Error(`O teste não chegou: ${r.erro ?? 'o canal não respondeu'}`);
  }, 'O aviso de teste chegou lá.');
</script>

<div class="pagina-p">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
  {#if !v}{#if !erro}<Osso n={3} />{/if}
  {:else if !v.length}<Vazio titulo="Nenhum lugar ligado" texto="Ligue um canal do Slack, do Discord ou outro sistema. Assim o alerta chega mesmo com o painel fechado.">{#if manda}<button class="bt tinta" onclick={(e) => abre('novo', e)}>Ligar um canal</button>{/if}</Vazio>
  {:else}
    <div class="linha larga topo"><p class="apoio">Avisa quando abre e quando fecha. O grave insiste até alguém dizer que viu, e o que não chega é tentado de novo.</p>{#if manda}<button class="bt tinta" onclick={(e) => abre('novo', e)}>Ligar outro canal</button>{/if}</div>
    <ul>{#each v as c (c.id)}<li class={{ fora: !c.ativo }}><span class="cresce"><b>{c.nome}</b><small>{TIPO[c.tipo]}, {c.dica}. {c.nivel === 'mal' ? 'Só o que pede alguém na hora' : 'Recebe tudo'}.</small>{#if c.ultimo_erro}<small class="ruim">Não chegou {c.ultimo_em ? ha(c.ultimo_em) : ''}: {c.ultimo_erro}</small>{:else if c.ultimo_em}<small>Último aviso {ha(c.ultimo_em)}.</small>{:else}<small class="falta">Ainda não foi provado. Mande um teste.</small>{/if}</span>
      {#if manda}<button class="bt" disabled={indo || !c.ativo} onclick={() => prova(c)}>Mandar um teste</button><button class="bt solto" onclick={(e) => abre(c, e)}>Mudar</button>{/if}</li>{/each}</ul>{/if}
</div>
{#if pop}{const q = $derived(pop!.q)}<Pop capa="aviso" titulo={q === 'novo' ? 'Ligar um canal' : q.nome} de={pop.de} largura={420} onfecha={() => (pop = null)}>{#snippet children(fecha)}
  {#if q === 'novo'}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void faz(() => pede('POST', '/plataforma/canais', { nome: nome.trim(), tipo, endereco: endereco.trim(), nivel }, { repete: false }), 'Canal ligado. Mande um teste para conferir.', fecha); }}>
      <Segmento nome="Onde" cheio opcoes={[{ v: 'slack', t: 'Slack' }, { v: 'discord', t: 'Discord' }, { v: 'outro', t: 'Outro' }]} valor={tipo} onmuda={(t) => (tipo = t)} />
      <label class="campo"><span>Nome</span><input class="entrada" required minlength="2" maxlength="60" data-foco bind:value={nome} placeholder="Plantão" /></label>
      <label class="campo"><span>Endereço do webhook</span><input class="entrada" type="url" required autocomplete="off" placeholder={DICA[tipo]} bind:value={endereco} /></label>
      <div class="campo"><span>O que ele recebe</span><Segmento nome="O que ele recebe" cheio opcoes={[{ v: 'mal', t: 'Só o grave' }, { v: 'olhar', t: 'Tudo' }]} valor={nivel} onmuda={(n) => (nivel = n)} /></div>
      {#if falha}<p class="erro" role="alert">{falha}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>Ligar</button>
      <p class="miudo">Quem tem este endereço escreve no canal. Ele fica cifrado e não aparece de novo.</p>
    </form>
  {:else}<div class="pilha">
      <Segmento nome="O que ele recebe" cheio opcoes={[{ v: 'mal', t: 'Só o grave' }, { v: 'olhar', t: 'Tudo' }]} valor={q.nivel} onmuda={(n) => void faz(() => pede('PATCH', `/plataforma/canais/${q.id}`, { versao: q.versao, nivel: n }, { repete: false }), 'Mudado.', fecha)} />
      <button class="bt todo" data-foco disabled={indo} onclick={() => faz(() => pede('PATCH', `/plataforma/canais/${q.id}`, { versao: q.versao, ativo: !q.ativo }, { repete: false }), q.ativo ? 'Canal parado.' : 'Canal ligado.', fecha)}>{q.ativo ? 'Parar por enquanto' : 'Voltar a avisar'}</button>
      <button class="bt critico todo" disabled={indo} onclick={() => faz(() => pede('DELETE', `/plataforma/canais/${q.id}`, undefined, { repete: false }), 'Canal tirado.', fecha)}>Tirar este canal</button>
      {#if falha}<p class="erro" role="alert">{falha}</p>{/if}
    </div>{/if}
{/snippet}</Pop>{/if}

<style>
  .topo .bt {
    flex: none;
  }
  .topo {
    margin-bottom: 14px;
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  li {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    padding: 12px 16px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .cresce {
    min-width: min(100%, 260px);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ruim {
    color: var(--critico);
  }
  .falta {
    color: var(--atencao);
  }
  .fora b {
    color: var(--tinta-3);
  }
</style>
