<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes as emPartes } from '../nucleo/tempo';
  import type { RespostasDele } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { ehContato, emFrase } from './contou';

  /** O que a pessoa contou no celular antes de chegar. É palavra dela: nada daqui entra na ficha sozinho. */
  interface Props { x: RespostasDele; de: Origem; leitura: boolean; onfecha: () => void; onpuxa: (t: string) => void; onconfere: () => void }
  const { x, de, leitura, onfecha, onpuxa, onconfere }: Props = $props();
  const r = $derived(x.respostas!);
  let puxou = $state(false);
  let erro = $state('');
  let indo = $state(false);
  const AJUDAS: Record<string, string> = { letra: 'Letra maior', calma: 'Um lugar mais calmo para esperar', roda: 'Acesso para cadeira de rodas', libras: 'Intérprete de Libras' };
  const conta = $derived([r.motivo, r.conta].filter(Boolean).join('. '));
  const daArea = $derived((x.perguntas ?? []).filter((c) => !ehContato(c)));
  /** O que o botão põe no texto: o motivo e as da profissão, numa história só. */
  const frase = $derived(emFrase(x));
  const partes = $derived([
    ['Numa emergência, chamar', x.perguntas?.find(ehContato)?.resposta ?? ''],
    ['Alergia', r.alergia === 'sim' ? (r.alergias ?? []).map((a) => [a.substancia, a.reacao].filter(Boolean).join(': ')).join('\n') : r.alergia === 'nao' ? 'Diz que não tem' : 'Não sabe dizer'],
    ['Remédios que toma', r.sem_remedio ? 'Nenhum' : (r.remedios ?? []).join('\n')],
    [pal.bicho ? 'Como chamar o tutor' : 'Como quer ser chamado', r.chamar ?? ''],
    ['Ajuda na chegada', (r.ajudas ?? []).map((k) => AJUDAS[k] ?? k).join('\n')],
    ['Cadastro que mudou', Object.values(r.cadastro ?? {}).filter(Boolean).join('\n')],
  ].filter(([, v]) => v) as [string, string][]);
  async function confere(fecha: () => void): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await pede('POST', `/preconsultas/${x.compromisso_id}/conferir`, { versao: x.versao });
      avisos.mostra('Respostas conferidas');
      onconfere();
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo="Contou antes de chegar" sub={x.enviada_em ? `${pal.bicho ? 'O tutor respondeu' : 'Respondeu'} no celular ${emPartes(x.enviada_em, sessao.fuso).dia === sessao.hoje ? '' : `${diaFalado(emPartes(x.enviada_em, sessao.fuso).dia, sessao.hoje).toLowerCase()}, `}às ${horaDe(x.enviada_em, sessao.fuso)}` : ''} {de} largura={440} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      {#if frase}
        <section class="fala sobe">
          {#if conta}<p>{conta}</p>{/if}
          {#if daArea.length}<dl class="area">{#each daArea as c (c.id)}<div><dt>{c.pergunta}</dt><dd>{c.resposta}</dd></div>{/each}</dl>{/if}
          {#if !leitura}<button class="bt" disabled={puxou} onclick={() => { onpuxa(frase); puxou = true; }}>{puxou ? 'Já está no texto' : 'Pôr no texto'}</button>{/if}
        </section>
      {/if}
      <dl>{#each partes as [t, v], n (t)}<div class="sobe" style:--i={n + 1}><dt>{t}</dt><dd>{v}</dd></div>{/each}</dl>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if x.situacao === 'conferida'}<p class="apoio linha">Conferida{x.conferida_por ? ` por ${x.conferida_por}` : ''}</p>
      {:else}<p class="miudo">Depois disso {pal.bicho ? 'o tutor' : 'a pessoa'} não muda mais as respostas. Alergia nova se registra no cartão de alergia.</p>{/if}
    </div>
  {/snippet}
  {#snippet pe(fecha)}{#if x.situacao === 'conferida'}<button class="bt todo" onclick={fecha}>Fechar</button>{:else}<button class="bt tinta todo" disabled={indo} onclick={() => confere(fecha)}>Já conferi</button>{/if}{/snippet}
</Pop>

<style>
  .fala {
    display: grid;
    gap: 12px;
    justify-items: start;
    padding: 16px;
    border-radius: var(--r-g);
    background: var(--nevoa);
    font-size: 15px;
  }
  dl {
    display: grid;
    gap: 12px;
  }
  .area {
    gap: 10px;
    font-size: 14px;
  }
  dt {
    font-size: 13px;
    color: var(--tinta-2);
  }
  dd {
    font-weight: 600;
    white-space: pre-line;
  }
</style>
