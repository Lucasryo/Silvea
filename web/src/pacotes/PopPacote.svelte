<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import PorQue from '../dinheiro/PorQue.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import type { Centavos, Dia, Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Fita from './Fita.svelte';
  import { dasParcelas, faltam, resumo, situacao, type Aberto, type Pacote } from './regra';

  /** Um pacote por dentro: as sessões, o dinheiro e a conta de parar, à vista antes de alguém pedir. */
  const { id, nome, de, onfecha, onmudou }: { id: Id; nome: string; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const vende = sessao.pode('VenderPacote');
  let d = $state.raw<Aberto | null>(null);
  let erro = $state('');
  let indo = $state(false);
  async function busca(): Promise<void> {
    try {
      d = await le<Aberto>(`/pacotes-vendidos/${id}`);
    } catch (e) {
      erro = recado(e);
    }
  }
  void busca();
  // A parcela recebida por cima desta janela aparece paga aqui.
  $effect(() => vigia(['caixa'], busca));
  const recebe = sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro');
  const p = $derived(d?.pacote);
  let dia = $state<Dia>(sessao.hoje);
  let parando = $state(false);
  let devolver = $state<Centavos | null>(null);
  let motivo = $state('');
  async function faz(metodo: 'POST' | 'PUT', caminho: string, corpo: unknown, diz: string): Promise<boolean> {
    indo = true;
    erro = '';
    let deu = false;
    try {
      await pede<Pacote>(metodo, caminho, corpo);
      avisos.mostra(diz);
      deu = true;
    } catch (e) {
      erro = recado(e);
    }
    await busca();
    onmudou();
    indo = false;
    return deu;
  }
  function cobra(): void {
    pedidos.caixa = p!.paciente;
    rota.vai('/caixa');
  }
</script>

<Pop titulo={nome} sub={p?.nome ?? ''} tipo="gaveta" {de} largura={460} {onfecha}>
  {#snippet children()}
    {#if p && d}
      <Fita {p} alta />
      <p class="diz"><b>{resumo(p)}</b><span class={['etiqueta', { atencao: situacao(p).pesa }]}>{situacao(p).t}</span></p>
      <dl>
        <div><dt>Pago</dt><dd>{reais(p.pago)} de {reais(p.preco)}</dd></div>
        {#if p.a_atender && !p.parado_em}<div><dt>Pago e ainda não atendido</dt><dd>{reais(p.a_atender)}</dd></div>{/if}
        {#if p.passou}<div><dt>Feito e ainda não pago</dt><dd class="ruim">{reais(p.passou)}</dd></div>{/if}
        <div><dt>Gasta uma sessão</dt><dd>{p.tipo ?? 'Qualquer atendimento'}</dd></div>
        <div><dt>Vale até</dt><dd>{#if vende && !p.parado_em}<input class="entrada" type="date" aria-label="Validade" min={p.vendido_em} value={p.validade ?? ''} disabled={indo} onchange={(e) => void faz('PUT', `/pacotes-vendidos/${id}`, { versao: p.versao, validade: e.currentTarget.value || null }, 'Validade mudada')} />{:else}{p.validade ? diaCheio(p.validade) : 'Não vence'}{/if}</dd></div>
        {#if p.parado_em}<div><dt>Parou</dt><dd>{diaCheio(p.parado_em)}. {p.parado_motivo}</dd></div>{/if}
      </dl>
      {#if d.parcelas.length}
        <h3>O dinheiro</h3>
        <ul>{#each d.parcelas as x (x.id)}<li><span class="cresce">{x.entrada ? (x.situacao === 'confirmado' ? 'Entrou' : 'Vence') : x.situacao === 'confirmado' ? 'Devolvido' : 'Devolver'}<small>{diaCurto(x.vence_em)}</small></span><b>{reais(x.valor)}</b>{#if recebe && x.entrada && x.situacao === 'previsto'}<button class="bt" aria-label="Receber {reais(x.valor)}, vence {diaCurto(x.vence_em)}" onclick={(e) => (pedidos.receber = { id: p.paciente_id, nome: p.paciente, conta: x.id, de: origemDe(e) })}>Receber</button>{/if}</li>{/each}</ul>
        {#if sessao.pode('VerFinanceiro')}<button class="bt" onclick={cobra}>Ver no caixa</button>{/if}
      {/if}
      <h3>As sessões</h3>
      <ul>
        {#if p.antes}<li><span class="cresce">{p.antes} antes da Silvea</span></li>{/if}
        {#each d.usos as u, i (u.id)}<li><span class="cresce">{p.antes + i + 1}ª, {diaCurto(u.dia)}<small>{u.sozinha ? `Atendimento encerrado${u.com ? `, ${u.com}` : ''}` : (u.nota ?? 'Anotada à mão')}</small></span>{#if vende && !p.parado_em}<button class="bt solto" disabled={indo} aria-label="Devolver a sessão de {diaCurto(u.dia)} ao saldo" onclick={() => void faz('POST', `/pacotes-vendidos/${id}/usos/${u.id}/tirar`, { versao: u.versao }, 'A sessão voltou para o saldo')}>Devolver</button>{/if}</li>{/each}
        {#if !p.antes && !d.usos.length}<li class="apoio">Nenhuma ainda. O atendimento encerrado conta sozinho.</li>{/if}
      </ul>
      {#if vende && !p.parado_em && faltam(p)}
        <div class="linha anota"><input class="entrada" type="date" aria-label="Dia da sessão" max={sessao.hoje} bind:value={dia} /><button class="bt" disabled={indo || !dia} onclick={() => void faz('POST', `/pacotes-vendidos/${id}/usos`, { id: uuid7(), dia }, 'Sessão anotada')}>Anotar uma sessão</button></div>
        {#if parando}
          <form class="parar sobe" onsubmit={(e) => { e.preventDefault(); void faz('POST', `/pacotes-vendidos/${id}/parar`, { versao: p.versao, devolver: devolver ?? 0, motivo }, 'Pacote encerrado').then((x) => x && (parando = false)); }}>
            <p>{p.passou ? `Fez ${reais(p.passou)} a mais do que pagou.` : p.a_atender ? `Pagou ${reais(p.pago)} e fez ${reais(p.feito)}. Sobram ${reais(p.a_atender)}.` : 'O que foi pago é o que foi feito.'} {dasParcelas(p, devolver)}</p>
            <CampoReais rotulo="Devolver" valor={devolver} onmuda={(v) => (devolver = v)} apoio="Pelo preço da sessão dentro do pacote. Se o contrato diz outra conta, vale o contrato." />
            <PorQue motivos={['Pediu para parar', 'Teve alta', 'Mudou de cidade']} bind:valor={motivo} maximo={300} />
            {#if devolver === null || devolver > p.pago || motivo.trim().length < 5}<p class="miudo" role="status">{devolver === null ? 'Escreva quanto devolver, ou 0.' : devolver > p.pago ? `Dá para devolver até ${reais(p.pago)}.` : 'Escolha ou escreva o motivo.'}</p>{/if}
            <div class="linha"><button type="button" class="bt" onclick={() => (parando = false)}>Continuar o pacote</button><button class="bt tinta" disabled={indo || motivo.trim().length < 5 || devolver === null || devolver > p.pago}>{devolver ? `Parar e devolver ${reais(devolver)}` : 'Parar o pacote'}</button></div>
          </form>
        {:else if sessao.pode('EditarFinanceiro')}<button class="bt solto" onclick={() => { devolver = p.a_atender; parando = true; }}>Parar antes do fim{p.a_atender ? `, devolver ${reais(p.a_atender)}` : ''}</button>{/if}
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <Aconteceu alvo={id} />
    {:else if erro}<p class="erro" role="alert">{erro}</p>
    {:else}<Osso n={4} />{/if}
  {/snippet}
</Pop>

<style>
  .diz {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 12px;
    margin: 10px 0 4px;
  }
  dl,
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  dl div,
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 40px;
    padding: 5px 0;
    border-bottom: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
    font-weight: 550;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  h3 {
    margin: 16px 0 2px;
    font-size: 13px;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 400;
  }
  .ruim {
    color: var(--critico);
  }
  .anota {
    margin-top: 10px;
  }
  .anota .entrada {
    max-width: 160px;
  }
  .parar {
    display: grid;
    gap: 12px;
    margin-top: 12px;
    padding: 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
</style>
