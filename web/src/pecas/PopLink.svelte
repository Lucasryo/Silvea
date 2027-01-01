<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { desenhoQr, qr } from '../nucleo/qr';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from './lugar';
  import Pop from './Pop.svelte';

  /**
   * Leva algo para o celular do paciente. O endereço tem um segredo que só aparece aqui, uma vez:
   * vive na memória deste cartão e some com ele. O sistema não manda nada sozinho, e a tela diz isso.
   */
  interface Props { assunto: 'documento' | 'receita' | 'orcamento' | 'preconsulta' | 'chegada' | 'opiniao' | 'agendar' | 'plano_alimentar' | 'para_casa'; id: Id; nome: string; de: Origem; onfecha: () => void; onpronto?: () => void; paga?: boolean; /** De quem é: com isto, a data de nascimento que falta se preenche aqui mesmo. */ paciente?: Id | undefined }
  const { assunto, id, nome, de, onfecha, onpronto, paga = false, paciente }: Props = $props();
  const DIZ: Record<Props['assunto'], [string, string]> = {
    documento: ['Abrir no celular', 'ler e assinar o documento'],
    receita: ['Receita no celular', 'ver a receita e como tomar'],
    orcamento: ['Orçamento no celular', 'ver o orçamento e responder'],
    preconsulta: [`Antes da ${pal.ato}`, 'confirmar, contar como está e avisar que chegou'],
    chegada: ['Avisar que chegou', 'avisar que chegou e ver a vez'],
    opiniao: [`Como foi a ${pal.ato}?`, 'dar uma nota e, se quiser, contar por quê'],
    agendar: ['Marcar sozinho', 'escolher um horário livre'],
    para_casa: ['Para casa, no celular', 'ver o que fazer em cada dia e marcar o que fez'],
    plano_alimentar: ['Plano no celular', 'ver as refeições, as trocas e as compras'],
  };
  const diz = $derived(paga ? ['Parcela no celular', 'ver a parcela e copiar o Pix'] : DIZ[assunto]);
  let link = $state.raw<{ url: string; expira_em: string } | null>(null);
  let erro = $state('');
  let copiou = $state(false);
  let faltaNascer = $state(false);
  /** Só animal, só gente ou, no balcão de quem atende os dois, as duas chaves ditas. */
  const abreCom = $derived(pal.bicho ? 'os quatro últimos números do telefone do tutor' : sessao.areas.includes('veterinaria') ? 'a data de nascimento ou, se for animal, os quatro últimos números do telefone do tutor' : 'a data de nascimento');
  const quadro = $derived(link ? qr(link.url) : null);
  const ate = $derived.by(() => {
    if (!link) return '';
    const p = partes(link.expira_em, sessao.fuso);
    // Meia-noite em ponto é o fim do dia anterior.
    return p.min === 0 ? `o fim de ${diaFalado(partes(Date.parse(link.expira_em) - 1000, sessao.fuso).dia, sessao.hoje).toLowerCase()}` : `${diaFalado(p.dia, sessao.hoje).toLowerCase()}, ${horaDe(link.expira_em, sessao.fuso)}`;
  });
  async function cria(): Promise<void> {
    erro = '';
    faltaNascer = false;
    try {
      link = await pede<{ url: string; expira_em: string }>('POST', '/links', { assunto, assunto_id: id });
      onpronto?.();
    } catch (e) {
      if (paciente && !pal.bicho && sessao.pode('EditarPaciente') && ehErro(e, 'falta_nascimento')) faltaNascer = true;
      else erro = recado(e);
    }
  }
  onMount(() => void cria());
</script>

<Pop capa="celular" titulo={diz[0]!} sub="{pal.bicho ? `O tutor de ${primeiro(nome)}` : primeiro(nome)} aponta a câmera do celular para {diz[1]}." {de} tipo="centro" largura={400} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      {#if quadro}
        <svg class="qr" viewBox="-3 -3 {quadro.length + 6} {quadro.length + 6}" role="img" aria-label="Código para a câmera do celular"><path d={desenhoQr(quadro)} /></svg>
        <button class="bt todo" data-foco onclick={() => navigator.clipboard.writeText(link!.url).then(() => (copiou = true), () => (erro = 'Não deu para copiar. Use o código.'))}>{copiou ? 'Copiado' : 'Copiar o endereço'}</button>
        <p class="apoio">Vale até {ate}. Na primeira vez, o celular pede {abreCom}.</p>
        <p class="miudo">Nada foi enviado. Mande só para o próprio {pal.dono}. Abrir de novo cria outro endereço, e este para de valer.</p>
      {:else if faltaNascer}{#await import('../atendimento/NascimentoAqui.svelte') then { default: NascimentoAqui }}<NascimentoAqui paciente={paciente!} {nome} onpronto={() => void cria()} />{/await}
      {:else if erro}
        <p class="erro" role="alert">{erro}</p><button class="bt" onclick={cria}>Tentar de novo</button>
      {:else}<div class="qr vazio" role="status"><span class="apoio">Criando o endereço</span></div>{/if}
      {#if quadro && erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .qr {
    width: min(100%, 264px);
    aspect-ratio: 1;
    margin: 4px auto;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    animation: surge 320ms;
  }
  .vazio {
    display: grid;
    place-items: center;
    background: var(--nevoa);
  }
</style>
