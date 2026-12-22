<script lang="ts">
  import type { ClinicaDaPlataforma, Plano, SituacaoClinica } from '../gestao/tipos';
  import { avisos } from '../nucleo/avisos.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { PASSOS, precoDe, SITUACAO, uso, type Mudanca } from './dados';

  /** Tudo de uma clínica num lugar. Parar mostra antes o que a gerência vai ler. */
  interface Props { c: ClinicaDaPlataforma; planos: Plano[]; de: Origem; onfecha: () => void; faz: (c: ClinicaDaPlataforma, m: Mudanca, texto: string, volta: Mudanca) => Promise<boolean>; passo: (c: ClinicaDaPlataforma) => Promise<boolean> }
  const { c, planos, de, onfecha, faz, passo }: Props = $props();
  let indo = $state(false);
  let parar = $state<'suspensa' | 'encerrada' | 'atencao' | null>(null);
  let aviso = $state('');
  let edita = $state(false);
  // svelte-ignore state_referenced_locally
  let resp = $state(c.responsavel);
  // svelte-ignore state_referenced_locally
  let area = $state(c.area ?? '');
  const parada = $derived(c.situacao === 'suspensa' || c.situacao === 'encerrada');
  const MOLDES: Record<'suspensa' | 'encerrada' | 'atencao', string[]> = {
    atencao: ['Cobrança recusada', 'Pediram ajuda com a impressora', 'Equipe parou de entrar'],
    suspensa: ['A cobrança do mês não passou. Atualize a forma de pagamento para voltar a escrever.', 'Suspensa a pedido da clínica. É só avisar para voltar.'],
    encerrada: ['Contrato encerrado a pedido da clínica. Os dados seguem disponíveis para leitura e cópia.'],
  };
  /** Voltar para suspensa pede o aviso de novo: vai o mesmo que estava. */
  const volta = (): Mudanca => ({ situacao: c.situacao, ...(c.aviso && { aviso: c.aviso }) });
  async function vai(m: Mudanca, texto: string, de: Mudanca): Promise<void> {
    indo = true;
    if (await faz(c, m, texto, de)) {
      parar = null;
      edita = false;
    }
    indo = false;
  }
  const situa = (s: SituacaoClinica, texto: string): Promise<void> => vai({ situacao: s, ...(parar && aviso.trim() && { aviso: aviso.trim() }) }, texto, volta());
  const copia = (): Promise<void> => navigator.clipboard.writeText(`${location.protocol}//${c.endereco}${location.port ? `:${location.port}` : ''}`).then(() => avisos.mostra('Endereço copiado.'), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

<Pop titulo={c.nome} sub="{c.area ? `${c.area}. ` : ''}Aqui desde {diaCheio(c.desde)}" tipo="gaveta" {de} largura={460} {onfecha}>
  {#snippet children()}
    <div class="tudo">
      <div class="linha quebra"><span class={['etiqueta', SITUACAO[c.situacao].tom]}>{SITUACAO[c.situacao].t}</span><span class="apoio">{uso(c, Date.now()).t}</span></div>
      {#if c.aviso}<blockquote><small>{parada ? 'A gerência lê isto no lugar da tela de escrever' : 'Aviso'}</small>{c.aviso}</blockquote>{/if}
      <button class="end" onclick={copia}><span class="cresce corta">{c.endereco}</span><Icone nome="copia" t={18} /></button>

      {#if c.situacao === 'implantacao'}
        <section><h2>A chegada</h2><ol>{#each PASSOS as p, i (p)}{const n = $derived(i + 1)}<li class={{ feito: n < c.passo, vez: n === c.passo }}><i>{#if n < c.passo}<Icone nome="certo" t={14} />{:else}{n}{/if}</i><span class="cresce">{p}</span>{#if n === c.passo}<button class="bt tinta" disabled={indo} onclick={async () => { indo = true; await passo(c); indo = false; }}>{n < 5 ? 'Pronto' : 'Pôr no ar'}</button>{:else if n === c.passo - 1}<button class="bt solto" disabled={indo} onclick={() => vai({ passo: n }, `Voltou para ${p.toLowerCase()}.`, { passo: c.passo })}>Voltar aqui</button>{/if}</li>{/each}</ol></section>
      {/if}

      <section><h2>Plano</h2><div class="planos" role="radiogroup" aria-label="Plano">{#each planos as p (p.id)}{const cabe = $derived(p.usuarios_ate === null || c.usuarios <= p.usuarios_ate)}<button role="radio" aria-checked={c.plano.id === p.id} disabled={indo || !cabe} onclick={() => c.plano.id === p.id || vai({ plano: p.id }, `${c.nome} agora está no plano ${p.nome}.`, { plano: c.plano.id })}><b>{p.nome}</b><span>{precoDe(p)}</span><small>{cabe ? (p.usuarios_ate === null ? 'sem limite de pessoas' : `até ${plural(p.usuarios_ate, 'pessoa', 'pessoas')}`) : `não cabe: já são ${c.usuarios}`}</small></button>{/each}</div>
        <p class="miudo">{plural(c.usuarios, 'pessoa usa', 'pessoas usam')}, com {plural(c.modulos.length, 'módulo ligado', 'módulos ligados')}. Quem liga e desliga é a clínica.</p></section>

      <section><div class="linha larga"><h2>Quem responde</h2>{#if !edita}<button class="bt solto" onclick={() => (edita = true)}><Icone nome="lapis" t={16} />Mudar</button>{/if}</div>
        {#if edita}<form class="pilha surge" onsubmit={(e) => { e.preventDefault(); void vai({ responsavel: resp.trim(), ...(area.trim().length > 1 && { area: area.trim() }) }, 'Cadastro mudado.', { responsavel: c.responsavel, ...(c.area && { area: c.area }) }); }}><label class="campo"><span>Responsável</span><input class="entrada" required minlength="2" maxlength="120" bind:value={resp} /></label><label class="campo"><span>Área</span><input class="entrada" maxlength="80" bind:value={area} /></label><button class="bt tinta" disabled={indo}>Guardar</button></form>
        {:else}<p>{c.responsavel}</p>{/if}</section>

      <section><h2>Situação</h2>
        {#if parar}
          {const q = $derived(parar)}
          <form class="pilha surge" onsubmit={(e) => { e.preventDefault(); void situa(q, `${c.nome}: ${SITUACAO[q].t.toLowerCase()}.`); }}>
            <label class="campo"><span>{q === 'atencao' ? 'O que está acontecendo' : 'O que a gerência da clínica vai ler'}</span><textarea class="entrada" rows="3" required minlength="3" maxlength="300" data-foco bind:value={aviso}></textarea></label>
            <div class="moldes">{#each MOLDES[q] as m (m)}<button type="button" class="pilula" onclick={() => (aviso = m)}>{m}</button>{/each}</div>
            {#if q !== 'atencao'}<ul class="efeito"><li><Icone nome="x" t={16} />Ninguém escreve: nem agenda, nem prontuário, nem caixa.</li><li><Icone nome="certo" t={16} />Todos continuam lendo e baixando o que é da clínica.</li><li><Icone nome="certo" t={16} />Nada se apaga, e dá para voltar na hora.</li></ul>{/if}
            <div class="linha"><button type="button" class="bt" onclick={() => (parar = null)}>Voltar</button><button class={['bt cresce', q === 'atencao' ? 'tinta' : 'critico']} disabled={indo || aviso.trim().length < 3}>{q === 'suspensa' ? 'Suspender agora' : q === 'encerrada' ? 'Encerrar o contrato' : 'Marcar'}</button></div>
          </form>
        {:else}
          <div class="linha quebra">
            {#if parada || c.situacao === 'atencao'}<button class="bt tinta" disabled={indo} onclick={() => situa('ativa', `${c.nome} está ativa.`)}>{parada ? 'Voltar a funcionar' : 'Resolvido'}</button>{/if}
            {#if !parada && c.situacao !== 'atencao'}<button class="bt" onclick={() => { aviso = ''; parar = 'atencao'; }}>Pede atenção</button>{/if}
            {#if c.situacao !== 'suspensa' && c.situacao !== 'encerrada'}<button class="bt critico" onclick={() => { aviso = ''; parar = 'suspensa'; }}>Suspender</button>{/if}
            {#if c.situacao !== 'encerrada'}<button class="bt solto" onclick={() => { aviso = ''; parar = 'encerrada'; }}>Encerrar</button>{/if}
          </div>
        {/if}</section>
    </div>
  {/snippet}
</Pop>

<style>
  .tudo {
    display: grid;
    gap: 18px;
  }
  section {
    padding-top: 18px;
    border-top: 1px solid var(--linha);
  }
  h2 {
    margin-bottom: 10px;
    font-size: 15px;
  }
  .larga h2 {
    margin: 0;
  }
  blockquote {
    margin: 0;
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .end {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo-g);
    padding: 0 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-weight: 600;
    text-align: left;
  }
  ol li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    color: var(--tinta-2);
  }
  ol i {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    flex: none;
    border-radius: 50%;
    background: var(--nevoa);
    font-size: 12.5px;
    font-style: normal;
    font-weight: 600;
  }
  .feito i {
    background: var(--ambar);
    color: var(--tinta);
  }
  .vez {
    color: var(--tinta);
    font-weight: 600;
  }
  .vez i {
    background: var(--tinta);
    color: #fff;
  }
  .planos {
    display: grid;
    gap: 8px;
    margin-bottom: 10px;
  }
  .planos button {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0 12px;
    padding: 11px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    text-align: left;
  }
  .planos button:hover:not(:disabled) {
    border-color: var(--linha-forte);
  }
  .planos [aria-checked='true'] {
    border-color: var(--tinta);
    box-shadow: inset 0 0 0 1px var(--tinta);
  }
  b {
    font-weight: 600;
  }
  textarea {
    height: auto;
    padding-block: 12px;
    resize: vertical;
  }
  .moldes {
    display: grid;
    gap: 6px;
    justify-items: start;
  }
  .moldes button {
    height: auto;
    padding: 10px 14px;
    border-radius: var(--r);
    font-size: 13px;
    text-align: left;
    white-space: normal;
  }
  .efeito {
    display: grid;
    gap: 8px;
  }
  .efeito li {
    display: flex;
    gap: 10px;
  }
  .efeito :global(svg) {
    flex: none;
    margin-top: 3px;
  }
</style>
