<script lang="ts">
  import { onMount } from 'svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Pin from '../pecas/Pin.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import { muda, podeEmPalavras, quandoFoi, venceDe, type Chave } from './tipos';
  import UmaVez from './UmaVez.svelte';

  /** As chaves que outros sistemas usam para pedir. A chave inteira aparece uma vez; depois, só o começo dela. */
  const { onmudou }: { onmudou: () => void } = $props();
  const f = new Fonte<{ itens: Chave[]; alcances: { id: string; texto: string }[] }>(() => '/ligacoes/chaves');
  onMount(() => void f.olha());
  let vez = $state<'lista' | 'nova'>('lista');
  let feita = $state.raw<Chave | null>(null);
  let nome = $state('');
  let alcance = $state<string[]>([]);
  let dias = $state<'90' | '365' | '730'>('365');
  let novo = uuid7();
  let corta = $state<Id | null>(null);
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  let antigas = $state(false);
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  const valem = $derived((f.v?.itens ?? []).filter((k) => !k.cortada_em && !venceDe(k.expira_em, sessao.agora).foi));
  const foram = $derived((f.v?.itens ?? []).filter((k) => !valem.includes(k)));
  const partes = $derived([{ t: 'Só olhar', v: f.v?.alcances.filter((a) => !muda(a.id)) ?? [] }, { t: 'Mudar alguma coisa', v: f.v?.alcances.filter((a) => muda(a.id)) ?? [] }]);
  function comeca(): void {
    nome = '';
    alcance = [];
    dias = '365';
    novo = uuid7();
    vez = 'nova';
  }
  async function cria(pin: string): Promise<void> {
    feita = await pede<Chave>('POST', '/ligacoes/chaves', { id: novo, nome: nome.trim(), alcance, dias: Number(dias), pin }, { repete: true });
    vez = 'lista';
    onmudou();
    void f.olha();
  }
  async function corte(k: Chave): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('DELETE', `/ligacoes/chaves/${k.id}`, { motivo: motivo.trim() }, { repete: false });
      corta = null;
      avisos.mostra(`${k.nome}: cortada. Quem usava já não entra.`);
      onmudou();
      await f.olha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#if vez === 'nova'}
  <div class="pilha surge">
    <label class="campo"><span>Quem vai usar</span><input class="entrada" data-foco maxlength="60" placeholder="Site da clínica, planilha do financeiro" bind:value={nome} /><small>Uma chave para cada sistema. Assim dá para cortar um sem parar os outros.</small></label>
    <fieldset><legend>O que ela pode</legend><div class="partes">{#each partes as p (p.t)}<div><h4>{p.t}</h4>{#each p.v as a (a.id)}<label><input type="checkbox" value={a.id} bind:group={alcance} /><span>{a.texto}</span></label>{/each}</div>{/each}</div></fieldset>
    <div class="campo"><span>Vale por</span><Segmento nome="Vale por" opcoes={[{ v: '90', t: '3 meses' }, { v: '365', t: '1 ano' }, { v: '730', t: '2 anos' }]} valor={dias} onmuda={(x) => (dias = x)} /></div>
    <Pin acao="Criar a chave" pronto={nome.trim().length > 1 && alcance.length > 0} onassina={cria} />
    <button class="bt todo" onclick={() => (vez = 'lista')}>Voltar</button>
  </div>
{:else}
  <Espera {f} n={2} />
  {#if feita?.chave}<UmaVez nome="A chave de {feita.nome}" valor={feita.chave} foco nota="Esta é a única vez que ela aparece. Cole no outro sistema agora; se perder, faça outra." /><p class="apoio">O outro sistema manda a chave no cabeçalho <code>Authorization: Bearer</code>. O manual para quem programa está em <code>{location.origin}/api/v1/aberta/openapi.json</code>.</p>{/if}
  {#if f.v}
    {#if !valem.length && !feita}<p>Nenhuma chave ainda. Crie uma quando outro sistema precisar olhar a agenda, marcar horário ou trazer um contato.</p>{/if}
    <ul>{#each valem as k (k.id)}{const p = $derived(venceDe(k.expira_em, sessao.agora))}<li><div class="linha"><b class="cresce">{k.nome}</b><code>{k.comeco}...</code></div><p>{podeEmPalavras(k.alcance)}.</p><div class="linha quebra pe"><span class="cresce">{#if k.quem_ativo === false}<em>Parada: {k.quem} saiu da equipe.</em> {/if}{k.usada_em ? `Usada ${quando(k.usada_em)}${k.usos_hoje ? `, ${plural(k.usos_hoje, 'vez', 'vezes')} hoje` : ''}` : 'Ninguém usou ainda'}. <em class={{ perto: p.perto }}>{p.t}.</em></span>{#if corta !== k.id}<button class="bt solto" onclick={() => { corta = k.id; motivo = erro = ''; }}>Cortar</button>{/if}</div>
      {#if corta === k.id}<form class="corte surge" onsubmit={(e) => { e.preventDefault(); void corte(k); }}><label class="campo"><span>Por que cortar</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" autofocus maxlength="300" placeholder="Trocamos de sistema" bind:value={motivo} /><small>Para na próxima vez que ela for usada, e não volta. Para religar, faça outra.</small></label>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<div class="linha"><button class="bt critico" disabled={indo || motivo.trim().length < 3}>Cortar {k.nome}</button><button type="button" class="bt" onclick={() => (corta = null)}>Deixar</button></div></form>{/if}</li>{/each}</ul>
    <button class={['bt', 'todo', { tinta: !feita }]} data-foco={!feita || undefined} onclick={() => { feita = null; comeca(); }}>Criar uma chave</button>
    {#if foram.length}<button class="bt solto velhas" aria-expanded={antigas} onclick={() => (antigas = !antigas)}>{antigas ? 'Esconder' : 'Ver'} {plural(foram.length, 'chave que não vale mais', 'chaves que não valem mais')}</button>{#if antigas}<ul class="surge">{#each foram as k (k.id)}<li class="foi"><div class="linha"><b class="cresce">{k.nome}</b><span>{k.cortada_em ? `Cortada ${quando(k.cortada_em)}` : `Venceu ${quando(k.expira_em)}`}</span></div></li>{/each}</ul>{/if}{/if}
  {/if}
{/if}

<style>
  .pilha {
    gap: 16px;
  }
  li {
    padding: 13px 0;
    border-top: 1px solid var(--linha);
  }
  li:last-child {
    border-bottom: 1px solid var(--linha);
  }
  li b {
    font-weight: 600;
  }
  li p {
    margin-top: 3px;
  }
  code {
    font: 13px/1.4 ui-monospace, 'SF Mono', Menlo, monospace;
    overflow-wrap: anywhere;
  }
  li code,
  .pe,
  .foi {
    color: var(--tinta-2);
  }
  .pe {
    min-height: 34px;
    font-size: 13px;
  }
  .pe .bt {
    margin-right: -10px;
  }
  em {
    font-style: normal;
  }
  .perto {
    color: var(--atencao);
    font-weight: 600;
  }
  .corte {
    display: grid;
    gap: 12px;
    margin-top: 8px;
    padding: 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  legend {
    margin-bottom: 8px;
    font-weight: 500;
  }
  h4 {
    margin-bottom: 4px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
  }
  .partes {
    display: grid;
    gap: 14px;
  }
  .partes label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    cursor: pointer;
  }
  input[type='checkbox'] {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .velhas {
    justify-self: start;
    margin-left: -10px;
  }
  @media (pointer: coarse) {
    .partes label {
      min-height: 44px;
    }
  }
</style>
