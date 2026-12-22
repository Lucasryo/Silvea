<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Cargo, Eu } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  const { eu, de, onfecha }: { eu: Eu; de: Origem | undefined; onfecha: () => void } = $props();
  const CARGO: Record<Cargo, string> = { Recepcao: 'Recepção', Profissional: 'Quem atende', Enfermagem: 'Enfermagem', Financeiro: 'Financeiro', Gerencia: 'Gerência' };
  let parte = $state<'' | 'pin' | 'senha'>('');
  let a = $state('');
  let b = $state('');
  let erro = $state('');
  let indo = $state(false);
  const assina = $derived(sessao.pode('Prescrever') || sessao.pode('EditarProntuario'));

  function abre(p: typeof parte): void {
    parte = p;
    a = b = erro = '';
  }
  async function salva(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (parte === 'pin' && !/^\d{4,6}$/.test(b)) return void (erro = 'O PIN tem de 4 a 6 números.');
    if (parte === 'senha' && b.length < 8) return void (erro = 'Use pelo menos 8 letras ou números.');
    indo = true;
    erro = '';
    try {
      if (parte === 'pin') await pede('PUT', '/eu/pin', { senha: a, pin: b });
      else await pede('PUT', '/eu/senha', { atual: a, nova: b });
      avisos.mostra(parte === 'pin' ? 'PIN novo guardado.' : 'Senha nova guardada. Os outros aparelhos saíram.');
      fecha();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop titulo={eu.usuario.nome} limpo {de} largura={340} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <div class="linha quem">
        <Rosto nome={eu.usuario.nome} t={52} />
        <div class="cresce"><h2>{eu.usuario.nome}</h2><p class="apoio">{CARGO[eu.usuario.cargo]}</p><p class="miudo corta">{eu.usuario.email}</p></div>
      </div>
      {#if parte}
        {#key parte}
          <form class="pilha sobe" onsubmit={(e) => salva(e, fecha)}>
            <label class="campo"><span>Senha de agora</span><input class="entrada" type="password" autocomplete="current-password" bind:value={a} required /></label>
            <label class="campo">
              <span>{parte === 'pin' ? 'PIN novo, de 4 a 6 números' : 'Senha nova'}</span>
              <input class="entrada" type="password" inputmode={parte === 'pin' ? 'numeric' : undefined} maxlength={parte === 'pin' ? 6 : 128} autocomplete="new-password" bind:value={b} required />
            </label>
            {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
            <div class="linha"><button type="button" class="bt cresce" onclick={() => abre('')}>Voltar</button><button class="bt tinta cresce" disabled={indo}>Guardar</button></div>
          </form>
        {/key}
      {:else}
        <div class="lista">
          {#if assina}<button data-foco onclick={() => abre('pin')}><Icone nome="cadeado" /><span>Trocar o PIN<small>É com ele que você assina</small></span></button>{/if}
          <button onclick={() => abre('senha')}><Icone nome="olho" /><span>Trocar a senha<small>Sai dos outros aparelhos</small></span></button>
          <button onclick={() => sessao.sai()}><Icone nome="sair" /><span>Sair</span></button>
        </div>
      {/if}
    </div>
  {/snippet}
</Pop>

<style>
  .quem {
    gap: 14px;
    padding-top: 12px;
  }
  .lista {
    margin: 0 -10px -8px;
    padding-top: 8px;
    border-top: 1px solid var(--linha);
  }
  .lista button {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 54px;
    padding: 6px 12px;
    border-radius: 12px;
    font-weight: 600;
  }
  .lista button:hover {
    background: var(--nevoa);
  }
  small {
    display: block;
    font-size: 13px;
    font-weight: 400;
    color: var(--tinta-2);
  }
</style>
