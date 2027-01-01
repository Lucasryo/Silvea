<script lang="ts">
  import { cnpjOuCpf } from '../cadastro/campos';
  import Lugar from '../cadastro/Lugar.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { documento, documentoCerto } from '../notas/regra';
  import { faltaNaNota, noDia, type Conta } from './assinatura';

  /** De quem é a compra: o nome e o endereço que vão na nota da mensalidade, e o e-mail que recebe o acesso e o recibo. */
  interface Props { c: Conta; entrada?: boolean; preso?: boolean; onmudou: (c: Conta) => void; /** Os dados entraram, e o próximo passo é pagar. */ onpronto?: () => void }
  const { c, entrada = false, preso = false, onmudou, onpronto }: Props = $props();
  let abre = $state<'' | 'nota' | 'email'>('');
  const v: Record<string, string> = $state({});
  let email = $state('');
  let senha = $state('');
  let erro = $state('');
  let indo = $state(false);
  const nota = $derived(c.nota ?? null);
  const abertaNota = $derived(c.nota === null || abre === 'nota');
  function trocaNota(): void {
    Object.assign(v, { ...nota, documento: documento(nota!.documento), rua: nota!.endereco, complemento: nota!.complemento ?? '' });
    erro = '';
    abre = 'nota';
  }
  async function manda(rota: string, corpo: object): Promise<boolean> {
    indo = true;
    erro = '';
    try {
      onmudou(await pede<Conta>('PUT', rota, corpo, { repete: false }));
      abre = '';
      return true;
    } catch (e) {
      erro = ehErro(e, 'senha_errada') ? 'A senha não confere.' : recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  async function guardaNota(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    erro = faltaNaNota(v, documentoCerto);
    if (erro) return;
    const primeira = !nota;
    if (!(await manda('/assinatura/nota', { documento: v.documento, nome: v.nome, cep: v.cep, endereco: v.rua, numero: v.numero, complemento: v.complemento || null, bairro: v.bairro, cidade: v.cidade, uf: v.uf }))) return;
    if (primeira && onpronto) onpronto();
    else avisos.mostra('Dados da nota guardados.');
  }
  async function guardaEmail(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const novo = email.trim();
    if (await manda('/assinatura/email', { email: novo, senha })) avisos.mostra(`E-mail corrigido. Mandamos um link para ${novo}: toque nele para confirmar.`);
    senha = '';
  }
</script>

{#if c.nota !== undefined}<section aria-labelledby="compra">
  <h2 id="compra">Quem está comprando</h2>
  {#if abertaNota}
    <form class="pilha" onsubmit={guardaNota}>
      <p class="apoio">Vai na nota da mensalidade, que a Silvea emite para você. Pode ser o CPF, para quem ainda não tem empresa.</p>
      <div class="par"><label class="campo"><span>CPF ou CNPJ</span><input class="entrada" required inputmode="text" autocomplete="off" maxlength="18" bind:value={v.documento} oninput={() => (v.documento = cnpjOuCpf(v.documento ?? ''))} /></label><label class="campo"><span>Nome, ou razão social</span><input class="entrada" required minlength="2" maxlength="150" autocomplete="name" bind:value={v.nome} /></label></div>
      <Lugar {v} />
      {#if erro && abre !== 'email'}<p class="erro" role="alert">{erro}</p>{/if}
      <div class="linha quebra"><button class={['bt', { tinta: !nota }]} disabled={indo || preso}>{#if indo || preso}<span class="girando"></span>{/if}{!nota && onpronto ? 'Guardar e ir para o pagamento' : 'Guardar'}</button>{#if nota}<button type="button" class="bt solto" onclick={() => { abre = ''; erro = ''; }}>Desistir</button>{/if}</div>
    </form>
  {:else if nota}
    <div class="dado"><p class="cresce"><b>{nota.nome}</b><small>{documento(nota.documento)}. {nota.endereco}, {nota.numero}, {nota.cidade}, {nota.uf}</small></p><button class="bt" onclick={trocaNota}>Trocar</button></div>
  {/if}
  {#if c.email}
    {#if abre === 'email'}
      <form class="pilha surge" onsubmit={guardaEmail}>
        <label class="campo"><span>O e-mail certo</span><input class="entrada" type="email" required maxlength="200" autocomplete="email" data-foco {@attach (n: HTMLElement) => n.focus()} bind:value={email} /></label>
        <label class="campo"><span>A senha que você criou</span><input class="entrada" type="password" required autocomplete="current-password" bind:value={senha} /></label>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha quebra"><button class="bt tinta" disabled={indo}>Corrigir o e-mail</button><button type="button" class="bt solto" onclick={() => { abre = ''; erro = senha = ''; }}>Desistir</button></div>
      </form>
    {:else}
      <div class="dado"><p class="cresce"><b class="corta">{c.email.endereco}</b><small>{c.email.confirmado ? 'E-mail confirmado. Recebe o recibo e o link da senha.' : 'Recebe o acesso, o recibo e o link da senha. Ainda não foi confirmado.'}</small></p>{#if c.email.corrige}<button class="bt" onclick={() => { abre = 'email'; email = c.email!.endereco; erro = senha = ''; }}>Está errado</button>{/if}</div>
    {/if}
  {/if}
  {#if entrada && c.solta_em}<p class="apoio">A Silvea guarda o endereço da clínica até {noDia(c.solta_em)}. Sem o pagamento, ele fica livre para outra pessoa.</p>{/if}
</section>{/if}

<style>
  section {
    max-width: 640px;
    margin: 22px 0;
  }
  h2 {
    margin-bottom: 10px;
    font-size: 15px;
    font-weight: 600;
  }
  .par {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    gap: 12px;
  }
  .dado {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 56px;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  .dado .cresce {
    min-width: 0;
  }
  .dado b,
  .dado small {
    display: block;
  }
  .dado b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .dado + .apoio,
  form + .apoio,
  form + .dado,
  .dado + form {
    margin-top: 14px;
  }
  @media (max-width: 520px) {
    .par {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
