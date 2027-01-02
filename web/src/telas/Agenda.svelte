<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Agora from '../agenda/Agora.svelte';
  import Cartoes from '../agenda/Cartoes.svelte';
  import { agenda, type Lugar } from '../agenda/estado.svelte';
  import Grade from '../agenda/Grade.svelte';
  import { falaFechado, naSala, primeiroLivre } from '../agenda/grade';
  import PopCalendario from '../agenda/PopCalendario.svelte';
  import { naBarra } from '../agenda/barra';
  import Pondo from '../agenda/Pondo.svelte';
  import PopVer from '../agenda/PopVer.svelte';
  import { pega } from '../agenda/mao';
  import type { Conta } from '../agenda/Encaixe.svelte';
  import type { Rascunho } from '../agenda/PopMarcar.svelte';
  import { visao, type Coluna } from '../agenda/visao.svelte';
  import { avisos } from '../nucleo/avisos.svelte';
  import { pedidos, type FecharPedido } from '../nucleo/pedidos.svelte';
  import { enderecoDoDia } from '../agenda/endereco';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { alta, diaDaSemana, horaDe, instante, MESES, partes, SEMANA, somaDias } from '../nucleo/tempo';
  import type { Bloqueio, Compromisso, Espera, Id, Situacao } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import PopLink from '../pecas/PopLink.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  // O dia mora no endereço: atualizar a página ou mandar o link abre no mesmo dia.
  const doLink = rota.parametros.get('dia');
  untrack(() => visao.vai(doLink && /^\d{4}-\d\d-\d\d$/.test(doLink) ? doLink : visao.dia || sessao.hoje));
  $effect(() => {
    const hoje = sessao.hoje;
    untrack(() => visao.acompanha(hoje));
  });
  $effect(() => {
    if (rota.pedacos[0] !== 'agenda') return;
    const para = enderecoDoDia(visao.dia, sessao.hoje, rota.parametros.has('faz'));
    if (para) rota.vai(para, true);
  });

  const edita = $derived(sessao.pode('EditarAgenda'));
  type Aberto =
    | { q: 'comp'; id: Id; de: Origem }
    | { q: 'marcar'; r: Rascunho; de?: Origem | undefined }
    | { q: 'dia' | 'linha' | 'ver' | 'telas' | 'vaza' | 'saida'; de: Origem }
    | { q: 'fechar'; de: Origem; inicial?: FecharPedido }
    | { q: 'papel'; de?: Origem }
    | { q: 'espera'; de: Origem; cabe: { nome: string; ids: Id[]; marca: (e: Espera) => void } | null }
    | { q: 'lista'; titulo: string; sub: string; ids: Id[]; passo: [Situacao, string] | null; telefone?: boolean; de: Origem }
    | { q: 'bloqueio'; b: Bloqueio; de: Origem }
    | { q: 'encaixe'; c: Compromisso; l: Lugar; choca: Compromisso; de: Origem }
    | { q: 'celular'; c: Compromisso; de: Origem }
    | { q: 'serie'; c: Compromisso; l: Lugar; choca: Compromisso | null; de: Origem }
    | { q: 'fora'; c: Compromisso; l: Lugar; porque: string; de: Origem }
    | { q: 'sala'; c: Compromisso; l: Lugar; com: Compromisso; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  let conta = $state<Conta>({ pode: true, acima: false });
  let sombra = $state<{ chave: string; de: number; ate: number } | null>(null);
  /** Quem está sendo posto num horário novo: um compromisso que muda ou alguém da espera. */
  let pondo = $state.raw<{ nome: string; dur: number; id: Id | null; prof?: Id | null; espera?: Espera; paciente?: { id: Id; nome: string }; tipo_id?: Id | undefined } | null>(null);
  const trazido = pega();
  if (trazido && sessao.pode('EditarAgenda')) pondo = { nome: trazido.nome, dur: 30, id: null, paciente: trazido };
  const fecha = (): void => void (pop = null);
  // As janelas de todo dia vêm logo depois da grade: a agenda aparece antes, e o primeiro toque não espera.
  const abrir = () => import('../agenda/PopCompromisso.svelte');
  const marcar = () => import('../agenda/PopMarcar.svelte');
  const esperar = () => import('../agenda/PopEspera.svelte');
  onMount(() => {
    const t = setTimeout(() => void Promise.allSettled([abrir(), marcar(), esperar()]), 400);
    return () => clearTimeout(t);
  });

  function muda(id: Id): void {
    const c = agenda.comps.get(id);
    if (c) avisos.fecha();
    if (c) pondo = { nome: c.paciente.nome, dur: (Date.parse(c.fim) - Date.parse(c.inicio)) / 60_000, id };
  }
  function acha(e: Espera): void {
    avisos.fecha();
    pondo = { nome: e.paciente.nome, dur: agenda.duracaoDe(e.profissional_id ?? '', e.tipo_id), id: null, prof: e.profissional_id, espera: e, paciente: e.paciente, tipo_id: e.tipo_id };
    if (visao.modo === 'semana' && e.profissional_id) visao.prof = e.profissional_id;
  }
  function poe(col: Coluna, min: number, de: Origem): void {
    const p = pondo;
    if (!p) return;
    pondo = null;
    if (p.id) {
      const c = agenda.comps.get(p.id);
      if (c) leva(c, { inicio: instante(col.dia, min, sessao.fuso), profissional_id: col.profissional_id ?? c.profissional_id, sala_id: col.profissional_id === c.profissional_id ? c.sala_id : col.sala_id }, de);
    } else pop = { q: 'marcar', de, r: { paciente: p.paciente ?? null, profissional_id: col.profissional_id ?? p.prof ?? agenda.profissionais[0]!.id, dia: col.dia, min, tipo_id: p.tipo_id, espera_id: p.espera?.id ?? null, ...(col.profissional_id === null && { sala_id: col.sala_id }) } };
  }
  /** O motivo, se quem atende não estiver no expediente neste horário. */
  function fora(c: Compromisso, l: Lugar): string {
    const { dia, min } = partes(l.inicio, sessao.fuso);
    return agenda.fora(l.profissional_id, dia, { de: min, ate: min + (Date.parse(c.fim) - Date.parse(c.inicio)) / 60_000 });
  }
  /** Quem recebe pode não fazer o serviço: mudar de pessoa mudaria o atendimento sem ninguém dizer. */
  function naoFaz(c: Compromisso, l: Lugar): string {
    const p = agenda.prof(l.profissional_id);
    return !p || l.profissional_id === c.profissional_id || p.tipos.some((t) => t.id === c.tipo_id) ? '' : `Não faz ${agenda.nomeTipo(c.tipo_id)}. Depois de mudar, troque o serviço em Trocar.`;
  }
  const ateQuando = (c: Compromisso, l: Lugar): string => new Date(Date.parse(l.inicio) + Date.parse(c.fim) - Date.parse(c.inicio)).toISOString();
  const tomada = (c: Compromisso, l: Lugar, sala = l.sala_id): Compromisso | null => {
    // Um horário vai até 12 horas: quem está na sala começou neste dia, no de antes ou no seguinte.
    const { dia } = partes(l.inicio, sessao.fuso);
    return naSala([-1, 0, 1].flatMap((n) => agenda.doDia(somaDias(dia, n))), sala, l.inicio, ateQuando(c, l), c.id);
  };
  const salasLivres = (c: Compromisso, l: Lugar) => agenda.salas.filter((s) => s.id !== l.sala_id && !tomada(c, l, s.id));
  /** Com a sala livre, muda. Sem ela, mostra quem está lá e as que sobram. */
  function vai(c: Compromisso, l: Lugar, de: Origem): void {
    const com = tomada(c, l);
    if (com && com.profissional_id !== l.profissional_id) pop = { q: 'sala', c, l, com, de };
    else void agenda.move(c.id, l);
  }
  /** Muda direto quando cabe no expediente; fora dele, pergunta antes. */
  function leva(c: Compromisso, l: Lugar, de: Origem, so = false): void {
    if (c.serie_id && !so) return void (pop = { q: 'serie', c, l, choca: null, de });
    const porque = [naoFaz(c, l), fora(c, l)].filter(Boolean).join(' ');
    if (porque) pop = { q: 'fora', c, l, porque, de };
    else vai(c, l, de);
  }
  function vazio(col: Coluna, min: number, de: Origem): void {
    const prof = col.profissional_id ?? agenda.profissionais.find((p) => p.sala_id === col.sala_id)?.id ?? agenda.profissionais[0]?.id;
    if (prof) pop = { q: 'marcar', de, r: { paciente: null, profissional_id: prof, dia: col.dia, min, ...(col.profissional_id === null && { sala_id: col.sala_id }) } };
  }
  /** Sem horário dito, quem tem a primeira hora livre do dia aberto. A hora quem propõe é a janela, com o tempo do serviço. */
  function novo(de?: Origem, paciente: { id: Id; nome: string } | null = null, tipo_id?: Id): void {
    const dia = visao.dia < sessao.hoje ? sessao.hoje : visao.dia;
    const desde = dia === sessao.hoje ? sessao.minuto : 0;
    const op = visao.colunas.filter((c) => c.profissional_id && c.dia === dia).map((c) => ({ c, m: primeiroLivre(c.livres, 30, desde) })).filter((x) => x.m !== null).sort((a, b) => a.m! - b.m!)[0];
    const prof = op?.c.profissional_id ?? visao.profId;
    if (prof) pop = { q: 'marcar', de, r: { paciente, profissional_id: prof, dia, tipo_id, ...(!tipo_id && { aberto: visao.modo === 'semana' ? ('servico' as const) : ('tudo' as const) }) } };
  }
  function solta(c: Compromisso, l: Lugar, choca: Compromisso | null, de: Origem): void {
    if (c.inicio === l.inicio && c.profissional_id === l.profissional_id && c.sala_id === l.sala_id) return;
    if (c.serie_id) pop = { q: 'serie', c, l, choca, de };
    else if (choca) pop = { q: 'encaixe', c, l, choca, de };
    else leva(c, l, de);
  }
  // Outra tela pediu para marcar.
  $effect(() => {
    const m = pedidos.marcar;
    if (!m || !agenda.pronta || !visao.colunas.length) return;
    untrack(() => {
      pedidos.marcar = null;
      if (m.desde) visao.vai(m.desde);
      if (m.vaga) {
        const { dia, min } = partes(m.vaga.inicio, sessao.fuso);
        visao.vai(dia);
        pop = { q: 'marcar', r: { paciente: m.paciente, profissional_id: m.vaga.profissional_id, dia, min, tipo_id: m.tipo_id, espera_id: m.espera_id ?? null, repete: m.repete } };
      } else novo(undefined, m.paciente, m.tipo_id);
    });
  });
  $effect(() => {
    const f = rota.parametros.get('faz');
    if (!agenda.pronta || !f) return;
    const pode = { espera: true, linha: edita, telas: sessao.pode('MovimentarFila') }[f];
    untrack(() => { rota.colhe('faz'); if (pode) pop = f === 'espera' ? { q: 'espera', de: origemDe(null), cabe: null } : { q: f as 'linha' | 'telas', de: origemDe(null) }; });
  });
  $effect(() => {
    const f = pedidos.fechar;
    if (!f || !agenda.pronta) return;
    untrack(() => {
      pedidos.fechar = null;
      visao.vai(f.dia);
      pop = { q: 'fechar', de: origemDe(null), inicial: f };
    });
  });
  $effect(() => {
    const id = pedidos.muda;
    if (!id || !agenda.pronta) return;
    untrack(() => {
      pedidos.muda = null;
      muda(id);
    });
  });
  /** O que está na tela, no controle único do celular. */
  const vendo = $derived(visao.modo === 'semana' ? `Semana, ${agenda.prof(visao.profId)?.curto ?? ''}` : visao.por === 'sala' ? 'Dia, por sala' : visao.reparte ? 'Dia, por profissional' : 'Dia');
  const curto = $derived(visao.modo === 'semana' ? visao.titulo : `${alta(SEMANA[diaDaSemana(visao.dia)]!)}, ${Number(visao.dia.slice(8))} de ${MESES[+visao.dia.slice(5, 7) - 1]!.slice(0, 3)}`);
  const pessoas = $derived(agenda.profissionais.map((p) => ({ v: p.id, t: p.curto })));
  let largura = $state(0);
  const barra = $derived(naBarra(largura, visao.modo, pessoas.map((p) => p.t)));
</script>

<svelte:window
  onkeydown={(e) => {
    if (document.querySelector('dialog[open]')) return;
    if (e.key === 'Escape' && pondo) pondo = null;
    // A tela não cabe numa folha: quem pede para imprimir quer a agenda no papel.
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'p' && agenda.pronta) {
      e.preventDefault();
      pop = { q: 'papel' };
    }
  }}
/>

<div class="pagina" {@attach () => {
  const m = matchMedia('(max-width: 760px)');
  const f = () => (visao.estreita = m.matches);
  f();
  m.addEventListener('change', f);
  return () => m.removeEventListener('change', f);
}}>
  <header class="topo" bind:clientWidth={largura}>
    <!-- A primeira parada do Tab na tela, e a última da faixa para quem olha. -->
    {#if edita && !visao.estreita}<button class="bt tinta marca" onclick={(e) => novo(origemDe(e))}>Marcar</button>{/if}
    {#if !visao.estreita}<Segmento nome="Ver" opcoes={[{ v: 'dia', t: 'Dia' }, { v: 'semana', t: 'Semana' }]} valor={visao.modo} onmuda={(v) => { visao.modo = v; visao.coluna = 0; }} />{/if}
    <div class="linha setas">
      <button class="bt solto so" aria-label={visao.modo === 'dia' ? 'Dia anterior' : 'Semana anterior'} onclick={() => visao.anda(-1)}><Icone nome="esq" /></button>
      <h1><button class="titulo" aria-label="{visao.titulo}. Escolher outro dia" onclick={(e) => (pop = { q: 'dia', de: origemDe(e) })}>{visao.estreita ? curto : visao.titulo}<Icone nome="baixo" /></button></h1>
      <button class="bt solto so" aria-label={visao.modo === 'dia' ? 'Próximo dia' : 'Próxima semana'} onclick={() => visao.anda(1)}><Icone nome="dir" /></button>
      {#if visao.dia !== sessao.hoje && !visao.estreita}<button class="bt surge" onclick={() => visao.vai(sessao.hoje)}>Hoje</button>{/if}
    </div>
    {#if !visao.estreita}
      {#if visao.modo === 'semana'}
        {#if pessoas.length > 1 && visao.profId}{#if barra.nomes}<div class="rolagem"><Segmento nome="Profissional" opcoes={pessoas} valor={visao.profId} onmuda={(v) => (visao.prof = v)} /></div>{:else}<select class="entrada quem" aria-label="Profissional" value={visao.profId} onchange={(e) => (visao.prof = e.currentTarget.value)}>{#each pessoas as p (p.v)}<option value={p.v}>{p.t}</option>{/each}</select>{/if}{/if}
      {:else if visao.reparte}
        <Segmento nome="Colunas" opcoes={[{ v: 'prof', t: 'Profissional' }, { v: 'sala', t: 'Sala' }]} valor={visao.por} onmuda={(v) => { visao.por = v; visao.coluna = 0; }} />
      {/if}
      <span class="cresce"></span>
      <button class="bt solto so" aria-label="Mais da agenda" title="Mais" onclick={(e) => (pop = { q: 'ver', de: origemDe(e) })}><Icone nome="tres" /></button>
      <button class="bt" onclick={(e) => (pop = { q: 'espera', de: origemDe(e), cabe: null })}>Espera{#if agenda.espera.length}<b class="n">{agenda.espera.length}</b>{/if}</button>
      {#if edita}
        {#if barra.linha}<button class="bt" title="Alguém ligou? Comece pelo nome ou pelo telefone" onclick={(e) => (pop = { q: 'linha', de: origemDe(e) })}>Na linha</button>{/if}
      {/if}
    {/if}
  </header>

  {#if visao.estreita}
    <div class="linha controle">
      <button class="bt cresce" aria-label="Ver: {vendo}. Mudar" onclick={(e) => (pop = { q: 'ver', de: origemDe(e) })}><span class="cresce corta">{vendo}</span><Icone nome="baixo" /></button>
      {#if visao.dia !== sessao.hoje}<button class="bt surge" onclick={() => visao.vai(sessao.hoje)}>Hoje</button>{/if}
      <button class="bt" aria-label="Lista de espera: {agenda.espera.length}" onclick={(e) => (pop = { q: 'espera', de: origemDe(e), cabe: null })}>Espera{#if agenda.espera.length}<b class="n">{agenda.espera.length}</b>{/if}</button>
    </div>
    {#if edita && !pondo}<button class="bt tinta polegar sem-papel" onclick={(e) => novo(origemDe(e))}>Novo agendamento</button>{/if}
  {/if}

  {#if !agenda.pronta && agenda.erro}
    <Vazio titulo="A agenda não abriu" texto={agenda.erro}><button class="bt tinta" onclick={() => agenda.recarrega()}>Tentar de novo</button></Vazio>
  {:else if agenda.pronta && !agenda.profissionais.length}
    {const monta = sessao.pode('ConfigurarModulos') && sessao.pode('GerenciarUsuarios')}
    <div class="previa-aqui">{#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="agenda" titulo={pal.sozinho ? 'O seu dia aparece aqui' : 'Cada pessoa que atende vira uma coluna'} texto={monta ? pal.sozinho ? 'São dois minutos: o seu horário, o seu registro e o que você atende. A agenda se monta enquanto você responde.' : 'São dois minutos: o horário, quem atende e o que se atende. A agenda se monta enquanto você responde.' : 'Quando a gerência cadastrar quem atende, as colunas aparecem aqui.'} botao={monta ? 'Montar a agenda' : undefined} onfaz={() => rota.vai('/comecar')}>{#if monta}<button class="trecho" onclick={() => rota.vai('/importar/mudanca')}>Vim de outro sistema</button>{/if}</Previa>{/await}</div>
  {:else if agenda.pronta}
    {#if !sessao.ligado || agenda.erro}<p class="fora sobe" role="status"><Icone nome="semrede" />Sem conexão ao vivo. O que você vê pode estar atrasado.</p>{/if}
    {#if visao.estreita}<Cartoes onsaida={(de) => (pop = { q: 'saida', de })} onlista={(l) => (pop = { q: 'lista', ...l })} onburaco={(b) => (pop = { q: 'espera', de: b.de, cabe: { nome: b.nome, ids: b.ids, marca: (e) => (pop = { q: 'marcar', r: { paciente: e.paciente, profissional_id: b.prof, dia: b.dia, min: b.min, tipo_id: e.tipo_id, espera_id: e.id } }) } })} />{/if}
    {#if visao.estreita && visao.colunas.length > 1}
      <div class="rolagem fichas" role="tablist" aria-label={visao.modo === 'semana' ? 'Dia' : 'Coluna'}>
        {#each visao.colunas as c, i (c.chave)}<button role="tab" aria-selected={i === visao.coluna} onclick={() => (visao.coluna = i)}><b>{agenda.prof(visao.modo === 'dia' ? c.profissional_id : null)?.curto ?? c.nome}</b><small>{c.sub}</small></button>{/each}
      </div>
    {/if}
    {#if edita}{#await import('../primeiro/Primeiro.svelte') then { default: Primeiro }}<Primeiro />{/await}{/if}
    <div class="mesa">
    <Grade
      {pondo}
      {sombra}
      podeMover={edita}
      podeMarcar={edita}
      onabre={(c, de) => (pop = { q: 'comp', id: c.id, de })}
      onvazio={vazio}
      onbloqueio={(b, de) => (pop = { q: 'bloqueio', b, de })}
      onpoe={poe}
      onmove={solta}
    />
    {#if !visao.estreita && visao.modo === 'dia'}
      <Agora onabre={(c, de) => (pop = { q: 'comp', id: c.id, de })} onlista={(l) => (pop = { q: 'lista', ...l })} onburaco={(b) => (pop = { q: 'espera', de: b.de, cabe: { nome: b.nome, ids: b.ids, marca: (e) => (pop = { q: 'marcar', r: { paciente: e.paciente, profissional_id: b.prof, dia: b.dia, min: b.min, tipo_id: e.tipo_id, espera_id: e.id } }) } })} />
    {/if}
    </div>
  {:else}
    <div class="ossos" aria-hidden="true">{#each [0, 1, 2, 3] as i (i)}<i style:--i={i}></i>{/each}</div>
    <p class="so-leitor" role="status">Abrindo a agenda</p>
  {/if}
</div>

{#if pondo}
  <Pondo nome={pondo.nome} c={pondo.id ? agenda.comps.get(pondo.id) : undefined} ondesiste={() => (pondo = null)} onpoe={(v, de) => {
    const c = pondo?.id && agenda.comps.get(pondo.id);
    pondo = null;
    if (!c) return;
    visao.vai(partes(v.inicio, sessao.fuso).dia);
    leva(c, { inicio: v.inicio, profissional_id: v.profissional_id, sala_id: v.sala_id ?? c.sala_id }, de);
  }} />
{/if}

{#if pop?.q === 'lista' && pop.passo?.[0] === 'confirmado'}
  {const de = $derived(pop.de)}
  {#await import('../agenda/PopConfirma.svelte') then { default: PopConfirma }}<PopConfirma {de} dia={visao.dia} onfecha={fecha} onabre={(c) => (pop = { q: 'comp', id: c.id, de })} />{/await}
{:else if pop?.q === 'comp'}
  {const p = $derived(pop)}
  {#key p}{#await abrir() then { default: PopCompromisso }}<PopCompromisso id={p.id} de={p.de} onfecha={fecha} onmuda={muda} oncelular={(c) => (pop = { q: 'celular', c, de: p.de })} />{/await}{/key}
{:else if pop?.q === 'marcar'}
  {const p = $derived(pop)}
  {#key p}{#await marcar() then { default: PopMarcar }}<PopMarcar r={p.r} de={p.de} onfecha={fecha} onsombra={(s) => (sombra = s)} />{/await}{/key}
{:else if pop?.q === 'dia'}
  <PopCalendario dia={visao.dia} de={pop.de} onfecha={fecha} onescolhe={(d) => visao.vai(d)} />
{:else if pop?.q === 'ver'}
  <PopVer
    de={pop.de}
    onfecha={() => pop?.q === 'ver' && fecha()}
    acoes={[...(edita ? [{ nome: 'Quem está na linha?', faz: (de: Origem) => (pop = { q: 'linha', de }) }, { nome: 'Fechar horário', faz: (de: Origem) => (pop = { q: 'fechar', de }) }] as const : []), ...(edita || sessao.pode('VerIndicadores') ? [{ nome: 'Onde a agenda vaza', faz: (de: Origem) => (pop = { q: 'vaza', de }) }] : []), { nome: 'Imprimir a agenda', faz: (de) => (pop = { q: 'papel', de }) }, ...(sessao.pode('MovimentarFila') ? [{ nome: 'Tela da sala', faz: (de: Origem) => (pop = { q: 'telas', de }) }] : [])]}
  />
{:else if pop?.q === 'saida'}
  {const de = $derived(pop.de)}
  {#await import('../pix/PopSaida.svelte') then { default: PopSaida }}<PopSaida {de} onfecha={() => pop?.q === 'saida' && fecha()} onabre={(id, o) => (pop = { q: 'comp', id, de: o })} />{/await}
{:else if pop?.q === 'espera'}
  {const p = $derived(pop)}
  {#await esperar() then { default: PopEspera }}<PopEspera de={p.de} cabe={p.cabe} onfecha={fecha} onacha={acha} />{/await}
{:else if pop?.q === 'linha'}
  {#await import('../agenda/PopLinha.svelte') then { default: PopLinha }}<PopLinha de={pop.de} onfecha={fecha} onmarca={(x) => novo(undefined, x)} onmuda={muda} />{/await}
{:else if pop?.q === 'fechar'}
  {#await import('../agenda/PopFechar.svelte') then { default: PopFechar }}<PopFechar dia={visao.dia} de={pop.de} inicial={pop.inicial} onfecha={fecha} />{/await}
{:else if pop?.q === 'telas'}
  {const de = $derived(pop.de)}
  {#await import('../sala/PopTelas.svelte') then { default: PopTelas }}<PopTelas {de} onfecha={fecha} />{/await}
{:else if pop?.q === 'vaza'}
  {const de = $derived(pop.de)}
  {#await import('../agenda/PopVaza.svelte') then { default: PopVaza }}<PopVaza {de} onfecha={fecha} />{/await}
{:else if pop?.q === 'papel'}
  {const de = $derived(pop.de)}
  {#await import('../agenda/PopPapel.svelte') then { default: PopPapel }}<PopPapel {de} onfecha={fecha} />{/await}
{:else if pop?.q === 'lista'}
  {#await import('../agenda/PopLista.svelte') then { default: PopLista }}<PopLista {...pop} onfecha={fecha} onabre={(c) => (pop = { q: 'comp', id: c.id, de: { x: innerWidth / 2, y: 260, w: 0, h: 0 } })} />{/await}
{:else if pop?.q === 'celular'}<PopLink assunto="preconsulta" id={pop.c.id} paciente={pop.c.paciente.id} nome={pop.c.paciente.nome} de={pop.de} onfecha={fecha} />
{:else if pop?.q === 'bloqueio'}
  {const p = $derived(pop)}
  <Pop titulo={p.b.motivo} sub="{falaFechado(p.b, sessao.fuso)}, {agenda.prof(p.b.profissional_id)?.curto ?? (p.b.sala_id ? agenda.nomeSala(p.b.sala_id) : 'clínica inteira')}" de={p.de} largura={340} onfecha={fecha}>
    {#snippet children(f)}{#if edita}<button class="bt todo" data-foco onclick={() => { f(); void agenda.abreHorario(p.b.id); }}>Abrir este horário</button>{:else}<p class="apoio">Só quem cuida da agenda abre de novo.</p>{/if}{/snippet}
  </Pop>
{:else if pop?.q === 'encaixe'}
  {const p = $derived(pop)}
  <Pop titulo="Já tem alguém às {horaDe(p.choca.inicio, sessao.fuso)}" sub="{p.choca.paciente.nome}, {horaDe(p.choca.inicio, sessao.fuso)} às {horaDe(p.choca.fim, sessao.fuso)}." de={p.de} largura={360} onfecha={fecha}>
    {#snippet children(f)}
      <div class="pilha">
        {#if naoFaz(p.c, p.l)}<p class="aviso"><span><b>{agenda.prof(p.l.profissional_id)?.curto}.</b> {naoFaz(p.c, p.l)}</span></p>{/if}
        {#if fora(p.c, p.l)}<p class="aviso"><span><b>{agenda.prof(p.l.profissional_id)?.curto}, fora do expediente.</b> {fora(p.c, p.l)}</span></p>{/if}
        <p>Quer pôr {p.c.paciente.nome} como encaixe? Os dois ficam lado a lado.</p>
        {#if sessao.tem('encaixe_certo')}{const q = $derived(partes(p.l.inicio, sessao.fuso))}{#await import('../agenda/Encaixe.svelte') then { default: Encaixe }}<Encaixe prof={p.l.profissional_id} tipo={p.c.tipo_id} dur={(Date.parse(p.c.fim) - Date.parse(p.c.inicio)) / 60_000} dia={q.dia} min={q.min} sem={p.c.id} onmin={(m) => (pop = { ...p, l: { ...p.l, inicio: instante(q.dia, m, sessao.fuso) } })} onconta={(x) => (conta = x)} />{/await}{/if}
        <button class="bt tinta todo" data-foco disabled={sessao.tem('encaixe_certo') && !conta.pode} onclick={() => { f(); void agenda.move(p.c.id, { ...p.l, encaixe: true, ...(conta.acima && { acima_do_teto: true }) }); }}>Encaixar às {horaDe(p.l.inicio, sessao.fuso)}</button>
        <button class="bt todo" onclick={f}>Deixar onde estava</button>
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'serie'}
  {const p = $derived(pop)}
  {#await import('../agenda/PopSerie.svelte') then { default: PopSerie }}<PopSerie c={p.c} l={p.l} choca={p.choca} de={p.de} onfecha={fecha} onso={(c, l, choca, de) => (choca ? (pop = { q: 'encaixe', c, l, choca, de }) : leva(c, l, de, true))} />{/await}
{:else if pop?.q === 'fora'}
  {const p = $derived(pop)}
  {const nome = $derived(agenda.prof(p.l.profissional_id)?.curto ?? 'Quem atende')}
  <Pop titulo={naoFaz(p.c, p.l) ? `${nome} não faz este serviço` : 'Fora do expediente'} sub="{p.c.paciente.nome}, {agenda.onde(p.l)}." de={p.de} largura={380} onfecha={fecha}>
    {#snippet children(f)}
      <div class="pilha">
        <p class="aviso"><span><b>{nome}.</b> {p.porque}</span></p>
        <p>Confirme só se já combinou com {nome}.</p>
        <button class="bt tinta todo" onclick={() => { f(); setTimeout(() => vai(p.c, p.l, p.de), 150); }}>Mudar mesmo assim</button>
        <button class="bt todo" data-foco onclick={f}>Deixar onde estava</button>
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'sala'}
  {const p = $derived(pop)}
  {const outras = $derived(salasLivres(p.c, p.l))}
  <Pop titulo="{agenda.nomeSala(p.l.sala_id!)} está ocupada" sub="{p.com.paciente.nome} com {agenda.prof(p.com.profissional_id)?.curto ?? 'outra pessoa'}, {horaDe(p.com.inicio, sessao.fuso)} às {horaDe(p.com.fim, sessao.fuso)}." de={p.de} largura={380} onfecha={fecha}>
    {#snippet children(f)}
      <div class="pilha">
        <p>{outras.length ? `Onde ${p.c.paciente.nome} vai ficar às ${horaDe(p.l.inicio, sessao.fuso)}?` : 'Nenhuma outra sala está livre nesse horário.'}</p>
        <div class="linha quebra">
          {#each outras as s, i (s.id)}<button class="bt" data-foco={i === 0 || undefined} onclick={() => { f(); void agenda.move(p.c.id, { ...p.l, sala_id: s.id }); }}>{s.nome}</button>{/each}
          <button class="bt" onclick={() => { f(); void agenda.move(p.c.id, { ...p.l, sala_id: null }); }}>Sem sala</button>
        </div>
        <button class="bt todo" onclick={f}>Deixar onde estava</button>
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .marca {
    order: 1;
  }
  .previa-aqui {
    padding: 0 24px;
  }
  .aviso {
    display: flex;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .pagina {
    padding: 0;
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 54px;
    padding: 8px 24px;
    border-bottom: 1px solid var(--linha);
  }
  .titulo {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: var(--alvo);
    padding: 0 4px;
    border-radius: var(--r);
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.012em;
    white-space: nowrap;
  }
  .titulo:hover {
    background: var(--nevoa);
  }
  .topo .bt {
    flex: none;
    white-space: nowrap;
  }
  .quem {
    width: 152px;
    min-height: var(--alvo);
  }
  .setas {
    gap: 2px;
    margin: 0 6px;
  }
  .mesa {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .mesa :global(aside) {
    width: 288px;
  }
  .n {
    padding: 0 6px;
    border-radius: 6px;
    background: var(--bandeja);
    font-size: 12px;
    font-weight: 600;
  }
  .rolagem {
    max-width: 100%;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .fichas {
    display: flex;
    gap: 8px;
    margin: 14px -16px 10px;
    padding: 2px 16px;
  }
  .fichas button {
    flex: 1 0 auto;
    min-height: 46px;
    padding: 6px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  .fichas b,
  .fichas small {
    display: block;
    font-size: 13px;
    font-weight: 600;
  }
  .fichas small {
    font-size: 12px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  .fichas [aria-selected='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  .fora {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
    font-weight: 500;
  }
  .ossos {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 12px;
    animation: surge 300ms 400ms backwards;
  }
  .ossos i {
    height: 72px;
    border-radius: var(--r-g);
    background: var(--nevoa);
    animation: respira 1.4s calc(var(--i) * 120ms) ease-in-out infinite alternate;
  }
  @keyframes respira {
    to {
      opacity: 0.4;
    }
  }
  @media (max-width: 1180px) {
    .mesa {
      grid-template-columns: minmax(0, 1fr);
    }
    .mesa :global(aside) {
      display: none;
    }
    .topo {
      flex-wrap: wrap;
      padding-inline: 16px;
    }
  }
  @media (max-width: 760px) {
    .pagina {
      padding: 0 16px 76px;
    }
    .topo {
      padding: 6px 0;
      border: 0;
    }
    .setas {
      width: 100%;
      margin: 0;
    }
    .setas h1 {
      flex: 1;
    }
    .titulo {
      margin: 0 auto;
    }
    .controle {
      margin: 0 0 8px;
      gap: 8px;
    }
    .controle .bt {
      text-align: left;
    }
    .polegar {
      position: fixed;
      /* À direita fica a gota do Assistente. */
      right: 76px;
      bottom: calc(70px + env(safe-area-inset-bottom));
      z-index: 8;
      box-shadow: var(--sombra-alta);
      animation: sobe 320ms 300ms var(--curva) backwards;
    }
    .fichas {
      margin-block: 8px;
    }
  }
  @media (max-width: 900px) {
  }
</style>
