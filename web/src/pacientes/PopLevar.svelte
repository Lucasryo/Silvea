<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { avisos } from '../nucleo/avisos.svelte';
  import { guardaNoAparelho, pega } from '../nucleo/envio';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { pagina, type Tudo } from './levar';

  /** A pessoa pediu os dados dela. Sai um arquivo que ela mesma abre, ou o que outro sistema lê. */
  const { id, nome, de, onfecha }: { id: Id; nome: string; de: Origem; onfecha: () => void } = $props();
  let como = $state<'ler' | 'sistema'>('ler');
  async function leva(pin: string, fecha: () => void): Promise<void> {
    const { blob } = await pega(`/pacientes/${id}/levar`, { pin });
    const arq = `ficha-${semAcento(nome).replace(/[^a-z0-9]+/g, '-')}`;
    if (como === 'sistema') guardaNoAparelho(blob, `${arq}.json`);
    else guardaNoAparelho(new Blob([pagina(JSON.parse(await blob.text()) as Tudo, nome, sessao.fuso, sessao.agora)], { type: 'text/html' }), `${arq}.html`);
    fecha();
    avisos.mostra(`A ficha de ${primeiro(nome)} está nos seus arquivos.`);
  }
</script>

<Pop capa="traz" titulo="Levar tudo da ficha" sub={nome} {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <p class="apoio">{sessao.pode('VerProntuario') ? `Cadastro, atendimentos, ${pal.receita ? 'receitas' : 'documentos'}, exames, horários e o resto que a clínica guarda de ${primeiro(nome)}.` : 'Sai sem o prontuário, porque o seu acesso não o inclui. Para levar completo, peça a quem atende.'} Fica registrado que você tirou.</p>
      <Segmento nome="Para quem é" opcoes={[{ v: 'ler', t: 'Para a pessoa ler' }, { v: 'sistema', t: 'Para outro sistema' }]} valor={como} onmuda={(v) => (como = v)} cheio />
      <Pin acao="Baixar o arquivo" onassina={(p) => leva(p, fecha)} foco />
    </div>
  {/snippet}
</Pop>
