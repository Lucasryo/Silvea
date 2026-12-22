<script lang="ts">
  import { onMount } from 'svelte';
  import type { Plano } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import type { Id, Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { FUSO } from './dados';
  import Historico from './Historico.svelte';

  /** Quem entra neste painel. Pôr e tirar gente pede o código do aplicativo de quem está fazendo. */
  interface Pessoa { id: Id; nome: string; email: string; ativo: boolean; com_fator: boolean; entrou_em: Instante | null }
  const { aba, eu, planos }: { aba: 'gente' | 'historico'; eu: Id; planos: Plano[] } = $props();
  let v = $state.raw<Pessoa[] | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: 'nova' | Pessoa; de: Origem } | null>(null);
  let nome = $state('');
  let email = $state('');
  let codigo = $state('');
  let falha = $state('');
  let indo = $state(false);
  let senha = $state('');
  const carrega = (): Promise<void> => le<{ itens: Pessoa[] }>('/plataforma/equipe').then((r) => void ((v = r.itens), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void carrega());
  function abre(q: 'nova' | Pessoa, e: Event): void {
    nome = email = codigo = falha = senha = '';
    pop = { q, de: origemDe(e) };
  }
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    const q = pop!.q;
    indo = true;
    falha = '';
    try {
      if (q === 'nova') senha = (await pede<{ senha_inicial: string }>('POST', '/plataforma/equipe', { nome: nome.trim(), email: email.trim(), codigo }, { repete: false })).senha_inicial;
      else {
        await pede('PATCH', `/plataforma/equipe/${q.id}`, { ativo: !q.ativo, codigo }, { repete: false });
        fecha();
        avisos.mostra(q.ativo ? `${q.nome} não entra mais.` : `${q.nome} pode entrar de novo.`);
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

<Faixa>
  <Abas nome="Equipe" opcoes={[{ v: 'gente', t: 'Pessoas' }, { v: 'historico', t: 'Histórico' }]} valor={aba} onmuda={(x) => (location.hash = x === 'gente' ? 'equipe' : 'historico')} naFaixa />
  <span class="cresce"></span>
  {#if aba === 'gente'}<button class="bt tinta" onclick={(e) => abre('nova', e)}>Pôr alguém</button>{/if}
</Faixa>
{#if aba === 'historico'}<Historico {planos} />
{:else}<div class="pagina-p">
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>
    {:else if !v}<Osso n={3} />
    {:else}<Tabela nome="Equipe Silvea">
        {#snippet alto()}<th>Pessoa</th><th>Acesso</th><th class="larga">Código no celular</th><th>Última entrada</th><th><span class="so-leitor">Ação</span></th>{/snippet}
        {#snippet linhas()}{#each v! as p (p.id)}<tr data-id={p.id}><td class="um"><Quem nome={p.nome} sub={p.email} rosto={p.nome} fraco={!p.ativo} onabre={(e) => p.id !== eu && abre(p, e)} /></td><td class="dois">{p.id === eu ? 'Você' : p.ativo ? 'Entra' : 'Sem acesso'}</td><td class="larga">{p.com_fator ? 'Ligado' : 'Liga na primeira entrada'}</td><td class="quatro apagado">{p.entrou_em ? alta(diaFalado(partes(p.entrou_em, FUSO).dia, hoje)) : 'Nunca entrou'}</td><td class="acao">{#if p.id !== eu}<button class="bt solto" onclick={(e) => abre(p, e)}>{p.ativo ? 'Tirar o acesso' : 'Deixar voltar'}</button>{/if}</td></tr>{/each}{/snippet}
      </Tabela>
      <p class="miudo pe">Quem perdeu a senha recebe outra pelo servidor, e nunca por aqui: assim ninguém toma o acesso de ninguém.</p>{/if}
  </div>{/if}
{#if pop}{const q = $derived(pop!.q)}
  <Pop titulo={senha ? `${nome.trim()} já pode entrar` : q === 'nova' ? 'Pôr alguém na equipe' : q.ativo ? `Tirar o acesso de ${q.nome}` : `Deixar ${q.nome} voltar`} sub={senha ? 'A senha aparece só agora.' : q === 'nova' ? 'Quem entra aqui vê e muda o contrato de todas as clínicas.' : q.ativo ? 'Sai na hora, com as telas abertas dela. O que ela fez continua no histórico.' : 'Volta com a senha e o aplicativo que já tinha.'} de={pop.de} largura={400} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      {#if senha}<div class="pilha"><p class="convite">{texto}</p><button class="bt tinta todo" data-foco onclick={copia}>Copiar o convite</button><button class="bt solto todo" onclick={fecha}>Já mandei</button></div>
      {:else}<form class="pilha" onsubmit={(e) => manda(e, fecha)}>
          {#if q === 'nova'}<label class="campo"><span>Nome</span><input class="entrada" required minlength="2" maxlength="120" autocomplete="off" data-foco bind:value={nome} /></label><label class="campo"><span>E-mail</span><input class="entrada" type="email" required maxlength="200" autocomplete="off" bind:value={email} /></label>{/if}
          {@render oCodigo()}
          <button class={['bt todo', q !== 'nova' && q.ativo ? 'critico' : 'tinta']} disabled={indo || codigo.trim().length < 6}>{q === 'nova' ? 'Pôr na equipe' : q.ativo ? 'Tirar agora' : 'Deixar voltar'}</button>
        </form>{/if}
    {/snippet}
  </Pop>{/if}

<style>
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
