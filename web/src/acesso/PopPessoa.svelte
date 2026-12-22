<script lang="ts">
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { CARGOS } from '../modulos/regra';
  import { pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Cargo } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { DIZ_CARGO, senhaNova } from './permissoes';

  /** Pessoa nova em três respostas. No fim, um recado pronto com o que ela precisa para entrar. */
  const { de, onfecha, onpronto }: { de: Origem; onfecha: () => void; onpronto: (p: PessoaDaEquipe) => void } = $props();
  let nome = $state('');
  let email = $state('');
  let cargo = $state<Cargo | null>(null);
  const senha = senhaNova();
  let erro = $state('');
  let indo = $state(false);
  let pronta = $state.raw<PessoaDaEquipe | null>(null);
  const id = uuid7();
  const cargos = $derived(CARGOS.filter((c) => c.v !== 'Gerencia' || sessao.eu?.usuario.cargo === 'Gerencia'));
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!cargo) return void (erro = 'Escolha o cargo. Dá para ajustar depois.');
    indo = true;
    erro = '';
    try {
      pronta = await pede<PessoaDaEquipe>('POST', '/equipe', { id, nome: nome.trim(), email: email.trim(), cargo, senha }, { repete: true });
      onpronto(pronta);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
  async function copia(): Promise<void> {
    await navigator.clipboard.writeText(`${primeiro(pronta!.nome)}, seu acesso na ${sessao.clinica!.nome}:\n${location.origin}\nE-mail: ${pronta!.email}\nSenha: ${senha}\nTroque a senha e crie o seu PIN em Minha conta.`).then(() => avisos.mostra('Copiado. Mande só para a pessoa.'), () => avisos.ruim('O navegador não deixou copiar.'));
  }
</script>

<Pop titulo={pronta ? `Entregue a ${primeiro(pronta.nome)}` : 'Pessoa nova'} sub={pronta ? 'A senha aparece só agora.' : ''} {de} tipo="gaveta" largura={440} {onfecha}>
  {#snippet children(fecha)}
    {#if pronta}
      <dl><dt>Endereço</dt><dd>{location.host}</dd><dt>E-mail</dt><dd>{pronta.email}</dd><dt>Senha</dt><dd class="senha">{senha}</dd></dl>
      <div class="pilha"><button class="bt tinta todo" data-foco onclick={copia}><Icone nome="copia" t={18} />Copiar o recado pronto</button><button class="bt todo" onclick={() => { fecha(); festa.mostra(`${primeiro(pronta!.nome)} é da equipe`, 'O primeiro acesso já está a caminho.'); }}>Já entreguei</button></div>
    {:else}
      <form class="pilha" onsubmit={cria}>
        <label class="campo"><span>Nome</span><input class="entrada" maxlength="120" autocomplete="off" required data-foco bind:value={nome} placeholder="Como aparece para o paciente" /></label>
        <label class="campo"><span>E-mail</span><input class="entrada" type="email" maxlength="160" autocomplete="off" required bind:value={email} /></label>
        <div class="campo"><span>Cargo</span>
          <div role="radiogroup" aria-label="Cargo">{#each cargos as c (c.v)}<button type="button" role="radio" aria-checked={cargo === c.v} onclick={() => (cargo = c.v)}><b>{c.t}</b><small>{DIZ_CARGO[c.v]}</small></button>{/each}</div></div>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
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
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 10px 20px;
    margin-bottom: 20px;
    padding: 18px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .senha {
    font-size: 16px;
    letter-spacing: 0.01em;
  }
</style>
