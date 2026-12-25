<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import type { Id, Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { PAPEIS, type Eu, type Papel } from './console';
  import { FUSO } from './dados';

  /** Quem entra neste painel. Pôr e tirar gente pede o código do aplicativo de quem está fazendo. */
  interface Pessoa { id: Id; nome: string; email: string; ativo: boolean; com_fator: boolean; papel: Papel; entrou_em: Instante | null }
  const { eu }: { eu: Eu } = $props();
  const dono = $derived(eu.papel === 'dono');
  let v = $state.raw<Pessoa[] | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: 'nova' | Pessoa; de: Origem } | null>(null);
  let nome = $state('');
  let email = $state('');
  let papel = $state<Papel>('atendimento');
  let faz = $state<'papel' | 'acesso'>('papel');
  let codigo = $state('');
  let falha = $state('');
  let indo = $state(false);
  let senha = $state('');
  const carrega = (): Promise<void> => le<{ itens: Pessoa[] }>('/plataforma/equipe').then((r) => void ((v = r.itens), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void carrega());
  function abre(q: 'nova' | Pessoa, e: Event): void {
    nome = email = codigo = falha = senha = '';
    papel = q === 'nova' ? 'atendimento' : q.papel;
    faz = q !== 'nova' && !q.ativo ? 'acesso' : 'papel';
    pop = { q, de: origemDe(e) };
  }
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    const q = pop!.q;
    indo = true;
    falha = '';
    try {
      if (q === 'nova') senha = (await pede<{ senha_inicial: string }>('POST', '/plataforma/equipe', { nome: nome.trim(), email: email.trim(), papel, codigo }, { repete: false })).senha_inicial;
      else {
        await pede('PATCH', `/plataforma/equipe/${q.id}`, faz === 'papel' ? { papel, codigo } : { ativo: !q.ativo, codigo }, { repete: false });
        fecha();
        avisos.mostra(faz === 'papel' ? `${q.nome} agora é ${PAPEIS[papel].t.toLowerCase()}.` : q.ativo ? `${q.nome} não entra mais.` : `${q.nome} pode entrar de novo.`);
      }
      await carrega();
    } catch (x) {
      falha = recado(x);
      codigo = '';
    }
    indo = false;
  }
  const hoje = partes(Date.now(), FUSO).dia;
  const texto = $derived(`${nome.trim()}, seu acesso ao painel da Silvea está pronto.\n\nEntre em ${location.host}\nE-mail: ${email.trim()}\nSenha: ${senha}\n\nNa primeira vez, o painel liga o aplicativo de códigos no seu celular.`);
  const copia = (): Promise<void> => navigator.clipboard.writeText(texto).then(() => avisos.mostra('Convite copiado.'), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

{#snippet oCodigo()}<label class="campo"><span>O código do seu aplicativo, agora</span><input class="entrada codigo" required inputmode="numeric" autocomplete="one-time-code" maxlength="12" bind:value={codigo} /></label>{#if falha}<p class="erro" role="alert">{falha}</p>{/if}{/snippet}

{#snippet oPapel()}<fieldset><legend class="rotulo">O que pode mudar</legend>{#each Object.entries(PAPEIS) as [k, x] (k)}<label class="opcao"><input type="radio" name="papel" value={k} bind:group={papel} /><span><b>{x.t}</b><small>{x.faz}</small></span></label>{/each}</fieldset>{/snippet}

<Faixa><p class="apoio">Todos veem o painel inteiro. O papel diz o que cada um muda.</p><span class="cresce"></span>{#if dono}<button class="bt tinta" onclick={(e) => abre('nova', e)}>Pôr alguém</button>{/if}</Faixa>
<div class="pagina-p">
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>
    {:else if !v}<Osso n={3} />
    {:else}<Tabela nome="Equipe Silvea">
        {#snippet alto()}<th>Pessoa</th><th>Papel</th><th class="larga">Código no celular</th><th>Última entrada</th><th><span class="so-leitor">Ação</span></th>{/snippet}
        {#snippet linhas()}{#each v! as p (p.id)}<tr data-id={p.id}><td class="um"><Quem nome={p.nome} sub={p.email} rosto={p.nome} fraco={!p.ativo} onabre={(e) => dono && p.id !== eu.id && abre(p, e)} /></td><td class="dois">{p.ativo ? PAPEIS[p.papel].t : 'Sem acesso'}{p.id === eu.id ? ', você' : ''}</td><td class="larga">{p.com_fator ? 'Ligado' : 'Liga na primeira entrada'}</td><td class="quatro apagado">{p.entrou_em ? alta(diaFalado(partes(p.entrou_em, FUSO).dia, hoje)) : 'Nunca entrou'}</td><td class="acao">{#if dono && p.id !== eu.id}<button class="bt solto" onclick={(e) => abre(p, e)}>{p.ativo ? 'Mudar' : 'Deixar voltar'}</button>{/if}</td></tr>{/each}{/snippet}
      </Tabela>
      <p class="miudo pe">Quem perdeu a senha recebe outra pelo servidor, e nunca por aqui: assim ninguém toma o acesso de ninguém.</p>{/if}
  </div>
{#if pop}{const q = $derived(pop!.q)}
  <Pop capa="gente" titulo={senha ? `${nome.trim()} já pode entrar` : q === 'nova' ? 'Pôr alguém na equipe' : q.ativo ? q.nome : `Deixar ${q.nome} voltar`} sub={senha ? 'A senha aparece só agora.' : q === 'nova' ? 'Quem entra aqui vê os contratos de todas as clínicas, e nenhum paciente.' : q.ativo ? (faz === 'papel' ? 'O papel novo vale no próximo clique.' : 'Sai na hora, com as telas abertas dela. O que ela fez continua na auditoria.') : 'Volta com a senha e o aplicativo que já tinha.'} de={pop.de} largura={400} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      {#if senha}<div class="pilha"><p class="convite">{texto}</p><button class="bt tinta todo" data-foco onclick={copia}>Copiar o convite</button><button class="bt solto todo" onclick={fecha}>Já mandei</button></div>
      {:else}<form class="pilha" onsubmit={(e) => manda(e, fecha)}>
          {#if q === 'nova'}<label class="campo"><span>Nome</span><input class="entrada" required minlength="2" maxlength="120" autocomplete="off" data-foco bind:value={nome} /></label><label class="campo"><span>E-mail</span><input class="entrada" type="email" required maxlength="200" autocomplete="off" bind:value={email} /></label>{@render oPapel()}
          {:else if q.ativo}<Segmento nome="O que mudar" cheio opcoes={[{ v: 'papel', t: 'Papel' }, { v: 'acesso', t: 'Tirar o acesso' }]} valor={faz} onmuda={(x) => (faz = x)} />{#if faz === 'papel'}{@render oPapel()}{/if}{/if}
          {@render oCodigo()}
          <button class={['bt todo', q !== 'nova' && q.ativo && faz === 'acesso' ? 'critico' : 'tinta']} disabled={indo || codigo.trim().length < 6 || (q !== 'nova' && faz === 'papel' && papel === q.papel)}>{q === 'nova' ? 'Pôr na equipe' : faz === 'papel' ? 'Guardar o papel' : q.ativo ? 'Tirar agora' : 'Deixar voltar'}</button>
        </form>{/if}
    {/snippet}
  </Pop>{/if}

<style>
  .opcao {
    display: flex;
    gap: 12px;
    padding: 7px 0;
  }
  .opcao input {
    flex: none;
    width: 18px;
    height: 18px;
    margin-top: 1px;
    accent-color: var(--cor);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .codigo {
    font-size: 17px;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.12em;
  }
  .pe {
    margin-top: 12px;
  }
  .convite {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    white-space: pre-line;
  }
</style>
