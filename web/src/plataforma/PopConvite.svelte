<script lang="ts">
  import type { Jeito } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';
  import { SISTEMAS } from '../areas/sistemas';
  import type { Plano } from '../gestao/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { dizEntrada, GRATIS, linkDoConvite, recadoDoConvite, zap, type Feito } from './abertura';
  import EscolhePlano from './EscolhePlano.svelte';
  import { JEITO, TIPOS } from './tipos';

  /** O convite de abertura: quem vende diz o combinado e sai com o link pronto para o WhatsApp. O link só aparece agora. */
  interface Props { planos: Plano[]; de?: Origem | undefined; veio?: Feito | null; onfecha: () => void; onfeito: () => void }
  const { planos, de, veio = null, onfecha, onfeito }: Props = $props();
  // svelte-ignore state_referenced_locally
  let feito = $state.raw<Feito | null>(veio);
  let para = $state('');
  let email = $state('');
  // svelte-ignore state_referenced_locally
  let plano = $state(planos[1]?.id ?? planos[0]?.id ?? '');
  let teste = $state<number | null>(0);
  let area = $state<AreaId | ''>('');
  let jeito = $state<Jeito | ''>('');
  let usos = $state(1);
  let vale = $state(7);
  let erro = $state('');
  let indo = $state(false);
  const link = $derived(feito ? linkDoConvite(feito) : '');
  const texto = $derived(feito ? recadoDoConvite(feito, link) : '');
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = '';
    try {
      feito = await pede<Feito>('POST', '/plataforma/abertura/convites', { para: para.trim(), email: email.trim() || null, plano, teste_dias: teste, area: area || null, jeito: jeito || null, usos, vale_dias: vale }, { repete: false });
      onfeito();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
  const copia = (t: string, disse: string): Promise<void> => navigator.clipboard.writeText(t).then(() => avisos.mostra(disse), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

<Pop capa="celular" titulo={feito ? 'O link está pronto' : 'Convite de abertura'} sub={feito ? 'Ele aparece só agora. Perdeu, corte e crie outro.' : 'A pessoa abre a própria clínica em três minutos.'} tipo="centro" {de} largura={500} {onfecha}>
  {#if feito}
    <div class="pilha surge">
      {#if feito.email}<p class={{ erro: !feito.email.foi }} role="status">{feito.email.foi ? `O convite saiu para ${email.trim()}. O link abaixo é o mesmo, se quiser mandar também.` : `O e-mail para ${email.trim()} não saiu. O convite vale: mande o link abaixo.`}</p>{/if}
      <div class="balao">{#each texto.split('\n\n') as p, i (i)}<p class={{ link: p === link }}>{p}</p>{/each}</div>
      <a class="bt tinta todo grande" data-foco href={zap(texto, feito.telefone)} target="_blank" rel="noreferrer">{feito.nome ? `Mandar para ${feito.nome}` : 'Mandar pelo WhatsApp'}</a>
      <div class="dois"><button class="bt" onclick={() => copia(link, 'Link copiado. Mande só para a pessoa.')}>Copiar só o link</button><button class="bt" onclick={() => copia(texto, 'Recado copiado. Mande só para a pessoa.')}>Copiar o recado</button></div>
    </div>
  {:else}
    <form class="pilha" onsubmit={cria}>
      <label class="campo"><span>Para quem</span><input class="entrada" required minlength="2" maxlength="80" autocomplete="off" placeholder="O nome da clínica ou da pessoa" data-foco bind:value={para} /></label>
      <label class="campo"><span>E-mail, se quiser que a Silvea mande o convite</span><input class="entrada" type="email" maxlength="120" autocomplete="off" bind:value={email} /></label>
      <div class="campo"><span>Plano</span><EscolhePlano {planos} valor={plano} onmuda={(x) => (plano = x)} /></div>
      <div class="dois">
        <label class="campo toda"><span>Como começa</span><select class="entrada" aria-describedby="como" bind:value={teste}><option value={0}>Paga antes de entrar</option>{#each GRATIS as n (n)}<option value={n}>{n} dias grátis</option>{/each}<option value={null}>Combinado à parte</option></select><small id="como">{dizEntrada(teste)}</small></label>
        <label class="campo"><span>O link vale</span><select class="entrada" bind:value={vale}>{#each [1, 3, 7, 15, 30] as n (n)}<option value={n}>{plural(n, 'dia', 'dias')}</option>{/each}</select></label>
        <label class="campo"><span>Profissão</span><select class="entrada" bind:value={area}><option value="">A pessoa escolhe</option>{#each TIPOS as a (a)}<option value={a}>{SISTEMAS[a].nome}</option>{/each}</select></label>
        <label class="campo"><span>Como trabalha</span><select class="entrada" bind:value={jeito}><option value="">A pessoa escolhe</option>{#each ['sozinho', 'equipe'] as const as j (j)}<option value={j}>{JEITO[j].t}</option>{/each}</select></label>
        <label class="campo"><span>Quantas clínicas abre</span><select class="entrada" bind:value={usos}>{#each [1, 2, 5, 10, 25, 50] as n (n)}<option value={n}>{n === 1 ? 'Só uma' : `Até ${n}`}</option>{/each}</select></label>
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo grande" disabled={indo || para.trim().length < 2 || !plano}>{email.trim() ? 'Criar e mandar' : 'Criar o link'}</button>
    </form>
  {/if}
</Pop>

<style>
  .balao {
    display: grid;
    gap: 10px;
    padding: 14px 16px;
    border-radius: 4px var(--r-g) var(--r-g);
    background: var(--bandeja);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  .link {
    color: var(--link);
    font-size: 13px;
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .toda {
    grid-column: 1 / -1;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .grande {
    min-height: var(--alvo-g);
  }
  @media (max-width: 480px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
