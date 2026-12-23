<script lang="ts">
  import { onMount } from 'svelte';
  import { pede } from '../nucleo/api';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { uuid7 } from '../nucleo/id';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Pin from '../pecas/Pin.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import { enderecoRuim, type AvisoFora } from './tipos';
  import UmaVez from './UmaVez.svelte';
  import UmAviso from './UmAviso.svelte';

  /** Quem fica sabendo quando algo acontece aqui. Um de cada vez aberto, com as entregas e o que dá para fazer. */
  const { onmudou }: { onmudou: () => void } = $props();
  const f = new Fonte<{ itens: AvisoFora[]; eventos: { id: string; nome: string }[] }>(() => '/ligacoes/avisos');
  onMount(() => void f.olha());
  let vez = $state<'lista' | 'novo'>('lista');
  let aberto = $state<Id | null>(null);
  let feito = $state.raw<AvisoFora | null>(null);
  let nome = $state('');
  let endereco = $state('');
  let eventos = $state<string[]>([]);
  let leva = $state(false);
  let novo = uuid7();
  const ruim = $derived(endereco.length > 8 ? enderecoRuim(endereco) : '');
  const nomeDe = (id: string): string => f.v?.eventos.find((e) => e.id === id)?.nome ?? id;
  function comeca(): void {
    nome = endereco = '';
    eventos = [];
    leva = false;
    novo = uuid7();
    feito = null;
    vez = 'novo';
  }
  async function cria(pin: string): Promise<void> {
    feito = await pede<AvisoFora>('POST', '/ligacoes/avisos', { id: novo, nome: nome.trim(), endereco: endereco.trim(), eventos, leva_contato: leva, pin }, { repete: true });
    aberto = feito.id;
    vez = 'lista';
    onmudou();
    await f.olha();
  }
  async function mudou(x?: AvisoFora): Promise<void> {
    if (x?.segredo) feito = x;
    onmudou();
    await f.olha();
  }
</script>

{#if vez === 'novo'}
  <div class="pilha surge">
    <label class="campo"><span>Quem vai receber</span><input class="entrada" data-foco maxlength="60" placeholder="Planilha do financeiro" bind:value={nome} /></label>
    <label class="campo"><span>Endereço que o outro sistema deu</span><input class="entrada" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="2000" placeholder="https://" aria-invalid={!!ruim} bind:value={endereco} /><small class={{ mal: ruim }}>{ruim || 'Na outra ferramenta costuma se chamar webhook. Guardamos cifrado e mostramos só o fim.'}</small></label>
    <fieldset><legend>Avisar quando</legend><div class="eventos">{#each f.v?.eventos ?? [] as e (e.id)}<label><input type="checkbox" value={e.id} bind:group={eventos} /><span>{e.nome}</span></label>{/each}</div></fieldset>
    <label class="leva"><input type="checkbox" bind:checked={leva} /><span><b>Levar nome e telefone</b><small>Sem marcar, vai só o número do registro. Marque se quem recebe precisa falar com a pessoa.</small></span></label>
    <Pin acao="Criar o aviso" pronto={nome.trim().length > 1 && !!endereco.trim() && !enderecoRuim(endereco) && eventos.length > 0} onassina={cria} />
    <button class="bt todo" onclick={() => (vez = 'lista')}>Voltar</button>
  </div>
{:else}
  <Espera {f} n={2} />
  {#if feito?.segredo}<UmaVez nome="O segredo de {feito.nome}" valor={feito.segredo} foco nota="Serve para o outro sistema conferir que o aviso veio mesmo daqui. Esta é a única vez que ele aparece." />{/if}
  {#if f.v}
    {#if !f.v.itens.length}<p>Nenhum aviso ainda. Crie um para outro sistema ficar sabendo na hora: um horário marcado, um pagamento, um contato novo.</p>{/if}
    <ul>{#each f.v.itens as a (a.id)}<li><button class="cabeca" aria-expanded={aberto === a.id} onclick={() => (aberto = aberto === a.id ? null : a.id)}><span class="cresce"><b>{a.nome}</b><small>{a.endereco}</small></span><span class={['estado', { mal: !a.ativo || a.falhando_desde }]}>{!a.ativo ? 'Desligado' : a.falhando_desde ? 'Falhando' : a.certas ? `${plural(a.certas, 'entregue', 'entregues')} em 24 h` : 'Ligado'}</span></button>
      {#if aberto === a.id}<UmAviso {a} {nomeDe} todos={f.v!.eventos} onmudou={mudou} onsaiu={() => { aberto = null; feito = null; void mudou(); }} />{/if}</li>{/each}</ul>
    <button class={['bt', 'todo', { tinta: !feito?.segredo && !aberto }]} data-foco={!feito || undefined} onclick={comeca}>Criar um aviso</button>
  {/if}
{/if}

<style>
  .pilha {
    gap: 16px;
  }
  li {
    border-top: 1px solid var(--linha);
  }
  li:last-child {
    border-bottom: 1px solid var(--linha);
  }
  .cabeca {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 56px;
    padding: 9px 0;
    text-align: left;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.45;
    overflow-wrap: anywhere;
  }
  .estado {
    flex: none;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .mal {
    color: var(--atencao);
    font-weight: 600;
  }
  legend {
    margin-bottom: 6px;
    font-weight: 500;
  }
  .eventos {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 16px;
  }
  .eventos label,
  .leva {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    cursor: pointer;
  }
  .leva {
    align-items: flex-start;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  .leva:has(:checked) {
    border-color: var(--cor);
    background: var(--suave);
  }
  input[type='checkbox'] {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  @media (max-width: 480px) {
    .eventos {
      grid-template-columns: 1fr;
    }
  }
  @media (pointer: coarse) {
    .eventos label {
      min-height: 44px;
    }
  }
</style>
