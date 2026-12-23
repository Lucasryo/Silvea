<script lang="ts">
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { primeiro } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Convite from './Convite.svelte';
  import { enderecoDe, slugDe } from './dados';
  import EscolhePlano from './EscolhePlano.svelte';

  /** Uma clínica nova em uma tela só. O endereço nasce do nome, e o convite se escreve ao lado. */
  const { planos, de, onfecha, onmudou }: { planos: Plano[]; de?: Origem | undefined; onfecha: () => void; onmudou: (c: ClinicaDaPlataforma) => void } = $props();
  const id = uuid7();
  let nome = $state('');
  let meu = $state<string | null>(null);
  const slug = $derived(meu ?? slugDe(nome));
  let area = $state('');
  let responsavel = $state('');
  let email = $state('');
  // svelte-ignore state_referenced_locally
  let plano = $state(planos[1]?.id ?? planos[0]?.id ?? '');
  let erro = $state('');
  let ondeErro = $state('');
  let indo = $state(false);
  let senha = $state<string | null>(null);
  let pronta = $state(false);
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = ondeErro = '';
    try {
      const n = await pede<ClinicaDaPlataforma & { senha_inicial: string | null }>('POST', '/plataforma/clinicas', { id, nome: nome.trim(), slug, plano, area: area.trim() || null, responsavel: responsavel.trim(), email: email.trim() }, { repete: true });
      senha = n.senha_inicial;
      pronta = true;
      onmudou(n);
    } catch (x) {
      erro = recado(x);
      ondeErro = ehErro(x, 'slug_repetido', 'slug_reservado', 'slug_invalido') ? 'slug' : ehErro(x, 'email_invalido') ? 'email' : '';
    }
    indo = false;
  }
</script>

<Pop titulo={pronta ? `${nome.trim()} já tem endereço` : 'Clínica nova'} sub={pronta ? `Mande o convite a ${primeiro(responsavel.trim())}. A senha aparece só agora.` : 'A agenda, o horário e os tipos de consulta já nascem prontos.'} tipo="centro" {de} largura={pronta ? 500 : 860} {onfecha}>
  {#snippet children(fecha)}
    {#if pronta}
      <div class="pilha">
        <Convite nome={nome.trim()} {slug} responsavel={responsavel.trim()} email={email.trim()} {senha} />
        {#if !senha}<p class="apoio">Alguém dessa clínica já entrou e tem a própria senha.</p>{/if}
        <button class="bt solto todo" onclick={fecha}>Já mandei</button>
      </div>
    {:else}
      <div class="lado">
        <form class="pilha" id="nova" onsubmit={cria}>
          <label class="campo"><span>Nome da clínica</span><input class="entrada" required minlength="2" maxlength="80" autocomplete="off" data-foco bind:value={nome} /></label>
          <label class="campo"><span>Endereço</span><span class={['juntos', { ruim: ondeErro === 'slug' }]}><input aria-label="Endereço" aria-invalid={ondeErro === 'slug' || undefined} required maxlength="40" autocomplete="off" spellcheck="false" value={slug} oninput={(e) => { meu = e.currentTarget.value.toLowerCase().replace(/[^a-z0-9-]/g, ''); e.currentTarget.value = meu; if (!meu) meu = null; }} /><small>{enderecoDe('')}</small></span></label>
          <label class="campo"><span>O que ela atende</span><input class="entrada" maxlength="80" placeholder="Odontologia, fisioterapia" bind:value={area} /></label>
          <div class="par"><label class="campo"><span>Quem responde</span><input class="entrada" required minlength="2" maxlength="120" autocomplete="off" bind:value={responsavel} /></label>
            <label class="campo"><span>E-mail dessa pessoa</span><input class="entrada" type="email" required maxlength="200" autocomplete="off" aria-invalid={ondeErro === 'email' || undefined} bind:value={email} /></label></div>
          <div class="campo"><span>Plano</span><EscolhePlano {planos} valor={plano} onmuda={(x) => (plano = x)} /></div>
          {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
          <button class="bt tinta todo" disabled={indo || !slug || !plano}>Criar a clínica</button>
        </form>
        <aside><Convite nome={nome.trim()} {slug} responsavel={responsavel.trim()} email={email.trim()} senha={null} /></aside>
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  .lado {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 330px;
    gap: 28px;
    align-items: start;
  }
  .par {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .juntos {
    display: flex;
    align-items: center;
    min-height: var(--alvo-g);
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .juntos:focus-within {
    border-color: var(--cor);
    box-shadow: 0 0 0 3px var(--suave);
  }
  .ruim {
    border-color: var(--critico);
  }
  .juntos input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 0 0 12px;
    border: 0;
    outline: 0;
    background: none;
    font: inherit;
  }
  .juntos small {
    padding: 0 12px 0 2px;
    color: var(--tinta-2);
    white-space: nowrap;
  }
  @media (max-width: 820px) {
    .lado {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      display: none;
    }
  }
  @media (max-width: 480px) {
    .par {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
