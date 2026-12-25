<script lang="ts">
  import Quando from '../dinheiro/Quando.svelte';
  import type { Guia } from '../dinheiro/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, somaDias } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Dia } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** O caminho da guia: pedida, respondida, usada. Cada passo é anotado por uma pessoa. */
  const { g, de, onfecha, onmudou }: { g: Guia; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const pode = $derived(sessao.pode('LancarAtendimento'));
  let modo = $state<'ver' | 'sim' | 'nao'>('ver');
  // svelte-ignore state_referenced_locally
  let sessoes = $state(g.sessoes ?? 1);
  let vence = $state<Dia | ''>(somaDias(sessao.hoje, 30));
  let recurso = $state<Dia | ''>(somaDias(sessao.hoje, 7));
  let motivo = $state('');
  // svelte-ignore state_referenced_locally
  let senha = $state(g.senha ?? '');
  let erro = $state('');
  let indo = $state(false);

  async function muda(corpo: Partial<Guia>, fecha: () => void, diz: () => void): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await pede<Guia>('PATCH', `/autorizacoes/${g.id}`, { versao: g.versao, ...corpo });
      fecha();
      onmudou();
      diz();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga')) {
        erro = 'Esta guia mudou agora em outro computador. Já mostrei como está, confira e tente de novo.';
        onmudou();
      }
    } finally {
      indo = false;
    }
  }
  const nome = $derived(primeiro(g.paciente.nome));
  const passos = $derived([
    { t: 'Pedida', s: diaCheio(g.pedida_em), foi: true, ruim: false },
    { t: g.situacao === 'negada' ? 'Negada' : g.situacao === 'pedida' ? 'Resposta do convênio' : 'Autorizada', s: g.situacao === 'pedida' ? (g.motivo ?? 'ainda não veio') : (g.motivo ?? (g.sessoes ? `${g.sessoes} sessões` : '')), foi: g.situacao !== 'pedida', ruim: g.situacao === 'negada' },
    ...(g.situacao === 'negada' ? [{ t: 'Recurso', s: g.recurso_ate ? `até ${diaCheio(g.recurso_ate)}` : 'sem prazo anotado', foi: false, ruim: false }] : [{ t: g.situacao === 'vencida' ? 'Venceu' : 'Usar até', s: g.vence_em ? diaCheio(g.vence_em) : 'sem data', foi: g.situacao === 'vencida', ruim: g.situacao === 'vencida' }]),
  ]);
</script>

<Pop titulo={g.descricao} sub="{g.paciente.nome}, {g.convenio.nome}" tipo="gaveta" {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <ol>{#each passos as p, i (i)}<li class={['sobe', { foi: p.foi, ruim: p.ruim }]} style:--i={i}><i aria-hidden="true">{#if p.foi}<Icone nome={p.ruim ? 'x' : 'certo'} />{/if}</i><b>{p.t}</b><small>{p.s}</small></li>{/each}</ol>
      {#if g.senha && modo === 'ver'}<p class="apoio">Senha <b>{g.senha}</b></p>{/if}
      {#if !pode}<p class="apoio">Quem cuida das guias anota o que mudar.</p>
      {:else if modo === 'sim'}
        <div class="pilha sobe">
          <div class="campo"><span>Quantas sessões</span><Passo nome="Sessões" texto={String(sessoes)} menos={sessoes > 1} mais={sessoes < 999} onmenos={() => sessoes--} onmais={() => sessoes++} /></div>
          <Quando nome="Vale até" opcoes={[{ v: somaDias(sessao.hoje, 30), t: '30 dias' }, { v: somaDias(sessao.hoje, 60), t: '60 dias' }, { v: '', t: 'Sem data' }]} valor={vence} onmuda={(d) => (vence = d)} />
          <label class="campo"><span>Senha que o convênio deu</span><input class="entrada" maxlength="40" autocomplete="off" bind:value={senha} /></label>
          <button class="bt tinta todo" disabled={indo} onclick={() => muda({ situacao: 'autorizada', sessoes, vence_em: vence || null, senha: senha.trim() || null }, fecha, () => festa.mostra('Autorizada', `${nome} já pode marcar`))}>Guardar a autorização</button>
        </div>
      {:else if modo === 'nao'}
        <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); void muda({ situacao: 'negada', motivo: motivo.trim(), recurso_ate: recurso || null }, fecha, () => avisos.mostra('Anotado. O prazo do recurso aparece na lista')); }}>
          <label class="campo"><span>O que o convênio disse</span><input class="entrada" maxlength="200" placeholder="Faltou o laudo" bind:value={motivo} data-foco /></label>
          <Quando nome="Recurso até" opcoes={[{ v: somaDias(sessao.hoje, 7), t: '7 dias' }, { v: somaDias(sessao.hoje, 15), t: '15 dias' }, { v: '', t: 'Sem prazo' }]} valor={recurso} onmuda={(d) => (recurso = d)} />
          <button class="bt tinta todo" disabled={indo || motivo.trim().length < 5}>Guardar a negativa</button>
        </form>
      {:else if g.situacao === 'pedida'}
        <div class="linha"><button class="bt tinta cresce" data-foco onclick={() => (modo = 'sim')}>Autorizou</button><button class="bt cresce" onclick={() => (modo = 'nao')}>Negou</button></div>
      {:else if g.situacao === 'autorizada'}
        <button class="bt tinta todo" data-foco disabled={indo} onclick={() => muda({ usadas: g.usadas + 1 }, fecha, () => (g.sessoes && g.usadas + 1 >= g.sessoes ? festa.mostra('Última sessão usada', 'A guia se encerra sozinha') : avisos.mostra(`Uma sessão usada. ${g.sessoes ? `Restam ${g.sessoes - g.usadas - 1}` : ''}`)))}>Anotar uma sessão usada</button>
        {#if g.usadas}<button class="bt solto todo" disabled={indo} onclick={() => muda({ usadas: g.usadas - 1 }, fecha, () => avisos.mostra('Corrigido: uma sessão a menos'))}>Corrigir: foi uma a menos</button>{/if}
      {:else if g.situacao === 'negada'}
        <button class="bt tinta todo" data-foco disabled={indo} onclick={() => muda({ situacao: 'pedida', motivo: 'Recurso enviado ao convênio' }, fecha, () => avisos.mostra('Voltou para a espera, como recurso'))}>Já mandei o recurso</button>
        <button class="bt todo" onclick={() => (modo = 'sim')}>O convênio voltou atrás e autorizou</button>
      {:else}<button class="bt tinta todo" data-foco onclick={() => (modo = 'sim')}>Renovaram: anotar a nova data</button>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  ol {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    margin: 8px 0 4px;
  }
  li {
    position: relative;
    display: grid;
    gap: 2px;
    align-content: start;
    padding-right: 10px;
  }
  li + li::before {
    content: '';
    position: absolute;
    top: 9px;
    right: calc(100% - 1px);
    width: calc(100% - 26px);
    height: 6px;
    background: var(--linha);
  }
  .foi + .foi::before {
    background: var(--cor);
  }
  i {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    margin-bottom: 6px;
    border: 3px solid var(--linha-forte);
    border-radius: 50%;
    color: var(--papel);
  }
  .foi i {
    border-color: var(--cor);
    background: var(--cor);
  }
  .ruim i {
    border-color: var(--critico);
    background: var(--critico);
  }
  b {
    font-size: 13px;
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
</style>
