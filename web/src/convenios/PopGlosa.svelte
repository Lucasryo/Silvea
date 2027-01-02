<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, somaDias } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Retidos from './Retidos.svelte';
  import { corpoRetidos, retidoVale, type Imposto } from './retidos';
  import { comecoDaCarta, motivo, MOTIVOS, prazoDa, repete } from './regra';
  import type { Ficha, Glosa, Motivo } from './tipos';

  /** Uma recusa: a carta, a resposta e o que voltou. O começo da carta vem só do que está registrado. */
  const { g, de, onfecha, onmudou }: { g: Glosa; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const nega = sessao.pode('RegistrarGlosa') || sessao.pode('EditarFinanceiro');
  const recebe = sessao.pode('BaixarGuia') || sessao.pode('EditarFinanceiro');
  let modo = $state<'' | 'voltou' | 'perdeu' | 'corrige'>('');
  // svelte-ignore state_referenced_locally
  let carta = $state(g.recurso ?? (g.situacao === 'aberta' ? comecoDaCarta(g) : ''));
  // svelte-ignore state_referenced_locally
  let valor = $state<number | null>(g.valor);
  let dia = $state<Dia | ''>(sessao.hoje);
  let impostos = $state<Imposto[]>([]);
  function voltou(): void {
    valor = g.valor;
    modo = 'voltou';
    // Sem a ficha, a pessoa escreve o valor: receber não espera por ela.
    le<Ficha>(`/convenios/${g.convenio.id}`).then((f) => (impostos = f.retencoes.map((r) => ({ ...r, valor: null }))), () => {});
  }
  // svelte-ignore state_referenced_locally
  let qual = $state<Motivo>(g.motivo);
  // svelte-ignore state_referenced_locally
  let texto = $state(g.texto ?? '');
  // svelte-ignore state_referenced_locally
  let ate = $state<Dia | ''>(g.contesta_ate ?? '');
  let papel = $state.raw<Origem | null>(null);
  let erro = $state('');
  let indo = $state(false);
  const viva = $derived(g.situacao === 'aberta' || g.situacao === 'recorrida');
  const prazo = $derived(prazoDa(g));
  async function muda(corpo: Record<string, unknown>, diz: () => void, fecha?: () => void): Promise<boolean> {
    if (indo) return false;
    indo = true;
    erro = '';
    try {
      await pede<Glosa>('PATCH', `/glosas/${g.id}`, { versao: g.versao, ...corpo });
      fecha?.();
      onmudou();
      diz();
      return true;
    } catch (e) {
      erro = ehErro(e, 'versao_antiga') ? 'Alguém mexeu nisto agora. Já mostrei como está, confira e tente de novo.' : recado(e);
      onmudou();
      return false;
    } finally {
      indo = false;
    }
  }
  /** O papel sai com o texto guardado: guarda antes, se a pessoa mexeu. */
  async function abreCarta(e: MouseEvent): Promise<void> {
    const onde = origemDe(e);
    if (!viva || carta.trim() === (g.recurso ?? '') || !carta.trim() || (await muda({ acao: 'corrigir', recurso: carta.trim() }, () => {}))) papel = onde;
  }
</script>

{#if papel}
  {#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Carta para {g.convenio.nome}" sub={g.paciente.nome} folhas={[{ nome: 'Carta', caminho: `/glosas/${g.id}/papel` }]} de={papel ?? undefined} onfecha={() => (papel = null)} />{/await}
{:else}
  <Pop titulo="{motivo(g.motivo)}, {reais(g.valor)}" sub="{g.paciente.nome}, {g.convenio.nome}" tipo="gaveta" largura={460} {de} {onfecha}>
    {#snippet children(fecha)}
      <div class="pilha">
        <p class={['prazo', prazo.tom]}><b>{prazo.t}</b>{#if g.situacao === 'aberta' && g.contesta_ate}<span>contestar até {diaCheio(g.contesta_ate)}</span>{:else if g.situacao === 'recorrida' && g.recorreu_em}<span>contestado em {diaCheio(g.recorreu_em)}{g.responde_ate ? `, respondem até ${diaCheio(g.responde_ate)}` : ''}</span>{:else if g.respondida_em}<span>em {diaCheio(g.respondida_em)}</span>{/if}</p>
        <p class="apoio">{g.servico} com {g.profissional} em {diaCheio(g.dia)}. A clínica soube em {diaCheio(g.soube_em)}.{#if g.texto} "{g.texto}"{/if}</p>
        {#if repete(g)}<p class="repete">{repete(g)}</p>{/if}

        {#if modo === 'voltou'}
          <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); if (valor && dia) void muda({ acao: 'recuperar', valor, dia, retidos: corpoRetidos(impostos, valor) }, () => festa.mostra(`${reais(valor!)} de volta`, `${g.convenio.nome} pagou o que tinha negado`), fecha); }}>
            <CampoReais rotulo={impostos.length ? 'Quanto o convênio reconheceu' : 'Quanto voltou'} {valor} onmuda={(x) => (valor = x)} foco apoio={valor && valor < g.valor ? `Ficam ${reais(g.valor - valor)} sem receber.` : ''} />
            <Retidos bind:impostos reconheceu={valor ?? 0} />
            <Quando nome="Entrou em" opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: somaDias(sessao.hoje, -1), t: 'Ontem' }]} valor={dia} max={sessao.hoje} onmuda={(d) => (dia = d)} />
            <div class="linha"><button type="button" class="bt cresce" onclick={() => (modo = '')}>Voltar</button><button class="bt tinta cresce" disabled={indo || !valor || valor > g.valor || !dia || !retidoVale(impostos, valor)}>Pôr no caixa</button></div>
          </form>
        {:else if modo === 'perdeu'}
          <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); void muda({ acao: 'perder', texto: texto.trim() || null }, () => avisos.mostra(`${reais(g.valor)} dados por perdidos`), fecha); }}>
            <label class="campo"><span>O que aconteceu, se quiser contar</span><input class="entrada" maxlength="300" data-foco bind:value={texto} /></label>
            <p class="apoio">Sai da fila e conta como perda deste convênio. Dá para reabrir.</p>
            <div class="linha"><button type="button" class="bt cresce" onclick={() => (modo = '')}>Voltar</button><button class="bt critico cresce" disabled={indo}>Dar por perdido</button></div>
          </form>
        {:else if modo === 'corrige'}
          <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); void muda({ acao: 'corrigir', ...(qual !== g.motivo && { motivo: qual }), texto: texto.trim() || null, ...(ate && ate !== g.contesta_ate && { contesta_ate: ate }) }, () => { modo = ''; avisos.mostra('Corrigido'); }); }}>
            {#if g.motivo !== 'pagou_menos'}<Chips nome="Motivo" opcoes={MOTIVOS} valor={qual} onmuda={(m) => (qual = m)} />{/if}
            <label class="campo"><span>O que disseram</span><input class="entrada" maxlength="300" bind:value={texto} /></label>
            <Quando nome="Contestar até" opcoes={g.contesta_ate ? [{ v: g.contesta_ate, t: diaCheio(g.contesta_ate) }] : [{ v: '', t: 'Sem prazo' }]} valor={ate} onmuda={(d) => (ate = d)} />
            <div class="linha"><button type="button" class="bt cresce" onclick={() => (modo = '')}>Voltar</button><button class="bt tinta cresce" disabled={indo}>Guardar</button></div>
          </form>
        {:else}
          {#if viva && nega}
            <label class="campo"><span>{g.situacao === 'aberta' ? 'Por que contestamos' : 'O que foi enviado'}</span><textarea class="entrada" rows="7" maxlength="4000" bind:value={carta}></textarea></label>
            {#if g.situacao === 'aberta' && !g.recurso}<p class="miudo">Um começo com o que está registrado. Leia, complete e assine.</p>{/if}
          {:else if g.recurso}<p class="escrito">{g.recurso}</p>{/if}
          {#if nega}<button class="bt todo" disabled={indo} onclick={abreCarta}>Ver a carta em papel</button>{/if}
          {#if g.situacao === 'aberta' && nega}
            <button class="bt tinta todo" data-foco disabled={indo} onclick={() => muda({ acao: 'recorrer', recurso: carta.trim() || null, dia: sessao.hoje }, () => avisos.mostra('Contestado. Agora a conta é do prazo deles'), fecha)}>Já contestei</button>
          {/if}
          {#if g.situacao !== 'recuperada'}
            <div class="linha">
              {#if recebe}<button class={['bt cresce', { tinta: g.situacao === 'recorrida' }]} onclick={voltou}>O dinheiro voltou</button>{/if}
              {#if viva && nega}<button class="bt cresce" onclick={() => (modo = 'perdeu')}>Dar por perdido</button>{/if}
            </div>
          {/if}
          {#if g.situacao === 'perdida' && nega}<button class="bt solto todo" disabled={indo} onclick={() => muda({ acao: 'reabrir' }, () => avisos.mostra('De volta à fila'), fecha)}>Reabrir</button>{/if}
          {#if viva && nega}<button class="bt solto todo" onclick={() => (modo = 'corrige')}>Corrigir motivo ou prazo</button>{/if}
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <Aconteceu alvo={g.id} vazio="Está na fila desde que a clínica soube, sem nenhuma mudança." />
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .prazo b {
    display: block;
    font-size: 20px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }
  .prazo span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .prazo.atencao b {
    color: var(--atencao);
  }
  .prazo.critico b {
    color: var(--critico);
  }
  .repete {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--suave);
    font-size: 13px;
  }
  .escrito {
    padding-left: 11px;
    border-left: 2px solid var(--linha-forte);
    white-space: pre-wrap;
  }
  textarea {
    line-height: 1.5;
  }
</style>
