<script lang="ts">
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { primeiro } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { enderecoDe, precoDe, slugDe } from './dados';

  /** Uma clínica nova em uma tela só. O endereço nasce do nome, e o convite sai pronto. */
  const { planos, de, onfecha, onmudou }: { planos: Plano[]; de: Origem; onfecha: () => void; onmudou: (c: ClinicaDaPlataforma) => void } = $props();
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
  type Nova = ClinicaDaPlataforma & { senha_inicial: string | null };
  let pronta = $state.raw<Nova | null>(null);
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = ondeErro = '';
    try {
      pronta = await pede<Nova>('POST', '/plataforma/clinicas', { id, nome: nome.trim(), slug, plano, area: area.trim() || null, responsavel: responsavel.trim(), email: email.trim() }, { repete: true });
      onmudou(pronta);
    } catch (x) {
      erro = recado(x);
      ondeErro = ehErro(x, 'slug_repetido', 'slug_reservado', 'slug_invalido') ? 'slug' : ehErro(x, 'email_invalido') ? 'email' : '';
    }
    indo = false;
  }
  const convite = (): Promise<void> =>
    navigator.clipboard.writeText(`${primeiro(responsavel.trim())}, a ${pronta!.nome} já tem endereço:\n${location.protocol}//${enderecoDe(pronta!.slug)}\nE-mail: ${email.trim()}\nSenha: ${pronta!.senha_inicial}\nTroque a senha e crie o seu PIN em Minha conta. Depois, confira os dados da clínica em Configurações.`).then(() => avisos.mostra('Copiado. Mande só para a pessoa.'), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

<Pop titulo={pronta ? `Entregue a ${primeiro(responsavel.trim())}` : 'Clínica nova'} sub={pronta?.senha_inicial ? 'A senha aparece só agora.' : ''} {de} largura={500} {onfecha}>
  {#snippet children(fecha)}
    {#if pronta}
      <dl><dt>Endereço</dt><dd>{enderecoDe(pronta.slug)}</dd><dt>E-mail</dt><dd>{email.trim()}</dd><dt>Senha</dt><dd class="senha">{pronta.senha_inicial ?? 'a pessoa já entrou e tem a dela'}</dd></dl>
      <p class="diz">A clínica já abre com agenda, prontuário e documentos ligados. Próximo passo: dados e marca.</p>
      <div class="pilha">{#if pronta.senha_inicial}<button class="bt tinta todo" data-foco onclick={convite}><Icone nome="copia" t={18} />Copiar o recado pronto</button>{/if}<button class="bt todo" onclick={() => { fecha(); festa.mostra(`${pronta!.nome} nasceu`, 'Os cinco passos começam agora.'); }}>Já entreguei</button></div>
    {:else}
      <form class="pilha" onsubmit={cria}>
        <label class="campo"><span>Nome da clínica</span><input class="entrada" required minlength="2" maxlength="80" autocomplete="off" data-foco bind:value={nome} /></label>
        <label class="campo"><span>Endereço</span><span class={['juntos', { ruim: ondeErro === 'slug' }]}><input aria-label="Endereço" required maxlength="40" autocomplete="off" spellcheck="false" value={slug} oninput={(e) => { meu = e.currentTarget.value.toLowerCase().replace(/[^a-z0-9-]/g, ''); e.currentTarget.value = meu; if (!meu) meu = null; }} /><small>{enderecoDe('')}</small></span></label>
        <label class="campo"><span>O que ela atende</span><input class="entrada" maxlength="80" placeholder="Odontologia, clínica integrada" bind:value={area} /></label>
        <div class="par"><label class="campo"><span>Quem responde</span><input class="entrada" required minlength="2" maxlength="120" autocomplete="off" bind:value={responsavel} /></label>
          <label class="campo"><span>E-mail dessa pessoa</span><input class="entrada" type="email" required maxlength="200" autocomplete="off" aria-invalid={ondeErro === 'email'} bind:value={email} /></label></div>
        <div class="campo"><span>Plano</span><div class="planos" role="radiogroup" aria-label="Plano">{#each planos as p (p.id)}<button type="button" role="radio" aria-checked={plano === p.id} onclick={() => (plano = p.id)}><b>{p.nome}</b><small>{precoDe(p)}</small><small>{p.usuarios_ate === null ? 'sem limite' : `até ${p.usuarios_ate} pessoas`}</small></button>{/each}</div></div>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={indo || !slug || !plano}>Criar a clínica</button>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  .juntos {
    display: flex;
    align-items: center;
    min-height: var(--alvo-g);
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .juntos:focus-within {
    outline: 2px solid var(--tinta);
    background: #fff;
  }
  .juntos.ruim {
    border-color: var(--critico);
  }
  .juntos input {
    flex: 1;
    min-width: 0;
    height: var(--alvo);
    padding: 0;
    border: 0;
    outline: 0;
    background: none;
    font-weight: 600;
    text-align: right;
  }
  .par,
  .planos {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .planos {
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .planos button {
    padding: 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    text-align: left;
  }
  [aria-checked='true'] {
    border-color: var(--tinta);
    box-shadow: inset 0 0 0 1px var(--tinta);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 10px 20px;
    padding: 18px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .senha {
    font-size: 16px;
  }
  .diz {
    margin: 14px 0 18px;
  }
  @media (max-width: 520px) {
    .par,
    .planos {
      grid-template-columns: 1fr;
    }
  }
</style>
