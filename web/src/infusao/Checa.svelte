<script lang="ts">
  import { onMount } from 'svelte';
  import { recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora, horaDe, idadeDe, instante, partes, somaDias } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import { estaEscrita, semAlergia } from '../atendimento/alergia';
  import { alergiasDe } from '../atendimento/linha';
  import type { AlergiasDele, Checagem, ItemInfusao, Perguntada } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Bolsa from './Bolsa.svelte';
  import { agoraNa, corDa, gotas, horarios, leHora, quandoFoi, valeDe, VIAS } from './conta';
  import type { Folha } from './estado.svelte';
  import PopPoltrona from './PopPoltrona.svelte';
  import Varal from './Varal.svelte';

  /** A folha à beira da poltrona: letra grande, um registro por vez, e o que foi errado fica visível. */
  const { p }: { p: Folha } = $props();
  const d = $derived(p.dados);
  const nome = $derived(d.paciente.nome_social ?? d.paciente.nome);
  const aberta = $derived(d.situacao === 'assinada' || d.situacao === 'em_curso');
  const h = $derived(horarios(d.inicio, d.itens));
  const agora = $derived(agoraNa(d, sessao.agora));
  const hm = (q: string | number): string => horaDe(q, sessao.fuso);
  let alergias = $state.raw<string[] | null>(null);
  /** O que outro texto da pessoa diz e a ficha não tem. */
  let antes = $state.raw<AlergiasDele | null>(null);
  let perguntada = $state.raw<Perguntada | null>(null);
  let pop = $state.raw<{ q: 'encerra' | 'suspende' | 'poltrona' | 'papel'; de: Origem } | null>(null);
  let motivoFim = $state('');
  /** O registro aberto. O `id` nasce com ele: tentar de novo não checa duas vezes. */
  let f = $state<{ id: string; item: string; corrige: Checagem | null; tipo: 'feito' | 'nao_feito'; hora: string; motivo: string; correcao: string } | null>(null);
  let indo = $state(false);
  let erro = $state('');
  onMount(() => {
    alergiasDe(d.paciente.id).then((x) => ([alergias, perguntada, antes] = [x.itens.map((a) => a.substancia.toLowerCase()), x.perguntada, x]), () => {});
  });
  function abre(i: ItemInfusao, tipo: 'feito' | 'nao_feito', corrige: Checagem | null = null): void {
    erro = '';
    f = { id: uuid7(), item: i.id, corrige, tipo, hora: hora(corrige ? partes(corrige.hora, sessao.fuso).min : sessao.minuto), motivo: corrige?.motivo ?? '', correcao: '' };
  }
  const min = $derived(f ? leHora(f.hora) : null);
  const quando = $derived(min === null ? null : quandoFoi(min, sessao.minuto));
  const foi = $derived(min === null || quando === 'futuro' ? null : instante(quando === 'ontem' ? somaDias(sessao.hoje, -1) : sessao.hoje, min, sessao.fuso));
  /** Dado antes de assinar: a ordem foi dita de boca, e isso fica escrito. */
  const cedo = $derived(f?.tipo === 'feito' && foi !== null && d.assinada_em !== null && Date.parse(foi) < Math.floor(Date.parse(d.assinada_em) / 60_000) * 60_000);
  const trava = $derived.by((): string => {
    if (!f) return '';
    if (f.tipo === 'feito' && min === null) return 'Escreva a hora com quatro números, como 09:56.';
    if (f.tipo === 'feito' && quando === 'futuro') return `Agora são ${hora(sessao.minuto)}. A hora não pode estar no futuro.`;
    if (cedo && f.motivo.trim().length < 3) return 'Diga por que foi dado antes da prescrição.';
    if (f.tipo === 'nao_feito' && f.motivo.trim().length < 3) return 'Escreva o motivo.';
    if (f.corrige && f.correcao.trim().length < 3) return 'Escreva o que estava errado no registro anterior.';
    return '';
  });
  async function confirma(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!f || trava || indo) return;
    indo = true;
    erro = '';
    const x = f;
    try {
      await p.checa({ id: x.id, item_id: x.item, tipo: x.tipo, ...(x.tipo === 'feito' ? { hora: foi!, ...(cedo && { motivo: x.motivo.trim() }) } : { motivo: x.motivo.trim() }), ...(x.corrige && { corrige: x.corrige.id, correcao: x.correcao.trim() }) });
      f = null;
    } catch (y) {
      erro = recado(y);
      void p.recarrega().catch(() => {});
    }
    indo = false;
  }
  const passo = (n: number): void => void (f && (f.hora = hora(Math.max(0, Math.min(1439, (min ?? sessao.minuto) + n)))));
  const MOTIVOS = ['Paciente recusou', 'Acesso perdido', 'Paciente passou mal', 'Orientação de quem prescreveu'];
  const campos = (i: ItemInfusao): [string, string][] => [['Dose', i.dose], ...(i.diluente ? [['Diluente', i.diluente] as [string, string]] : []), ...(i.volume_ml ? [['Volume', `${i.volume_ml} mL`] as [string, string]] : []), ['Via', VIAS[i.via]], ...(i.minutos && i.via === 'ev' ? [['Tempo', `${i.minutos} min`] as [string, string]] : []), ...(gotas(i) ? [['Ritmo', `${gotas(i)} gotas/min`] as [string, string]] : [])];
  const ordem = $derived([...d.itens].sort((a, b) => Number(a.se_necessario) - Number(b.se_necessario)));
</script>

<div class="pagina checa">
  <button class="bt solto volta" onclick={() => rota.vai('/infusao')}><Icone nome="esq" />Sala de infusão</button>
  <header class="linha larga quebra">
    <div><h1><Pessoa id={d.paciente.id} {nome} /></h1><p class="apoio">{[idadeDe(d.paciente, sessao.hoje), `prescrita por ${d.profissional.nome}`, d.assinada_em ? `assinada às ${hm(d.assinada_em)}` : ''].filter(Boolean).join(', ')}</p></div>
    {#if aberta && sessao.pode('ChecarInfusao')}<button class="bt" onclick={(e) => (pop = { q: 'poltrona', de: origemDe(e) })}>{d.poltrona ? `Poltrona ${d.poltrona}` : 'Escolher poltrona'}<Icone nome="baixo" /></button>
    {:else if aberta}{#if d.poltrona}<span class="etiqueta">Poltrona {d.poltrona}</span>{/if}
    {:else}<span class={['etiqueta', d.situacao === 'encerrada' ? 'feito' : 'critico']}>{d.situacao === 'encerrada' ? 'Encerrada' : 'Suspensa'} às {hm(d.encerrada_em!)}</span>{/if}
  </header>
  {#each antes?.escritas ?? [] as x (x.substancia)}<p class="alergia" role="note"><Icone nome="alerta" />{estaEscrita(x)}, e a ficha não tem</p>{/each}
  {#if alergias?.length}<p class="alergia" role="note"><Icone nome="alerta" />Alergia a {alergias.join(', ')}</p>{:else if alergias}<p class="apoio linha">{semAlergia(perguntada, Boolean(antes?.escritas?.length), antes?.negada_no_texto)}</p>{/if}
  {#if d.situacao === 'suspensa'}<p class="aviso">Suspensa: {d.suspensa_motivo}. O que já foi registrado fica como está.</p>{/if}
  {#each d.avisos.filter((a) => a.justificativa) as a (a.id)}<p class="aviso">{a.texto} Mantido porque: {a.justificativa}</p>{/each}
  {#if d.orientacao}<p class="orienta">{d.orientacao}</p>{/if}
  <Varal itens={d.itens} inicio={d.inicio} checagens={d.checagens} viva={aberta} />

  <ol>
    {#each ordem as i, n (i.id)}
      {const k = $derived(d.itens.findIndex((x) => x.id === i.id))}
      {const c = $derived(valeDe(i.id, d.checagens))}
      {const corre = $derived(aberta && agora.corre?.item.id === i.id ? agora.corre : null)}
      {const vez = $derived(aberta && agora.proxima?.item.id === i.id)}
      {const velhas = $derived(d.checagens.filter((x) => x.item_id === i.id && x.corrigida).reverse())}
      <li class={['sobe', { vez: vez && !corre }]} style:--i={n}>
        <div class="lado">
          {#if corre}<Bolsa nivel={corre.nivel} cor={corDa(i.medicamento)} w={64} corre rotulo="Bolsa com {Math.round(corre.nivel)}% do volume" /><strong>{corre.resta} min</strong><small>para acabar</small>
          {:else if c?.tipo === 'feito'}<svg class="risco" viewBox="0 0 24 24" width="40" height="40" aria-hidden="true"><path pathLength="1" d="M4 13l5 5L20 6" /></svg><strong class="feito">{hm(c.hora)}</strong><small class="feito">Feito</small>
          {:else if c}<strong class="nao">Não</strong><small class="nao">foi feito</small>
          {:else if i.se_necessario}<strong>Se precisar</strong><small>não usado</small>
          {:else}<strong>{h[k] ? hm(h[k].de) : 'Sem hora'}</strong><small class={{ atrasa: vez && agora.proxima!.atraso > 9 }}>{vez && agora.proxima!.atraso > 9 ? `${agora.proxima!.atraso} min de atraso` : 'prevista'}</small>{/if}
        </div>
        <div class="fala">
          <div class="linha larga"><h2>{i.medicamento}</h2>{#if c && aberta && p.podeChecar && !f}<button class="bt" onclick={() => abre(i, c.tipo, c)}>Corrigir</button>{/if}</div>
          {#if corre}<p class="apoio">Correndo desde {hm(corre.desde)}, termina às {hm(corre.ate)}.</p>{/if}
          <dl>{#each campos(i) as [r, v] (r)}<div><dt>{r}</dt><dd>{v}</dd></div>{/each}</dl>
          {#if i.observacao}<p>{i.observacao}</p>{/if}
          {#if c}
            {#if c.motivo}<p>{c.tipo === 'feito' ? 'Dado antes da prescrição' : 'Motivo'}: {c.motivo}</p>{/if}
            <p class="apoio">{h[k] ? `Prevista para ${hm(h[k].de)}. ` : ''}Registrado às {hm(c.registrada_em)}{c.por ? ` por ${c.por}` : ''}</p>
          {/if}
          {#each velhas as a (a.id)}<p class="velha"><s>{a.tipo === 'feito' ? `Feito às ${hm(a.hora)}` : `Não feito: ${a.motivo}`}</s> Corrigido: {d.checagens.find((x) => x.corrige === a.id)?.correcao}</p>{/each}
          {#if !c && aberta && p.podeChecar && f?.item !== i.id}
            <div class="acoes"><button class={['bt', { tinta: vez }]} onclick={() => abre(i, 'feito')}>Foi feito</button>{#if !i.se_necessario}<button class="bt" onclick={() => abre(i, 'nao_feito')}>Não foi feito</button>{/if}</div>
          {/if}
          {#if f?.item === i.id}
            <form class="registro surge" onsubmit={confirma}>
              {#if f.corrige}<div class="acoes" role="group" aria-label="O que aconteceu de verdade"><button type="button" class="bt" aria-pressed={f.tipo === 'feito'} onclick={() => (f!.tipo = 'feito')}>Foi feito</button><button type="button" class="bt" aria-pressed={f.tipo === 'nao_feito'} onclick={() => (f!.tipo = 'nao_feito')}>Não foi feito</button></div>{/if}
              {#if f.tipo === 'feito'}
                <div class="campo"><label for="hora-f">A que horas começou?</label>
                  <div class="linha horas"><button type="button" class="bt so" aria-label="Um minuto antes" onclick={() => passo(-1)}><Icone nome="menos" /></button><input id="hora-f" class="entrada" inputmode="numeric" autocomplete="off" maxlength="5" aria-invalid={min === null || quando === 'futuro' ? 'true' : undefined} bind:value={f.hora} {@attach (x) => x.select()} onfocus={(e) => e.currentTarget.select()} /><button type="button" class="bt so" aria-label="Um minuto depois" onclick={() => passo(1)}><Icone nome="mais" /></button>{#if quando === 'ontem'}<span class="etiqueta atencao">Ontem</span>{/if}</div></div>
              {:else}
                <label class="campo"><span>Por que não foi feito?</span><input class="entrada" maxlength="500" bind:value={f.motivo} {@attach (x) => x.focus()} /></label>
                <div class="linha quebra">{#each MOTIVOS as m (m)}<button type="button" class="bt" onclick={() => (f!.motivo = m)}>{m}</button>{/each}</div>
              {/if}
              {#if cedo}<label class="campo"><span>A prescrição foi assinada às {hm(d.assinada_em!)}. Por que foi dado antes?</span><input class="entrada" maxlength="500" placeholder="Ex.: ordem dita de boca na urgência" bind:value={f.motivo} /></label>{/if}
              {#if f.corrige}<label class="campo"><span>O que estava errado no registro anterior?</span><input class="entrada" maxlength="500" bind:value={f.correcao} /></label>{/if}
              {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
              <div class="acoes"><button class="bt tinta" disabled={Boolean(trava) || indo}>{indo ? 'Registrando' : f.corrige ? 'Corrigir registro' : f.tipo === 'feito' ? `Confirmar feito às ${f.hora}` : 'Confirmar que não foi feito'}</button><button type="button" class="bt" onclick={() => (f = null)}>Voltar</button></div>
              <p class="miudo" aria-live="polite">{trava || 'Fica registrado agora, no seu nome.'}</p>
            </form>
          {/if}
        </div>
      </li>
    {/each}
  </ol>

  <footer class={['cartao', { vivo: aberta && !d.faltam, fica: f }]}>
    {#if aberta}
      <div class="cresce"><b>{p.dono ? 'Quem prescreveu não checa.' : d.faltam ? `Falta registrar ${d.faltam === 1 ? '1 item' : `${d.faltam} itens`}.` : 'Tudo registrado.'}</b><small>{!p.podeChecar ? 'O registro é de outra pessoa da equipe. Aqui você acompanha.' : d.faltam ? 'A folha encerra quando não faltar nenhum.' : agora.corre ? `${agora.corre.item.medicamento} ainda corre até ${hm(agora.corre.ate)}.` : 'Confira e encerre.'}</small></div>
      {#if sessao.pode('Prescrever') && sessao.eu?.usuario.profissional_id}<button class="bt critico" onclick={(e) => { motivoFim = ''; pop = { q: 'suspende', de: origemDe(e) }; }}>Suspender</button>{/if}
      {#if p.podeChecar}<button class="bt tinta" disabled={Boolean(d.faltam) || Boolean(f)} onclick={(e) => (pop = { q: 'encerra', de: origemDe(e) })}>Encerrar a folha</button>{/if}
    {:else}<div class="cresce"><b>{d.situacao === 'encerrada' ? 'Agora falta a caneta.' : 'Folha suspensa.'}</b><small>Imprima a via, confira cada hora e assine à mão, com o registro profissional.</small></div>{/if}
    <button class={['bt', { tinta: !aberta }]} onclick={(e) => (pop = { q: 'papel', de: origemDe(e) })}>Imprimir</button>
  </footer>
</div>

{#if pop?.q === 'papel'}
  {const de = $derived(pop.de)}
  {#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Folha de infusão" sub={nome} folhas={[{ nome: 'Folha da sala', caminho: `/infusoes/${d.id}/papel?via=sala` }, ...(d.papel?.digital ? [{ nome: 'Prescrição assinada', caminho: `/infusoes/${d.id}/papel` }] : [])]} {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'poltrona'}
  <PopPoltrona atual={d.poltrona} {nome} de={pop.de} onfecha={() => (pop = null)} onescolhe={(poltrona) => p.passo('poltrona', { poltrona }, 'PUT')} />
{:else if pop?.q === 'encerra'}
  <Pop capa="assina" titulo="Encerrar a folha de {primeiro(nome)}?" sub="Depois, nada mais se registra nem se corrige aqui." de={pop.de} tipo="centro" largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <ul class="resumo">{#each d.itens as i (i.id)}{const c = $derived(valeDe(i.id, d.checagens))}<li class="linha larga"><span>{i.medicamento} {i.dose}</span><b class={c?.tipo === 'feito' ? 'feito' : c ? 'nao' : ''}>{c ? (c.tipo === 'feito' ? `Feito às ${hm(c.hora)}` : 'Não feito') : 'Não precisou'}</b></li>{/each}</ul>
        {#if agora.corre}<p class="aviso">{agora.corre.item.medicamento} ainda corre até {hm(agora.corre.ate)}. O melhor é encerrar quando a bolsa terminar.</p>{/if}
        <Pin acao="Encerrar a folha" foco onassina={async (pin) => { await p.passo('encerrar', { pin }); fecha(); festa.mostra('Folha encerrada', 'É só imprimir e assinar à mão'); }} />
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'suspende'}
  <Pop titulo="Suspender a infusão?" sub="O que já foi registrado fica. O resto não corre mais. Avise a sala também de viva voz." de={pop.de} tipo="centro" largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <label class="campo"><span>Por quê?</span><input class="entrada" maxlength="500" data-foco bind:value={motivoFim} /></label>
        <Pin acao="Suspender" pronto={motivoFim.trim().length > 2} onassina={async (pin) => { await p.passo('suspender', { pin, motivo: motivoFim.trim() }); fecha(); avisos.mostra('Infusão suspensa. A sala já foi avisada.'); }} />
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .checa {
    display: grid;
    gap: 18px;
    align-content: start;
    max-width: 1040px;
    font-size: 14px;
  }
  .checa > :global(*) {
    min-width: 0;
  }
  .volta {
    justify-self: start;
    margin: -8px 0 -8px -14px;
  }
  h1 {
    font-size: 27px;
  }
  .alergia {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px 20px;
    border-radius: var(--r-g);
    background: var(--critico-suave);
    color: var(--critico);
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .aviso {
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .orienta {
    font-size: 15px;
  }
  ol > li {
    display: grid;
    grid-template-columns: 112px minmax(0, 1fr);
    gap: 24px;
    padding: 24px 0;
    border-top: 1px solid var(--linha);
  }
  ol > li.vez {
    margin: 0 -20px;
    padding-inline: 20px;
    border: 1px solid var(--ambar);
    border-radius: var(--r-g);
  }
  .lado {
    display: grid;
    justify-items: center;
    align-content: start;
    text-align: center;
  }
  .lado strong {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.15;
    font-variant-numeric: tabular-nums;
  }
  .lado small {
    font-weight: 600;
  }
  .lado .atrasa {
    color: var(--atencao);
  }
  .feito {
    color: var(--feito) !important;
  }
  .nao {
    color: var(--critico) !important;
  }
  .risco {
    fill: none;
    stroke: var(--feito);
    stroke-width: 2.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .risco path {
    stroke-dasharray: 1;
    animation: risca 520ms var(--curva);
  }
  @keyframes risca {
    from {
      stroke-dashoffset: 1;
    }
  }
  .fala {
    display: grid;
    gap: 12px;
  }
  h2 {
    font-size: 20px;
    letter-spacing: -0.03em;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 0;
  }
  dl div {
    padding: 0 22px 0 0;
    margin-right: 16px;
    border-right: 1px solid var(--linha-forte);
  }
  dl div:last-child {
    border: 0;
  }
  dt,
  small {
    font-size: 13px;
    color: var(--tinta-2);
  }
  dd {
    font-size: 15px;
    font-weight: 600;
  }
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  .velha {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .acoes {
    display: flex;
    gap: 12px;
  }
  .acoes .bt {
    flex: 1;
    min-height: 50px;
    max-width: 380px;
    font-size: 15px;
  }
  .registro {
    display: grid;
    gap: 14px;
    padding: 18px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .registro .entrada {
    background: var(--papel);
  }
  .horas .entrada {
    width: 130px;
    min-height: 46px;
    font-size: 19px;
    font-weight: 600;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .horas .so {
    width: 56px;
    height: 56px;
    background: var(--papel);
  }
  [aria-pressed='true'] {
    border-color: var(--tinta) !important;
    box-shadow: 0 0 0 1px var(--tinta);
  }
  footer {
    position: sticky;
    bottom: calc(16px + var(--menu));
    z-index: 2;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding: 14px 16px 14px 20px;
    box-shadow: var(--sombra);
  }
  footer .bt {
    min-height: 44px;
  }
  footer .cresce {
    min-width: 220px;
  }
  /* Com um registro aberto, o rodapé sai da frente dele. */
  .fica {
    position: static;
  }
  .vivo {
    border-color: var(--ambar);
  }
  .resumo li {
    min-height: var(--alvo);
    border-bottom: 1px solid var(--linha);
  }
  @media (max-width: 760px) {
    ol > li {
      grid-template-columns: 74px minmax(0, 1fr);
      gap: 14px;
    }
    ol > li.vez {
      margin: 0 -8px;
      padding-inline: 8px;
    }
    .lado strong {
      font-size: 16px;
    }
    .acoes {
      flex-wrap: wrap;
    }
    .acoes .bt {
      flex-basis: 130px;
    }
    footer {
      position: static;
    }
  }
</style>
