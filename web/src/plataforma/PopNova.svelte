<script lang="ts">
  import type { Jeito } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { primeiro } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Convite from './Convite.svelte';
  import { enderecoDe, slugDe } from './dados';
  import EscolhePlano from './EscolhePlano.svelte';
  import EscolheTipo from './EscolheTipo.svelte';
  import { JEITO, jeitoDe, nomeDoTipo, recursos } from './tipos';

  /** A venda em dois passos: o sistema que a clínica vai usar, montado na hora, e o cadastro. O convite se escreve ao lado. */
  const { planos, de, onfecha, onmudou }: { planos: Plano[]; de?: Origem | undefined; onfecha: () => void; onmudou: (c: ClinicaDaPlataforma) => void } = $props();
  const id = uuid7();
  let nome = $state('');
  let meu = $state<string | null>(null);
  const slug = $derived(meu ?? slugDe(nome));
  let areas = $state.raw<AreaId[]>([]);
  /** A sugestão acompanha o tipo até a pessoa dizer. */
  let dito = $state<Jeito | null>(null);
  const jeito = $derived(dito ?? jeitoDe(areas[0]));
  let passo = $state<1 | 2>(1);
  let deCada = $state.raw<Record<string, string[]>>({});
  le<{ itens: { id: string; modulos: string[] }[] }>('/plataforma/areas').then((r) => (deCada = Object.fromEntries(r.itens.map((a) => [a.id, a.modulos]))), () => {});
  let responsavel = $state('');
  let email = $state('');
  // svelte-ignore state_referenced_locally
  let plano = $state(planos[1]?.id ?? planos[0]?.id ?? '');
  /** O que o tipo pede e o plano escolhido não leva, dito antes de vender. */
  const falta = $derived([...new Set(areas.flatMap((a) => deCada[a] ?? []))].filter((m) => planos.find((p) => p.id === plano)?.fora.includes(m)));
  let fora = $state.raw<string[]>([]);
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
      const n = await pede<ClinicaDaPlataforma & { senha_inicial: string | null; fora: string[] }>('POST', '/plataforma/clinicas', { id, nome: nome.trim(), slug, plano, areas, jeito, responsavel: responsavel.trim(), email: email.trim() }, { repete: true });
      senha = n.senha_inicial;
      fora = n.fora ?? [];
      pronta = true;
      onmudou(n);
    } catch (x) {
      erro = recado(x);
      ondeErro = ehErro(x, 'slug_repetido', 'slug_reservado', 'slug_invalido') ? 'slug' : ehErro(x, 'email_invalido') ? 'email' : '';
    }
    indo = false;
  }
</script>

{#snippet pe()}<span class="cresce apoio">{areas.length ? `${nomeDoTipo(areas)}. ${JEITO[jeito].t}.` : ''}</span><button class="bt tinta" disabled={!areas.length} onclick={() => (passo = 2)}>Seguir para o cadastro</button>{/snippet}
<Pop capa="empresa" titulo={pronta ? `${nome.trim()} já tem endereço` : passo === 1 ? 'Que sistema esta clínica vai usar?' : 'Clínica nova'} sub={pronta ? `Mande o convite a ${primeiro(responsavel.trim())}. A senha aparece só agora.` : passo === 1 ? 'O menu, a consulta e as palavras vêm do tipo. Dá para trocar depois, e nada se apaga.' : 'A agenda, o horário e os tipos de consulta já nascem prontos.'} tipo="centro" {de} largura={pronta ? 500 : 900} {onfecha} pe={passo === 1 && !pronta ? pe : undefined}>
  {#snippet children(fecha)}
    {#if pronta}
      <div class="pilha">
        <Convite {jeito} nome={nome.trim()} {slug} responsavel={responsavel.trim()} email={email.trim()} {senha} />
        {#if fora.length}<p class="fora">O plano não leva {recursos(fora)}. Dá para liberar na ficha dela, em Recursos.</p>{/if}
        {#if !senha}<p class="apoio">Alguém dessa clínica já entrou e tem a própria senha.</p>{/if}
        <button class="bt solto todo" onclick={fecha}>Já mandei</button>
      </div>
    {:else if passo === 1}<EscolheTipo valor={areas} {jeito} clinica={nome.trim()} onmuda={(a) => (areas = a)} onjeito={(j) => (dito = j)} />
    {:else}
      <div class="lado surge">
        <form class="pilha" id="nova" onsubmit={cria}>
          <div class="tipo"><span><b>{nomeDoTipo(areas)}</b><small>{JEITO[jeito].t}</small></span><button type="button" class="bt" onclick={() => (passo = 1)}>Trocar</button></div>
          <label class="campo"><span>Nome da clínica</span><input class="entrada" required minlength="2" maxlength="80" autocomplete="off" data-foco bind:value={nome} /></label>
          <label class="campo"><span>Endereço</span><span class={['juntos', { ruim: ondeErro === 'slug' }]}><input aria-label="Endereço" aria-invalid={ondeErro === 'slug' || undefined} required maxlength="40" autocomplete="off" spellcheck="false" value={slug} oninput={(e) => { meu = e.currentTarget.value.toLowerCase().replace(/[^a-z0-9-]/g, ''); e.currentTarget.value = meu; if (!meu) meu = null; }} /><small>{enderecoDe('')}</small></span></label>
          <div class="par"><label class="campo"><span>Quem responde</span><input class="entrada" required minlength="2" maxlength="120" autocomplete="off" bind:value={responsavel} /></label>
            <label class="campo"><span>E-mail dessa pessoa</span><input class="entrada" type="email" required maxlength="200" autocomplete="off" aria-invalid={ondeErro === 'email' || undefined} bind:value={email} /></label></div>
          <div class="campo"><span>Plano</span><EscolhePlano {planos} valor={plano} onmuda={(x) => (plano = x)} />{#if falta.length}<p class="fora surge">O {planos.find((p) => p.id === plano)!.nome} não leva {recursos(falta)}, que faz parte deste tipo.</p>{/if}</div>
          {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
          <button class="bt tinta todo" disabled={indo || !slug || !plano}>Criar a clínica</button>
        </form>
        <aside><Convite {jeito} nome={nome.trim()} {slug} responsavel={responsavel.trim()} email={email.trim()} senha={null} /></aside>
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
  .tipo {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 10px 9px 14px;
    border-radius: var(--r-g);
    background: var(--suave);
  }
  .tipo b,
  .tipo small {
    display: block;
  }
  .tipo b {
    font-weight: 600;
  }
  .tipo small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .fora {
    color: var(--atencao);
    font-size: 13px;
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
    font-size: max(var(--campo), 1em);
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
