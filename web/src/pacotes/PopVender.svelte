<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Centavos, Dia, Id } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Fita from './Fita.svelte';
  import type { Pacote } from './regra';

  /** A venda: a fita se desenha enquanto a pessoa escreve, e o preço de cada sessão aparece antes de fechar. */
  const { tipos, quem = null, de, onfecha, onvendeu }: { tipos: { id: Id; nome: string; preco: Centavos | null }[]; quem?: { id: Id; nome: string } | null; de: Origem; onfecha: () => void; onvendeu: (p: Pacote) => void } = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let paciente = $state<{ id: Id; nome: string } | null>(quem);
  let tipo = $state<Id | ''>('');
  let total = $state(10);
  let preco = $state<Centavos | null>(null);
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
  const vale = $derived(Boolean(paciente && preco && total >= 1 && total <= 200 && !indo && (!ja || (antes <= total && (pago ?? 0) <= preco))));
  async function manda(fecha: () => void): Promise<void> {
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      const p = await pede<Pacote>('POST', '/pacotes-vendidos', { id, paciente_id: paciente!.id, nome: t ? `${plural(total, 'sessão', 'sessões')} de ${t.nome}`.slice(0, 120) : `Pacote de ${plural(total, 'sessão', 'sessões')}`, tipo_id: tipo || null, total, preco, validade, parcelas: vezes, ...(ja && { antes, pago_antes: pago ?? 0 }) });
      fecha();
      avisos.mostra(`Pacote vendido para ${paciente!.nome}`);
      onvendeu(p);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo="Vender pacote" {de} largura={460} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void manda(fecha); }}>
      <Fita p={{ total: Math.max(1, Math.min(200, total || 1)), preco: preco || 1, feitas: ja ? antes : 0, pago: ja ? (pago ?? 0) : 0 }} alta />
      <AchaPaciente rotulo={pal.Um} escolhido={paciente} onescolhe={(p) => (paciente = p)} foco={!quem} />
      <div class="dois">
        <label class="campo"><span>O que gasta uma sessão</span><select class="entrada" bind:value={tipo}><option value="">Qualquer atendimento</option>{#each tipos as x (x.id)}<option value={x.id}>{x.nome}</option>{/each}</select></label>
        <label class="campo curto"><span>Sessões</span><input class="entrada" type="number" inputmode="numeric" min="1" max="200" bind:value={total} /></label>
      </div>
      <div class="dois">
        <CampoReais rotulo="Preço do pacote" valor={preco} onmuda={(v) => (preco = v)} apoio={cada ? `${reais(cada)} por sessão${cheio && cheio > preco! ? `. Avulsas, sairiam por ${reais(cheio)}` : ''}` : cheio ? `Avulsas, saem por ${reais(cheio)}` : ''} />
        <label class="campo curto"><span>Em quantas vezes</span><input class="entrada" type="number" inputmode="numeric" min="1" max="24" bind:value={vezes} /></label>
      </div>
      <label class="campo"><span>Vale por</span><select class="entrada" bind:value={meses}><option value={3}>3 meses</option><option value={6}>6 meses</option><option value={12}>1 ano</option><option value={0}>Não vence</option></select></label>
      <label class="ja"><input type="checkbox" bind:checked={ja} /> Já começou antes de entrar na Silvea</label>
      {#if ja}<div class="dois sobe"><label class="campo curto"><span>Já feitas</span><input class="entrada" type="number" inputmode="numeric" min="0" max={total} bind:value={antes} /></label><CampoReais rotulo="Já pago" valor={pago} onmuda={(v) => (pago = v)} apoio="Não volta ao caixa." /></div>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>{indo ? 'Guardando' : 'Vender'}</button>
      <p class="miudo">{falta ? `${vezes > 1 ? `${vezes} parcelas entram` : `${reais(falta)} entra`} no caixa como a receber, a partir de hoje. ` : ''}Cada atendimento encerrado gasta uma sessão sozinho.</p>
    </form>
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
  .ja {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    font-size: 13.5px;
  }
</style>
