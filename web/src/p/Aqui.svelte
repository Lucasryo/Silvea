<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import type { Clinica } from '../nucleo/tipos';
  import { insiste, usa, type Chave, type Porta } from './porta';
  import { erroDaData, leData, mascaraData, quatro } from './respostas';
  import { tela } from './tela.svelte';

  /**
   * Quem apontou a câmera para a televisão da sala diz o primeiro nome e a chave, e a recepção já sabe.
   * Em clínica de animal, é o nome dele e o fim do telefone do tutor. Onde vêm os dois, a pessoa diz quem chegou.
   */
  const { clinica, porta, onachou }: { clinica: Clinica; porta: Porta; onachou: (chave: Chave) => Promise<void> } = $props();
  let quem = $state<'eu' | 'animal'>('eu');
  let nome = $state('');
  let data = $state('');
  let fim = $state('');
  let erro = $state('');
  let velha = $state(false);
  let indo = $state(false);
  const animal = $derived(clinica.chave === 'telefone' || (clinica.chave === 'as_duas' && quem === 'animal'));
  const dia = $derived(leData(data));
  const torta = $derived(erroDaData(data));
  const chave = $derived<Chave | null>(animal ? (fim.length === 4 ? { telefone_final: fim } : null) : dia ? { nascimento: dia } : null);
  async function chega(): Promise<void> {
    const c = chave;
    if (!c || indo) return;
    indo = true;
    erro = '';
    try {
      const { link } = await insiste(() => pede<{ link: string }>('POST', '/p/aqui', { ...porta, nome, ...c }, { publica: true }), (e) => (tela.semRede = e));
      usa(link);
      await onachou(c);
    } catch (e) {
      velha = ehErro(e, 'porta_velha');
      erro = recado(e);
    }
    indo = false;
  }
</script>

<form class="corpo sobe" onsubmit={(e) => { e.preventDefault(); void chega(); }}>
  <h1>Chegou? Avise por aqui.</h1>
  <p class="diz">A recepção da {clinica.nome} fica sabendo na hora, e você acompanha {animal ? 'a vez dele' : 'a sua vez'} no celular.</p>
  {#if velha}
    <p class="erro" role="alert">{erro}</p>
  {:else}
    {#if clinica.chave === 'as_duas'}
      <div class="quem" role="radiogroup" aria-label="Quem veio se consultar">
        {#each [['eu', 'Eu'], ['animal', 'Meu animal']] as const as [v, t] (v)}<label class={{ sim: quem === v }}><input type="radio" name="quem" class="so-leitor" value={v} bind:group={quem} />{t}</label>{/each}
      </div>
    {/if}
    <!-- svelte-ignore a11y_autofocus -->
    <label class="campo"><span>{animal ? 'O nome dele' : 'Seu primeiro nome'}</span><input class="entrada grande" autocomplete={animal ? 'off' : 'given-name'} maxlength="60" autofocus bind:value={nome} /></label>
    {#if animal}<label class="campo"><span>Os quatro últimos números do seu telefone</span><input class="entrada grande" inputmode="numeric" autocomplete="off" maxlength="4" placeholder="0000" value={fim} oninput={(e) => (fim = e.currentTarget.value = quatro(e.currentTarget.value))} /></label>
    {:else}<label class="campo"><span>Quando você nasceu</span><input class="entrada grande" inputmode="numeric" autocomplete="off" placeholder="00/00/0000" value={data} oninput={(e) => { data = mascaraData(e.currentTarget.value); e.currentTarget.value = data; }} aria-invalid={torta ? true : undefined} /></label>{#if torta}<p class="erro" role="alert">{torta}</p>{/if}{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="chao"><button class="bt tinta todo" disabled={!chave || nome.trim().length < 2 || indo}>{indo ? 'Avisando' : 'Cheguei'}</button></div>
  {/if}
</form>

<style>
  .quem {
    display: flex;
    gap: 9px;
  }
  .quem label {
    flex: 1;
    display: grid;
    place-items: center;
    min-height: 48px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: #fff;
    font-weight: 600;
    cursor: pointer;
    transition: border-color 0.18s var(--curva), background-color 0.18s var(--curva);
  }
  .quem label.sim {
    border-color: var(--cor);
    background: var(--suave);
  }
  .quem label:focus-within {
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.35);
  }
  .grande {
    font-size: 1.35em;
    font-variant-numeric: tabular-nums;
  }
</style>
