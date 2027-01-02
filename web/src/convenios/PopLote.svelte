<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { onMount } from 'svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { cento, parteDe, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto, somaDias } from '../nucleo/tempo';
  import { lista, plural } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { MOTIVOS } from './regra';
  import type { Conta, Ficha, Linha, Motivo } from './tipos';

  /** Entregar, dar por pago ou dar por negado, vários de uma vez. O que falta aparece antes, e não depois. */
  type Item = Pick<Conta, 'id' | 'dia' | 'paciente' | 'servico' | 'valor' | 'sem_senha' | 'papel'>;
  interface Props { faz: 'enviar' | 'receber' | 'negar'; itens: Item[]; l: Pick<Linha, 'id' | 'nome'>; de: Origem; onfecha: () => void; onpronto: () => void }
  const { faz, itens, l, de, onfecha, onpronto }: Props = $props();
  const id = uuid7();
  let dia = $state<Dia | ''>(sessao.hoje);
  let protocolo = $state('');
  let porque = $state<Motivo | null>(null);
  let texto = $state('');
  let erro = $state('');
  let indo = $state(false);
  const total = $derived(itens.reduce((s, c) => s + c.valor, 0));
  // Quanto veio por cada uma. Começa no combinado, e só o que veio diferente se mexe.
  // svelte-ignore state_referenced_locally
  const veio = $state<Record<Id, number | null>>(Object.fromEntries(itens.map((c) => [c.id, c.valor])));
  let umPorUm = $state(false);
  const entrou = $derived(itens.reduce((s, c) => s + (veio[c.id] ?? 0), 0));
  /** O imposto que ele desconta antes de pagar. Vem da ficha em porcentagem, e o valor se corrige pelo demonstrativo. */
  let impostos = $state<{ nome: string; por: number | null; valor: number | null }[]>([]);
  onMount(() => {
    // Sem a ficha, a pessoa escreve o valor: receber não espera por ela.
    if (faz === 'receber') le<Ficha>(`/convenios/${l.id}`).then((f) => (impostos = f.retencoes.map((r) => ({ ...r, valor: null }))), () => {});
  });
  const quanto = (r: (typeof impostos)[number]): number => r.valor ?? (r.por === null ? 0 : parteDe(entrou, r.por));
  const reteve = $derived(impostos.reduce((s, r) => s + quanto(r), 0));
  const caiu = $derived(entrou - reteve);
  const semSenha = $derived(itens.filter((c) => c.sem_senha));
  const papeis = $derived([...new Set(itens.map((c) => c.papel).filter((x): x is string => Boolean(x)))]);
  const N = $derived(plural(itens.length, 'atendimento', 'atendimentos'));
  const vale = $derived(Boolean(dia) && !indo && (faz === 'enviar' || (faz === 'receber' ? itens.every((c) => (veio[c.id] ?? 0) > 0) && caiu > 0 && impostos.every((r) => !quanto(r) || r.nome.trim()) : Boolean(porque) && (porque !== 'outro' || texto.trim().length > 1))));
  const TITULO = { enviar: 'Enviei ao convênio', receber: 'O convênio pagou', negar: 'O convênio negou' };
  const ROTULO = { enviar: 'Enviado em', receber: 'Entrou em', negar: 'Soube em' };

  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!vale) return;
    indo = true;
    erro = '';
    const r = `/convenios/${l.id}`;
    try {
      if (faz === 'enviar') {
        const x = await pede<{ paga_ate: Dia | null }>('POST', `${r}/enviar`, { id, producao: itens.map((c) => c.id), enviada_em: dia, protocolo: protocolo.trim() || null }, { repete: true });
        avisos.mostra(x.paga_ate ? `${N} em Enviado. O pagamento vem até ${diaCurto(x.paga_ate)}` : `${N} em Enviado`);
      } else if (faz === 'receber') {
        const x = await pede<{ a_menos: number }>('POST', `${r}/receber`, { id, linhas: itens.map((c) => ({ id: c.id, pago: veio[c.id] })), retidos: impostos.filter((r) => quanto(r) > 0).map((r) => ({ nome: r.nome.trim(), valor: quanto(r) })), dia }, { repete: true });
        if (x.a_menos) avisos.mostra(`${reais(caiu)} no caixa. ${plural(x.a_menos, 'veio curto e está', 'vieram curtos e estão')} em Negado`);
        else festa.mostra(`${reais(caiu)} no caixa`, reteve ? `${l.nome} pagou ${N} e reteve ${reais(reteve)}` : `${l.nome} pagou ${N}`);
      } else {
        const x = await pede<{ contesta_ate: Dia | null }>('POST', `${r}/negar`, { producao: itens.map((c) => c.id), motivo: porque, texto: texto.trim() || null, soube_em: dia });
        avisos.mostra(x.contesta_ate ? `Dá para contestar até ${diaCheio(x.contesta_ate)}` : 'Anotado. Ponha na ficha do convênio o prazo para contestar');
      }
      fecha();
      onpronto();
    } catch (x) {
      erro = recado(x);
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa={faz === 'enviar' ? 'papel' : faz === 'receber' ? 'recebe' : undefined} titulo={TITULO[faz]} sub="{N} de {l.nome}, {reais(total)}" tipo="centro" largura={460} {de} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => manda(e, fecha)}>
      {#if faz === 'enviar' && semSenha.length}<p class="cuidado sobe">{semSenha.length === itens.length ? 'Nenhum tem' : plural(semSenha.length, 'está sem', 'estão sem')} a senha que {l.nome} pede{semSenha.length <= 3 ? `: ${lista(semSenha.map((c) => c.paciente.nome))}` : ''}. Sem ela, costuma voltar negado.</p>{/if}
      {#if faz === 'enviar' && papeis.length}<p class="apoio">Vai junto: {lista(papeis).toLowerCase()}.</p>{/if}
      {#if faz === 'receber'}
        <div class="entrou"><span>{impostos.length ? 'O convênio reconheceu' : entrou === total ? 'Entra no caixa' : 'Veio diferente'}</span><b>{reais(entrou)}</b>{#if entrou < total}<small>faltam {reais(total - entrou)}, que vão para Negado</small>{:else if entrou > total}<small>{reais(entrou - total)} a mais</small>{/if}</div>
        {#if impostos.length}
          <ul class="conta" aria-label="Imposto que o convênio reteve">
            {#each impostos as r, i (i)}<li><span class="cresce">{#if r.por === null}<input class="entrada" maxlength="40" autocomplete="off" placeholder="Nome do imposto" aria-label="Nome do imposto" bind:value={r.nome} />{:else}<b>{r.nome}</b><small>{cento(r.por)} do que ele reconheceu</small>{/if}</span><span class="quanto"><CampoReais escondido rotulo="Quanto reteve de {r.nome || 'imposto'}" valor={quanto(r) || null} onmuda={(x) => (r.valor = x ?? 0)} /></span></li>{/each}
            <li class="cai"><b class="cresce">Cai na conta</b><b>{reais(caiu)}</b></li>
          </ul>
          <p class="miudo">O imposto entra à parte. Não é recusa, e não baixa o repasse de quem atendeu.{#if umPorUm}{' '}Em cada guia, ponha o valor antes do imposto.{/if}</p>
        {/if}
        {#if umPorUm}
          <ul class="rola sobe">{#each itens as c, i (c.id)}<li><span class="cresce"><b class="corta">{c.paciente.nome}</b><small>{c.servico}, {diaCurto(c.dia)}. {c.valor ? `Combinado ${reais(c.valor)}` : 'Falta o valor'}</small></span><span class="quanto"><CampoReais escondido rotulo="Quanto veio por {c.paciente.nome}" valor={veio[c.id] ?? null} onmuda={(x) => (veio[c.id] = x)} foco={i === 0} /></span></li>{/each}</ul>
        {:else}<button type="button" class="bt" onclick={() => (umPorUm = true)}>{itens.length === 1 ? 'Veio outro valor' : 'Algum veio com outro valor'}</button>{/if}
        {#if !impostos.length}<button type="button" class="bt link" onclick={() => impostos.push({ nome: '', por: null, valor: null })}>Descontaram imposto</button>{/if}
      {/if}
      {#if faz === 'negar'}
        <Chips nome="O que o convênio disse" opcoes={MOTIVOS} valor={porque} onmuda={(m) => (porque = m)} />
        <label class="campo"><span>{porque === 'outro' ? 'Conte o motivo' : 'Algo mais?'}</span><input class="entrada" maxlength="300" bind:value={texto} /></label>
      {/if}
      <Quando nome={ROTULO[faz]} opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: somaDias(sessao.hoje, -1), t: 'Ontem' }]} valor={dia} max={sessao.hoje} onmuda={(d) => (dia = d)} />
      {#if faz === 'enviar'}<label class="campo"><span>Protocolo, se deram um</span><input class="entrada" maxlength="60" autocomplete="off" bind:value={protocolo} /></label>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" data-foco={(faz !== 'negar' && !umPorUm) || undefined} disabled={!vale}>{faz === 'enviar' ? 'Marcar como enviado' : faz === 'receber' ? `Confirmar ${reais(caiu)}` : 'Pôr na fila para contestar'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  .cuidado {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .entrou {
    display: grid;
    gap: 1px;
  }
  .entrou span,
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .entrou > b {
    font-size: 26px;
    font-weight: 650;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }
  ul {
    max-height: 280px;
    margin-inline: -18px;
    padding-inline: 18px;
    border-block: 1px solid var(--linha);
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li .cresce {
    min-width: 0;
  }
  li b {
    display: block;
    font-weight: 600;
  }
  li small {
    display: block;
  }
  .conta {
    max-height: none;
  }
  .conta + .miudo {
    margin-top: -6px;
  }
  .cai b:last-child {
    font-variant-numeric: tabular-nums;
  }
  .quanto {
    flex: 0 0 128px;
  }
</style>
