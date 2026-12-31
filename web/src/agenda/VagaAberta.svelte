<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { zap } from '../comercial/regra';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao, horaDe } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { Perto, quemServe } from './candidatos.svelte';
  import { agenda } from './estado.svelte';
  import { quemSao } from './quem.svelte';
  import { convite, type Cabe } from './vaga';
  import { vagas, type Aberta, type Chamado } from './vagas.svelte';

  /** Uma vaga por dentro: quem cuida, quem foi chamado e até quando responde, e quem chamar em seguida. */
  interface Props { v: Aberta; minha: boolean; onpronto: () => void; onsai: () => void }
  const { v, minha, onpronto, onsai }: Props = $props();
  const CABEM = 6;
  let indo = $state('');
  let tudo = $state(false);
  // svelte-ignore state_referenced_locally
  const perto = new Perto(v.inicio);
  onMount(() => perto.liga());
  const lista = $derived(perto.leu ? quemServe(v, perto) : null);
  const chamado = (x: Cabe): Chamado | undefined => v.chamados.findLast((c) => c.paciente.id === x.paciente.id);
  /** Quem está respondendo primeiro, depois quem falta chamar. Quem recusou sai da frente. */
  const candidatos = $derived((lista ?? []).filter((x) => chamado(x)?.resposta !== 'recusou').sort((a, b) => Number(!chamado(a)) - Number(!chamado(b))));
  const vistos = $derived(tudo ? candidatos : candidatos.slice(0, CABEM));
  const recusaram = $derived(v.chamados.filter((c) => c.resposta === 'recusou'));
  const vivo = $derived(v.chamados.some((c) => !c.resposta && Date.parse(c.responder_ate) > sessao.agora));
  $effect(() => {
    for (const x of vistos) void quemSao.busca(x.paciente.id);
  });

  // Prazos que cabem antes da hora: a resposta que chega depois não serve.
  const falta = $derived(Math.floor((Date.parse(v.inicio) - sessao.agora) / 60_000));
  const PRAZOS = [15, 30, 60, 120, 1440];
  const prazos = $derived(PRAZOS.filter((p) => p < falta).slice(0, 5));
  let quer = $state<number | null>(null);
  const prazo = $derived(quer && prazos.includes(quer) ? quer : (prazos.filter((p) => p <= Math.min(60, falta / 3)).at(-1) ?? prazos[0] ?? 5));

  const curto = $derived(agenda.prof(v.profissional_id)?.curto ?? '');
  const texto = (x: Cabe): string => convite(x.paciente.nome, { ...v, de: v.de.compromisso_id }, curto, sessao.clinica?.nome ?? '', sessao.hoje, sessao.fuso);
  const parte = (c: Chamado): number => Math.max(0, Math.min(1, (Date.parse(c.responder_ate) - sessao.agora) / (Date.parse(c.responder_ate) - Date.parse(c.chamado_em))));

  /** Um horário por pessoa nesta vaga: o segundo toque é o mesmo pedido. */
  const ids = new Map<string, string>();
  const idDe = (x: Cabe): string => ids.get(x.id) ?? (ids.set(x.id, uuid7()), ids.get(x.id)!);
  async function com(x: Cabe, faz: () => Promise<unknown>): Promise<void> {
    if (indo) return;
    indo = x.id;
    await faz();
    indo = '';
  }
  const chama = (x: Cabe, por: Chamado['por']): Promise<void> => com(x, () => vagas.chama(v, { paciente_id: x.paciente.id, espera_id: x.espera?.id ?? null, por, minutos: prazo }));

  async function fica(x: Cabe): Promise<void> {
    const c = chamado(x);
    if (c && !c.resposta) await vagas.responde(c, 'quer');
    if (x.vem) {
      agenda.aplica(x.vem);
      if (!(await agenda.move(x.vem.id, { inicio: v.inicio, profissional_id: v.profissional_id, sala_id: v.sala_id }))) return;
      if (x.vem.situacao === 'marcado') void agenda.passa(x.vem.id, 'confirmado');
    } else {
      const erro = await agenda.marca({ id: idDe(x), paciente: x.paciente, profissional_id: v.profissional_id, sala_id: v.sala_id, tipo_id: x.tipo_id, inicio: v.inicio, duracao_min: x.minutos, encaixe: false, nota: null, espera_id: x.espera?.id ?? null, confirmado: true });
      if (erro) return avisos.ruim(erro.message);
    }
    onpronto();
    void vagas.busca();
  }
  function outra(): void {
    pedidos.marcar = { paciente: null, vaga: { profissional_id: v.profissional_id, inicio: v.inicio } };
    onsai();
    rota.vai('/agenda');
  }
</script>

<div class="dentro">
  <p class="linha quebra"><span class="cresce apoio">Era de {v.de.nome}, {v.de.desmarcou ? 'que desmarcou' : 'que foi para outro horário'}.</span>
    {#if !v.dono}<button class="bt" onclick={() => vagas.cuida(v, 'pega')}>Eu cuido desta</button>
    {:else if minha}<button class="bt solto" onclick={() => vagas.cuida(v, 'solta')}>Passar para a equipe</button>
    {:else}<button class="bt solto" onclick={() => vagas.cuida(v, 'pega')}>Assumir de {primeiro(v.dono.nome)}</button>{/if}
  </p>
  {#if candidatos.length && prazos.length > 1}
    <div class="prazo"><span class="rotulo">Quem for chamado responde em</span><Segmento nome="Prazo da resposta" opcoes={prazos.map((p) => ({ v: String(p), t: p === 1440 ? '1 dia' : duracao(p) }))} valor={String(prazo)} onmuda={(p) => (quer = Number(p))} /></div>
  {/if}
  <ul aria-busy={!lista}>
    {#each vistos as x, i (x.id)}
      {const q = $derived(quemSao.de(x.paciente.id))}
      {const c = $derived(chamado(x))}
      {const passou = $derived(c && !c.resposta && Date.parse(c.responder_ate) <= sessao.agora)}
      {const fone = $derived(q?.telefone?.replace(/[^\d+]/g, ''))}
      <li class="sobe" style:--i={i}>
        <div class="cresce">
          <b><Pessoa id={x.paciente.id} nome={x.paciente.nome} /></b>
          <small>{x.porque}. {agenda.nomeTipo(x.tipo_id)}.</small>
          {#if x.pede}<small>Pediu: {x.pede[0]!.toLowerCase()}{x.pede.slice(1)}</small>{/if}
          {#if c}
            <small class={['vez', { passou }]}>{c.quem ? primeiro(c.quem) : 'A equipe'} {c.por === 'ligacao' ? 'ligou' : 'chamou'} às {horaDe(c.chamado_em, sessao.fuso)}. {passou ? 'O prazo passou, já dá para chamar outra pessoa.' : `Responde até ${horaDe(c.responder_ate, sessao.fuso)}.`}</small>
            {#if !passou}<i class="fio" style:--v={parte(c)} aria-hidden="true"></i>{/if}
          {/if}
        </div>
        <div class="faz">
          {#if c}
            <button class="bt solto" disabled={indo !== ''} onclick={() => com(x, () => vagas.responde(c, 'recusou'))}>Não quer</button>
            <button class="bt tinta" disabled={indo !== ''} onclick={() => com(x, () => fica(x))}>Aceitou</button>
          {:else}
            {#if fone}<a class="bt" href="tel:{fone}" onclick={() => chama(x, 'ligacao')}>Ligar</a>{/if}
            {#if fone && q?.aceita_mensagem}<a class="bt" href={zap(fone, texto(x))} target="_blank" rel="noopener noreferrer" onclick={() => chama(x, 'mensagem')}>Chamar</a>{/if}
            {#if q && !fone}<button class="bt" disabled={indo !== ''} onclick={() => com(x, () => fica(x))}>Aceitou</button>{/if}
          {/if}
          {#if q && !q.aceita_mensagem}<small>Não quer mensagem</small>{/if}
        </div>
      </li>
    {:else}<li class="apoio">{lista ? (recusaram.length ? 'Quem cabia já disse que não.' : 'Ninguém da espera nem dos próximos dias cabe aqui.') : 'Vendo quem cabe'}</li>{/each}
  </ul>
  {#if candidatos.length > vistos.length}<button class="bt solto todo" onclick={() => (tudo = true)}>Mais {plural(candidatos.length - vistos.length, `${pal.pessoa} que cabe`, `${pal.pessoas} que cabem`)}</button>{/if}
  {#if recusaram.length}<p class="miudo">{recusaram.map((c) => primeiro(c.paciente.nome)).join(', ')} {recusaram.length === 1 ? 'não quis' : 'não quiseram'}.</p>{/if}
  <div class="linha quebra pe">
    <button class="bt" onclick={outra}>Marcar {pal.outra}</button>
    <button class="bt solto" onclick={() => void vagas.fecha(v, `Vaga das ${horaDe(v.inicio, sessao.fuso)} fechada. O horário continua livre.`).then(onpronto)}>Deixar livre</button>
    {#if vivo}<small class="miudo">Alguém ainda está para responder.</small>{/if}
  </div>
</div>

<style>
  .dentro {
    display: grid;
    gap: 10px;
    padding: 0 4px 16px;
    animation: sobe 260ms var(--curva);
  }
  .prazo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 12px;
  }
  ul {
    border-top: 1px solid var(--linha);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 12px 0;
    border-bottom: 1px solid var(--linha);
  }
  li > .cresce {
    flex: 1 1 220px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .vez {
    color: var(--tinta);
    font-weight: 500;
  }
  .passou {
    color: var(--atencao);
  }
  .fio {
    display: block;
    height: 3px;
    margin-top: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--ambar) calc(var(--v) * 100%), var(--linha) 0);
  }
  .faz {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .bt {
    padding-inline: 13px;
    font-size: 13px;
  }
  @media (max-width: 760px) {
    .faz {
      flex-basis: 100%;
    }
    .faz .bt {
      flex: 1;
    }
  }
</style>
