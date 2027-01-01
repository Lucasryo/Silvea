<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { AUMENTAR, podeAumentar } from '../ligacoes/cheio';
  import { CARGOS } from '../modulos/regra';
  import { pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Cargo } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Entrega from './Entrega.svelte';
  import { DIZ_CARGO, podeDeixar, senhaNova } from './permissoes';

  /** Pessoa nova em três respostas. No fim, um recado pronto com o que ela precisa para entrar. */
  const { de, onfecha, onpronto, comeca = null }: { de: Origem; /** O cargo que já vem escolhido. */ comeca?: Cargo | null; onfecha: () => void; onpronto: (p: PessoaDaEquipe) => void } = $props();
  let nome = $state('');
  let email = $state('');
  // svelte-ignore state_referenced_locally
  let cargo = $state<Cargo | null>(comeca);
  const senha = senhaNova();
  let erro = $state('');
  /** O plano encheu, e quem está aqui pode resolver. */
  let aumenta = $state(false);
  let indo = $state(false);
  let pronta = $state.raw<PessoaDaEquipe | null>(null);
  const id = uuid7();
  const cargos = $derived(CARGOS.filter((c) => podeDeixar({ cargo: sessao.eu!.usuario.cargo, tem: sessao.eu!.permissoes }, { cargo: c.v, mais: [], menos: [] }, null)));
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!cargo) return void (erro = 'Escolha o cargo. Dá para ajustar depois.');
    indo = true;
    erro = '';
    aumenta = false;
    try {
      pronta = await pede<PessoaDaEquipe>('POST', '/equipe', { id, nome: nome.trim(), email: email.trim(), cargo, senha }, { repete: true });
      onpronto(pronta);
      // Quem trabalhava só agora tem equipe: o menu ganha a recepção e os recados.
      if (pal.sozinho) void sessao.abre();
    } catch (x) {
      erro = recado(x);
      aumenta = podeAumentar(x);
    }
    indo = false;
  }
</script>

<Pop capa="ficha" titulo={pronta ? `Entregue a ${primeiro(pronta.nome)}` : 'Pessoa nova'} sub={pronta ? 'A senha aparece só agora.' : ''} {de} tipo="centro" largura={440} {onfecha}>
  {#snippet children(fecha)}
    {#if pronta}
      <Entrega nome={pronta.nome} email={pronta.email} {senha} onentregue={() => { fecha(); festa.mostra(`${primeiro(pronta!.nome)} é da equipe`, 'O primeiro acesso já está a caminho.'); }} />
    {:else}
      <form class="pilha" onsubmit={cria}>
        <label class="campo"><span>Nome</span><input class="entrada" maxlength="120" autocomplete="off" required data-foco bind:value={nome} placeholder="Como aparece para o {pal.dono}" /></label>
        <label class="campo"><span>E-mail</span><input class="entrada" type="email" maxlength="160" autocomplete="off" required bind:value={email} /></label>
        <div class="campo"><span>Cargo</span>
          <div role="radiogroup" aria-label="Cargo">{#each cargos as c (c.v)}<button type="button" role="radio" aria-checked={cargo === c.v} onclick={() => (cargo = c.v)}><b>{c.t}</b><small>{DIZ_CARGO[c.v]}</small></button>{/each}</div></div>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if aumenta}<button type="button" class="bt todo" onclick={() => { fecha(); rota.vai(AUMENTAR); }}>Aumentar o plano</button>{/if}
        <button class="bt tinta todo" disabled={indo}>Criar o acesso</button>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  [role='radio'] {
    display: grid;
    width: 100%;
    min-height: 46px;
    padding: 8px 14px;
    border: 1px solid var(--linha);
    text-align: left;
    align-content: center;
  }
  [role='radio']:first-child {
    border-radius: var(--r) var(--r) 0 0;
  }
  [role='radio']:last-child {
    border-radius: 0 0 var(--r) var(--r);
  }
  [role='radio'] + [role='radio'] {
    margin-top: -1px;
  }
  [aria-checked='true'] {
    position: relative;
    border-color: var(--cor);
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
</style>
