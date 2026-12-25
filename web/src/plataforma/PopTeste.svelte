<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { dizTeste, zap, type EmTeste } from './abertura';

  /** O fim do teste é decisão de gente. Só leitura nunca prende nada: a clínica continua vendo e levando tudo. */
  const { t, de, onfecha, onmudou }: { t: EmTeste; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  let lendo = $state(false);
  let aviso = $state('O período de teste terminou. Dá para ver e levar tudo. Para voltar a escrever, fale com a Silvea.');
  let erro = $state('');
  let indo = $state(false);
  async function faz(m: Record<string, unknown>, disse: string, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', `/plataforma/clinicas/${t.id}/teste`, { versao: t.versao, ...m }, { repete: false });
      avisos.mostra(disse);
      onmudou();
      fecha();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga')) onmudou();
    }
    indo = false;
  }
  const recadoDoFim = $derived(`Oi${t.responsavel ? `, ${t.responsavel.split(' ')[0]}` : ''}. O teste da ${t.nome} na Silvea ${t.dias < 0 ? 'terminou' : 'termina'} em ${diaCheio(t.teste_ate)}. Tudo o que você escreveu continua seu. Quer seguir com a gente?`);
</script>

<Pop titulo={t.nome} sub="{dizTeste(t)}. O teste vai até {diaCheio(t.teste_ate)}." {de} largura={380} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if !lendo}
        <button class="bt tinta todo" data-foco disabled={indo} onclick={() => faz({ faz: 'cliente' }, `${t.nome} é cliente. O prazo saiu.`, fecha)}>Virou cliente</button>
        <div class="campo"><span>Dar mais dias, contados de hoje</span><div class="linha">{#each [7, 14, 30] as n (n)}<button class="pilula" disabled={indo} onclick={() => faz({ faz: 'estender', dias: n }, `${t.nome} tem mais ${n} dias.`, fecha)}>{n} dias</button>{/each}</div></div>
        {#if !t.teste_aviso_em}
          <div class="campo"><span>Avisar a clínica</span><div class="linha">{#if t.telefone}<a class="bt" href={zap(recadoDoFim, t.telefone)} target="_blank" rel="noreferrer">Escrever no WhatsApp</a>{/if}<button class="bt" disabled={indo} onclick={() => faz({ faz: 'avisei' }, 'Anotado que a clínica foi avisada.', fecha)}>Já avisei</button></div></div>
        {/if}
        {#if t.situacao !== 'suspensa'}<div class="fim"><button class="bt link" disabled={!t.pode_leitura} onclick={() => (lendo = true)}>Deixar só para leitura</button><small>{t.pode_leitura ? 'Ela continua vendo e levando tudo.' : 'Só depois do prazo, e com o aviso dado há pelo menos 3 dias.'}</small></div>{/if}
      {:else}
        <label class="campo surge"><span>O que a clínica lê na tela</span><textarea class="entrada" rows="4" maxlength="300" data-foco bind:value={aviso}></textarea></label>
        <p class="apoio">Ninguém escreve mais nada até o prazo voltar. Ver, imprimir e levar todos os dados continua funcionando.</p>
        <div class="linha"><button class="bt tinta cresce" disabled={indo || aviso.trim().length < 3} onclick={() => faz({ faz: 'leitura', aviso: aviso.trim() }, `${t.nome} ficou só para leitura.`, fecha)}>Deixar só para leitura</button><button class="bt" onclick={() => (lendo = false)}>Voltar</button></div>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .linha {
    flex-wrap: wrap;
  }
  .fim {
    padding-top: 12px;
    border-top: 1px solid var(--linha);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  textarea {
    height: auto;
    padding-block: 10px;
    resize: vertical;
  }
</style>
