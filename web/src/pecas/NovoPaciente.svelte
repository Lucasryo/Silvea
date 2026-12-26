<script lang="ts">
  import { aoChegar } from './chegada';
  import { pal } from '../areas/palavras.svelte';
  import { deLugar, type FichaBase, lugarVazio } from '../cadastro/campos';
  import { grava } from '../cadastro/grava';
  import Lugar from '../cadastro/Lugar.svelte';
  import Carteirinha from '../convenios/Carteirinha.svelte';
  import Escolhe from '../convenios/Escolhe.svelte';
  import { opcoes } from '../convenios/opcoes.svelte';
  import { pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import type { Id, Paciente } from '../nucleo/tipos';
  import { cpf } from '../pacientes/diz';

  /** Ficha nova: só o nome segura. O resto entra se a pessoa estiver com o documento na mão, ou depois. */
  const { nome: comeco = '', onpronto }: { nome?: string; onpronto: (p: Paciente) => void } = $props();
  // svelte-ignore state_referenced_locally
  let nome = $state(comeco);
  let nascimento = $state('');
  let telefone = $state('');
  let convenio = $state<Id | null>(null);
  let numero = $state('');
  let validade = $state('');
  let mais = $state(false);
  let doc = $state('');
  const v = $state(lugarVazio());
  let erro = $state('');
  let indo = $state(false);
  // O mesmo id em toda tentativa: apertar duas vezes não cria duas fichas.
  const id = uuid7();
  /** Criada, mas uma parte ainda não entrou: a próxima tentativa muda esta, em vez de criar outra. */
  let feita: Paciente | null = null;
  const quem = $derived(opcoes.itens?.find((o) => o.id === convenio)?.nome ?? '');

  async function salva(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (nome.trim().length < 3) return void (erro = 'Escreva o nome completo.');
    indo = true;
    erro = '';
    const corpo = { nome: nome.trim(), nascimento: nascimento || null, telefone: telefone.trim() || null, cpf: doc.trim() || null, convenio_id: convenio, convenio_validade: (convenio && validade) || null };
    try {
      feita = feita ? ((await grava(`/pacientes/${id}`, feita as unknown as FichaBase, corpo)) as unknown as Paciente) : await pede<Paciente>('POST', '/pacientes', { id, ...corpo }, { repete: true });
      const resto = { ...deLugar(v), ...(convenio && numero.trim() && { carteirinha: numero.trim() }) };
      if (Object.keys(resto).length) await grava(`/pacientes/${id}/ficha`, { versao: 0, faltam: {} }, resto);
      onpronto(feita);
    } catch (x) {
      erro = recado(x);
      // O que está errado pode estar no bloco fechado.
      if (doc || v.rua) mais = true;
    }
    indo = false;
  }
</script>

{#if pal.bicho}{#await import('../areas/animal/NovoAnimal.svelte') then { default: NovoAnimal }}<NovoAnimal nome={comeco} {onpronto} />{/await}
{:else}<form class="pilha" onsubmit={salva}>
  <label class="campo"><span>Nome completo</span><input class="entrada" bind:value={nome} autocomplete="off" data-foco {@attach aoChegar} aria-invalid={erro && nome.trim().length < 3 ? 'true' : undefined} /></label>
  <div class="dois">
    <label class="campo"><span>Nascimento</span><input class="entrada" type="date" bind:value={nascimento} /></label>
    <label class="campo"><span>Telefone</span><input class="entrada" type="tel" bind:value={telefone} autocomplete="off" placeholder="(11) 90000-0000" /></label>
  </div>
  <Escolhe valor={convenio} onmuda={(x) => { if (x !== convenio) numero = validade = ''; convenio = x; }} />
  {#if convenio}{#key convenio}<Carteirinha convenio={quem} pessoa={nome.trim()} bind:numero bind:validade />{/key}{/if}
  {#if mais}
    <section class="mais pilha sobe" aria-label="CPF e endereço">
      <label class="campo"><span>CPF</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" type="tel" autofocus maxlength="14" autocomplete="off" bind:value={doc} oninput={() => (doc = cpf(doc))} /></label>
      <Lugar {v} />
    </section>
  {:else}
    <button type="button" class="abre" aria-expanded="false" onclick={() => (mais = true)}><b>CPF e endereço</b><small>{pal.receita ? 'Receita e documento usam os dois.' : 'Os documentos usam os dois.'} Dá para completar depois.</small></button>
  {/if}
  <p class="erro" role="alert">{erro}</p>
  <div class="pe"><button class="bt tinta todo" disabled={indo}>{#if indo}<span class="girando"></span>{/if}Criar a ficha</button></div>
</form>{/if}

<style>
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .abre {
    display: grid;
    gap: 1px;
    min-height: var(--alvo);
    padding: 10px 14px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r);
    transition: background-color 160ms, border-color 160ms;
  }
  .abre:hover {
    border-color: var(--tinta-3);
    background: var(--nevoa);
  }
  .abre b {
    font-weight: 550;
  }
  .abre small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .mais {
    padding-top: 14px;
    border-top: 1px solid var(--linha);
  }
  /* Com o endereço aberto a ficha fica comprida, e criar continua à mão. */
  .pe {
    position: sticky;
    bottom: -20px;
    z-index: 1;
    margin: 0 -2px -12px;
    padding: 8px 2px 14px;
    background: var(--papel);
  }
  /* O botão preso não pode cobrir o campo em que se escreve. */
  form :global(.entrada) {
    scroll-margin-bottom: 88px;
  }
  .erro:empty {
    display: none;
  }
  /* Tela baixa: preso, o botão cobriria metade do que se lê. */
  @media (max-height: 640px) {
    .pe {
      position: static;
    }
  }
</style>
