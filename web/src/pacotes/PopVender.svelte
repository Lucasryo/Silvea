<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import type { Orcamento, OrcamentoCurto } from '../dinheiro/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, partes, somaDias } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Centavos, Dia, Id } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Fita from './Fita.svelte';
  import { nomeDoPacote, viraPacote, type Pacote } from './regra';

  /** A venda: a fita se desenha enquanto a pessoa escreve, e o preço de cada sessão aparece antes de fechar. */
  const { tipos, quem = null, orcamento = null, de, onfecha, onvendeu }: { /** Fechado há pouco: o pacote conta as sessões dele, com as mesmas parcelas. */ orcamento?: Orcamento | null; tipos: { id: Id; nome: string; preco: Centavos | null }[]; quem?: { id: Id; nome: string } | null; de: Origem; onfecha: () => void; onvendeu: (p: Pacote) => void } = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let paciente = $state<{ id: Id; nome: string } | null>(orcamento?.paciente ?? quem);
  /** Quem compra na primeira visita ainda não tem ficha: ela se cria aqui, e a venda continua. */
  let nova = $state<string | null>(null);
  // svelte-ignore state_referenced_locally
  const veio = orcamento && viraPacote(orcamento);
  // svelte-ignore state_referenced_locally
  let tipo = $state<Id | ''>(tipos.find((x) => veio && semAcento(x.nome) === semAcento(veio.nome))?.id ?? '');
  let total = $state(veio?.total ?? 10);
  let escrito = $state<Centavos | null>(null);
  /** Os orçamentos que a pessoa já fechou e que ainda não viraram pacote: vender de novo cobraria duas vezes. */
  // svelte-ignore state_referenced_locally
  let fechados = $state.raw<OrcamentoCurto[]>(orcamento ? [orcamento] : []);
  // svelte-ignore state_referenced_locally
  let deste = $state<Id | 'outra' | ''>(orcamento?.id ?? '');
  // svelte-ignore state_referenced_locally
  const fixo = Boolean(orcamento);
  $effect(() => {
    const p = paciente;
    if (fixo) return;
    fechados = [];
    deste = '';
    if (p) void le<{ itens: OrcamentoCurto[] }>(`/orcamentos?situacao=fechado&paciente_id=${p.id}`).then((r) => paciente?.id === p.id && (fechados = r.itens.filter((o) => !o.pacote_id && (o.respondido_em ?? '') > somaDias(sessao.hoje, -365))), () => {});
  });
  const doOrcamento = $derived(fechados.find((o) => o.id === deste));
  const preco = $derived(doOrcamento ? doOrcamento.a_pagar : escrito);
  let vezes = $state(1);
  let meses = $state(6);
  let ja = $state(false);
  let antes = $state(0);
  let pago = $state<Centavos | null>(0);
  let indo = $state(false);
  let erro = $state('');
  const t = $derived(tipos.find((x) => x.id === tipo));
  const cheio = $derived(t?.preco ? t.preco * total : null);
  const cada = $derived(preco && total ? Math.round(preco / total) : null);
  const validade = $derived<Dia | null>(meses ? somaDias(sessao.hoje, meses * 30) : null);
  const falta = $derived(Math.max(0, (preco ?? 0) - (ja ? (pago ?? 0) : 0)));
  const oque = $derived(!paciente ? 'Escolha para quem é.' : fechados.length && !deste ? 'Diga se é de um orçamento já fechado.' : !(total >= 1 && total <= 200) ? 'São de 1 a 200 sessões.' : !preco ? 'Escreva o preço do pacote.' : ja && antes > total ? 'Já feitas não pode passar das sessões do pacote.' : ja && !doOrcamento && (pago ?? 0) > preco ? 'Já pago não pode passar do preço.' : '');
  const vale = $derived(!oque && !indo);
  async function manda(fecha: () => void): Promise<void> {
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      const p = await pede<Pacote>('POST', '/pacotes-vendidos', { id, paciente_id: paciente!.id, nome: nomeDoPacote(total, t?.nome), tipo_id: tipo || null, total, preco, validade, parcelas: vezes, ...(ja && { antes, pago_antes: doOrcamento ? 0 : (pago ?? 0) }), ...(doOrcamento ? { orcamento_id: doOrcamento.id } : fechados.length && { a_parte: true }) });
      fecha();
      avisos.mostra(doOrcamento ? `Sessões de ${paciente!.nome} contadas no pacote` : `Pacote vendido para ${paciente!.nome}`);
      onvendeu(p);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="sessoes" titulo={fixo ? 'Contar as sessões?' : 'Vender pacote'} sub={fixo ? 'O orçamento fechado vira um pacote, e cada atendimento gasta uma sessão. Nada é cobrado de novo.' : ''} {de} largura={460} {onfecha}>
  {#snippet children(fecha)}
    {#if nova !== null}
      {#await import('../pecas/NovoPaciente.svelte') then { default: NovoPaciente }}<NovoPaciente nome={nova} onpronto={(p) => { paciente = { id: p.id, nome: p.nome_social ?? p.nome }; nova = null; }} />{/await}<button class="bt solto todo" onclick={() => (nova = null)}>Voltar</button>
    {:else}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void manda(fecha); }}>
      <Fita p={{ total: Math.max(1, Math.min(200, total || 1)), preco: preco || 1, feitas: ja ? antes : 0, pago: ja ? (pago ?? 0) : 0 }} alta />
      {#if fixo}<p><b>{paciente?.nome}</b><small>{orcamento?.titulo}, {reais(preco ?? 0)}</small></p>
      {:else}<AchaPaciente rotulo={pal.Um} escolhido={paciente} onescolhe={(p) => (paciente = p)} foco={!quem} onnovo={sessao.pode('EditarPaciente') ? (n) => (nova = n) : undefined} />{/if}
      {#if fechados.length && !fixo}
        <fieldset class="ja-fechou sobe"><legend>{paciente?.nome} já fechou {fechados.length === 1 ? 'um orçamento' : 'orçamentos'}. O pacote é dele?</legend>
          {#each fechados as o (o.id)}<label class="ja"><input type="radio" value={o.id} bind:group={deste} /><span>Sim, de {o.titulo}, {reais(o.a_pagar)}{o.respondido_em ? `, fechado em ${diaCurto(partes(o.respondido_em, sessao.fuso).dia)}` : ''}</span></label>{/each}
          <label class="ja"><input type="radio" value="outra" bind:group={deste} /><span>Não, é outra venda, e cobra de novo</span></label>
        </fieldset>
      {/if}
      <div class="dois">
        <label class="campo"><span>O que gasta uma sessão</span><select class="entrada" bind:value={tipo}><option value="">Qualquer atendimento</option>{#each tipos as x (x.id)}<option value={x.id}>{x.nome}</option>{/each}</select></label>
        <label class="campo curto"><span>Sessões</span><input class="entrada" type="number" inputmode="numeric" min="1" max="200" bind:value={total} /></label>
      </div>
      {#if !doOrcamento}<div class="dois">
        <CampoReais rotulo="Preço do pacote" valor={escrito} onmuda={(v) => (escrito = v)} apoio={cada ? `${reais(cada)} por sessão${cheio && cheio > preco! ? `. Avulsas, sairiam por ${reais(cheio)}` : ''}` : cheio ? `Avulsas, saem por ${reais(cheio)}` : ''} />
        <label class="campo curto"><span>Em quantas vezes</span><input class="entrada" type="number" inputmode="numeric" min="1" max="24" bind:value={vezes} /></label>
      </div>{/if}
      <label class="campo"><span>Vale por</span><select class="entrada" bind:value={meses}><option value={3}>3 meses</option><option value={6}>6 meses</option><option value={12}>1 ano</option><option value={0}>Não vence</option></select></label>
      <label class="ja"><input type="checkbox" bind:checked={ja} /> Já começou antes de entrar na Silvea</label>
      {#if ja}<div class="dois sobe"><label class="campo curto"><span>Já feitas</span><input class="entrada" type="number" inputmode="numeric" min="0" max={total} bind:value={antes} /></label>{#if !doOrcamento}<CampoReais rotulo="Já pago" valor={pago} onmuda={(v) => (pago = v)} apoio="Não volta ao caixa." />{/if}</div>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if oque && !indo}<p class="miudo" role="status">{oque}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>{indo ? 'Guardando' : doOrcamento ? 'Criar o pacote' : 'Vender'}</button>
      <p class="miudo">{doOrcamento ? 'As parcelas continuam as do orçamento. ' : falta ? `${vezes > 1 ? `${vezes} parcelas entram` : `${reais(falta)} entra`} no caixa como a receber, a partir de hoje. ` : ''}Cada atendimento encerrado gasta uma sessão sozinho.</p>
    </form>{/if}
  {/snippet}
</Pop>

<style>
  .dois {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 12px;
  }
  .dois > :global(*) {
    flex: 1 1 200px;
    min-width: 0;
  }
  .dois > .curto {
    flex: 0 1 120px;
  }
  fieldset {
    margin: 0;
    padding: 10px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  legend {
    padding: 0 4px;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .ja {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    font-size: 13.5px;
  }
</style>
