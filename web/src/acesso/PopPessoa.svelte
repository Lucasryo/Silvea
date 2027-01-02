<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { AUMENTAR, podeAumentar } from '../ligacoes/cheio';
  import { CARGOS } from '../modulos/regra';
  import { le, pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import { leRegistro } from '../cadastro/registro';
  import { estadoDosColegas } from '../cadastro/campos';
  import type { Atende } from '../primeiro/passos';
  import type { Cargo } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { deixa, larga, leDeixada } from './deixada.svelte';
  import Entrega from './Entrega.svelte';
  import { DIZ_CARGO, podeDeixar, senhaNova } from './permissoes';

  /** Pessoa nova em três respostas. No fim, um recado pronto com o que ela precisa para entrar. */
  const { de, onfecha, onpronto, comeca = null }: { de: Origem; /** O cargo que já vem escolhido. */ comeca?: Cargo | null; onfecha: () => void; onpronto: (p: PessoaDaEquipe, /** Com o registro dito aqui, já está na agenda também. */ atende?: Atende, /** O registro fica para ela pôr ao entrar: nada mais se pergunta agora. */ depois?: boolean) => void } = $props();
  const antes = leDeixada();
  let nome = $state(antes?.nome ?? '');
  let email = $state(antes?.email ?? '');
  // svelte-ignore state_referenced_locally
  let cargo = $state<Cargo | null>(antes?.cargo ?? comeca);
  const senha = senhaNova();
  let erro = $state('');
  /** O plano encheu, e quem está aqui pode resolver. */
  let aumenta = $state(false);
  let indo = $state(false);
  let pronta = $state.raw<PessoaDaEquipe | null>(null);
  const id = uuid7();
  const cargos = $derived(CARGOS.filter((c) => podeDeixar({ cargo: sessao.eu!.usuario.cargo, tem: sessao.eu!.permissoes }, { cargo: c.v, mais: [], menos: [] }, null)));
  /** Quem atende já diz o registro aqui, e a agenda dele nasce junto. Médico e quem mais assina papel não passa em branco:
   *  ou se escreve, ou se combina que a própria pessoa põe ao entrar. */
  const atende = $derived(cargo === 'Profissional' || cargo === 'Enfermagem');
  const casa = $derived(cargo === 'Enfermagem' ? '' : pal.conselho);
  let registro = $state(antes?.registro ?? '');
  let depois = $state(antes?.depois ?? false);
  const assina = $derived(cargo === 'Profissional' && Boolean(pal.conselho));
  const fica = $derived(assina && depois);
  let doColega = $state('');
  const lido = $derived.by(() => {
    const r = leRegistro(registro, casa);
    return r.pede && doColega ? leRegistro(`${registro} ${doColega}`, casa) : r;
  });
  $effect(() => {
    if (atende && !doColega) void le<{ itens: Atende[] }>('/profissionais').then((r) => (doColega = estadoDosColegas(r.itens.map((x) => x.conselho))), () => {});
  });
  const idAgenda = uuid7();
  /** Sem dar certo, a pessoa já tem acesso, e a janela de pôr na agenda abre depois com o recado. */
  const poeNaAgenda = (p: PessoaDaEquipe): Promise<Atende | undefined> => (atende && !fica && registro.trim() ? pede<Atende>('POST', '/profissionais', { id: idAgenda, nome: p.nome, usuario_id: p.id, conselho: lido.conselho, numero: lido.numero, uf: lido.uf }, { repete: true, porque: 'Passa a atender na clínica' }).catch(() => undefined) : Promise.resolve(undefined));
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!cargo) return void (erro = 'Escolha o cargo. Dá para ajustar depois.');
    if (assina && !fica && !registro.trim()) return void (erro = 'Escreva o registro no conselho, ou marque que ela preenche ao entrar.');
    if (atende && !fica && registro.trim() && lido.pede) return void (erro = lido.pede);
    indo = true;
    erro = '';
    aumenta = false;
    try {
      const p = await pede<PessoaDaEquipe>('POST', '/equipe', { id, nome: nome.trim(), email: email.trim(), cargo, senha }, { repete: true });
      larga();
      const a = await poeNaAgenda(p);
      pronta = p;
      onpronto(p, a, fica);
      // Quem trabalhava só agora tem equipe: o menu ganha a recepção e os recados.
      if (pal.sozinho) void sessao.abre();
    } catch (x) {
      erro = recado(x);
      aumenta = podeAumentar(x);
    }
    indo = false;
  }
</script>

<Pop capa="ficha" titulo={pronta ? `Entregue a ${primeiro(pronta.nome)}` : 'Pessoa nova'} sub={pronta ? 'A senha aparece só agora.' : ''} {de} tipo="centro" largura={440} {onfecha}>
  {#snippet children(fecha)}
    {#if pronta}
      <Entrega nome={pronta.nome} email={pronta.email} {senha} onentregue={() => { fecha(); festa.mostra(`${primeiro(pronta!.nome)} é da equipe`, 'O primeiro acesso já está a caminho.'); }} />
    {:else}
      <form class="pilha" onsubmit={cria}>
        <label class="campo"><span>Nome</span><input class="entrada" maxlength="120" autocomplete="off" required data-foco bind:value={nome} placeholder="Como aparece para o {pal.dono}" /></label>
        <label class="campo"><span>E-mail</span><input class="entrada" type="email" maxlength="160" autocomplete="off" required bind:value={email} /></label>
        <div class="campo"><span>Cargo</span>
          <div role="radiogroup" aria-label="Cargo">{#each cargos as c (c.v)}<button type="button" role="radio" aria-checked={cargo === c.v} onclick={() => (cargo = c.v)}><b>{c.t}</b><small>{DIZ_CARGO[c.v]}</small></button>{/each}</div></div>
        {#if atende}<label class="campo surge"><span>Registro no conselho{assina ? '' : ', se tiver à mão'}</span><input class="entrada" disabled={fica} maxlength="60" autocomplete="off" autocapitalize="characters" placeholder="{casa || 'COREN'} 000000 {doColega || 'SP'}" bind:value={registro} /><small role="status">{#if fica}É a primeira coisa que aparece para ela. Até lá, Hoje diz que falta.{:else if registro.trim() && !lido.pede}No papel sai <b>{lido.conselho} {lido.numero} {lido.uf}</b>{:else}Com ele, a agenda desta pessoa já nasce aqui.{/if}</small></label>
          {#if assina}<label class="linha ela"><input type="checkbox" bind:checked={depois} onchange={() => (erro = '')} /><span>Ela preenche ao entrar</span></label>{/if}{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if aumenta}<button type="button" class="bt todo" onclick={() => { const volta = location.pathname; fecha(); deixa({ nome: nome.trim(), email: email.trim(), cargo: cargo!, registro: registro.trim(), depois, volta }, AUMENTAR); }}>Aumentar o plano</button>{/if}
        <button class="bt tinta todo" disabled={indo}>Criar o acesso</button>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  .ela {
    gap: 10px;
    min-height: 34px;
    cursor: pointer;
  }
  .ela input {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  @media (pointer: coarse) {
    .ela {
      min-height: 44px;
    }
  }
  [role='radio'] {
    display: grid;
    width: 100%;
    min-height: 46px;
    padding: 8px 14px;
    border: 1px solid var(--linha);
    text-align: left;
    align-content: center;
  }
  [role='radio']:first-child {
    border-radius: var(--r) var(--r) 0 0;
  }
  [role='radio']:last-child {
    border-radius: 0 0 var(--r) var(--r);
  }
  [role='radio'] + [role='radio'] {
    margin-top: -1px;
  }
  [aria-checked='true'] {
    position: relative;
    border-color: var(--cor);
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
</style>
