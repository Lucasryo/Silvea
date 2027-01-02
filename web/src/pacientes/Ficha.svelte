<script lang="ts">
  import { enviados } from './enviados.svelte';
  import { onMount, untrack } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { pasta } from '../agenda/pasta';
  import { naoConheco, registraAlergia, semAlergia, soCuida } from '../atendimento/alergia';
  import { comeca } from '../atendimento/comeca.svelte';
  import { le, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { avisos } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaFalado, horaDe, idadeDe, partes } from '../nucleo/tempo';
  import { lista, primeiro } from '../nucleo/texto';
  import type { Compromisso, Paciente } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import { faz, telefone } from './diz';
  import { comeco } from '../primeiro/chegada.svelte';
  import { falaDeConvenio } from '../primeiro/enxuto';
  import { DA_ABA, proximoHorario, type Aba, type Evento } from './historia';
  import { historiaDe } from './historia.svelte';
  import { pacientes } from './lista.svelte';
  import Rio from './Rio.svelte';
  import Solta from './Solta.svelte';
  import Tarefas from './Tarefas.svelte';

  /**
   * A pessoa inteira numa página: quem ela é fica preso no alto, e embaixo corre a história dela.
   * O prontuário vem fechado: abrir é um gesto, porque fica no histórico com nome e hora.
   */
  const { paciente: p, onmudou, onhorario }: { paciente: Paciente; onmudou: (p: Paciente) => void; onhorario: (c: Compromisso, de: Origem) => void } = $props();
  const nome = $derived(p.nome_social ?? p.nome);
  const eu = $derived({ id: p.id, nome });
  // svelte-ignore state_referenced_locally
  const h = historiaDe(p.id);
  const daArea = sessao.tem('vacinas') || sessao.areas.some((a) => a !== 'medica');
  const lePront = $derived(sessao.pode('VerProntuario'));
  const edita = $derived(sessao.pode('EditarPaciente'));
  /** Quem morreu não tem próximo horário nem consulta: a ficha é só para ler. */
  const morreu = $derived(Boolean(p.falecido_em));
  const atende = $derived(!morreu && sessao.pode('EditarProntuario') && Boolean(sessao.eu?.usuario.profissional_id));
  /** Quem recebe ou cuida do dinheiro vê o que foi pago e dá o recibo daqui. */
  const recebe = $derived(sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro') || sessao.pode('VerFinanceiro'));
  const fala = $derived(falaDeConvenio(comeco.recebe, Boolean(sessao.eu?.convenios), p.convenio));
  const vencido = $derived(Boolean(p.convenio_validade && p.convenio_validade < sessao.hoje));
  const hoje = $derived(agenda.doDia(sessao.hoje).find((c) => c.paciente.id === p.id && (c.situacao === 'chegou' || c.situacao === 'atendimento')));
  const proximo = $derived(proximoHorario(h.eventos, sessao.agora));
  const grave = $derived(h.alergias.some((a) => a.gravidade === 'grave'));
  /** O último de cada, para quem só quer saber como a pessoa está sem ler a história toda. */
  const ultimos = $derived(
    h.aberto
      ? ([
          [pal.Ato, h.eventos.find((e) => e.tipo === 'consulta' && e.texto && e.dia < sessao.hoje)],
          ['Receita', h.eventos.find((e) => e.tipo === 'receita' && !e.cuidado && !e.etiqueta)],
          ['Prescrição', h.eventos.find((e) => e.cuidado && !e.etiqueta)],
          ['Exame alterado', h.eventos.find((e) => e.tipo === 'exame' && e.etiqueta)],
        ] as [string, Evento | undefined][]).filter((x): x is [string, Evento] => Boolean(x[1]))
      : [],
  );
  const FALTA = { telefone: 'telefone', nascimento: 'nascimento', cpf: 'CPF', email: 'e-mail' } as const;
  const faltam = $derived((Object.keys(FALTA) as (keyof typeof FALTA)[]).filter((k) => !p[k]));

  // Abas: só as que esta pessoa pode ver, com o tanto que há dentro.
  const conta = (a: keyof typeof DA_ABA): number => h.eventos.filter((e) => DA_ABA[a].includes(e.tipo)).length;
  const abas = $derived.by(() => {
    const l: { v: Aba; t: string; n?: number | undefined }[] = [{ v: '', t: 'Tudo' }];
    const poe = (v: keyof typeof DA_ABA, t: string, sempre: boolean): void => {
      const n = conta(v);
      if (sempre || n) l.push({ v, t, n: n || undefined });
    };
    poe('consultas', pal.ato === 'sessão' ? 'Sessões' : 'Consultas', true);
    poe('receitas', sessao.sistema.cuidado ? 'Prescrições' : 'Receitas', lePront && Boolean(sessao.sistema.receita || sessao.sistema.cuidado));
    poe('exames', 'Exames', lePront);
    if (lePront && sessao.tem('imagens')) l.push({ v: 'imagens', t: 'Imagens' });
    poe('documentos', 'Documentos', true);
    poe('dinheiro', 'Dinheiro', sessao.pode('VenderPacote') || recebe);
    poe('mensagens', 'Mensagens', false);
    l.push({ v: 'cadastro', t: 'Cadastro' });
    return l;
  });
  const aba = $derived<Aba>(abas.find((a) => a.v === rota.parametros.get('aba'))?.v ?? '');
  function vaiAba(a: Aba): void {
    completa = null;
    rota.vai(`/pacientes/${p.id}${a ? `?aba=${a}` : ''}`, true);
  }
  let completa = $state<string | null>(null);
  const VAZIO: Record<Aba, string> = $derived({
    '': `Ainda não há nada aqui. O primeiro horário de ${primeiro(nome)} começa a história.`,
    consultas: `Nenhuma ${pal.ato} até hoje.`,
    receitas: `Nenhuma ${sessao.sistema.cuidado ? 'prescrição' : 'receita'} até hoje.`,
    exames: 'Nenhum resultado digitado. Arraste o laudo para a ficha ou digite o resultado.',
    imagens: '',
    documentos: 'Nenhum papel até hoje. Arraste um arquivo para cá.',
    dinheiro: `Nenhum orçamento ${recebe ? '' : 'ou pagamento '}de ${primeiro(nome)}.`,
    mensagens: 'Nenhuma mensagem.',
    cadastro: '',
  });
  /** O que ainda está trancado nesta aba. */
  const falta = $derived(lePront && !h.aberto && !['dinheiro', 'mensagens', 'cadastro'].includes(aba));

  let vez = $state(0);
  const chegou = (): void => {
    vez++;
    void h.refaz();
  };
  onMount(() => aoVivo.ouve('mudou', (d) => {
    const m = d as Mudou;
    if ((m.tipo === 'anexo' || m.tipo === 'exame') && m.id === p.id) chegou();
  }));
  onMount(() => {
    void h.fora();
    if (sessao.pode('VerProntuario') && !h.aberto) void h.mostraAlergias();
  });
  $effect(() => {
    void [...agenda.comps.values()].length;
    const x = p;
    untrack(() => h.daAgenda(x));
  });
  let erro = $state('');
  async function abre(): Promise<void> {
    erro = '';
    await h.abre().catch((e: unknown) => (erro = recado(e)));
  }

  let indo = $state(false);
  async function atendeAgora(de: Origem): Promise<void> {
    indo = true;
    await comeca.abre({ paciente_id: p.id }, de);
    indo = false;
  }
  /** A consulta aberta agora é minha: o botão volta para ela. A do colega não é minha para voltar. */
  const minhaAgora = $derived(hoje?.situacao === 'atendimento' && hoje.profissional_id === sessao.eu?.usuario.profissional_id);
  const sinais = soCuida() && sessao.tem('modelos_especialidade');
  const marca = (): void => {
    pedidos.marcar = { paciente: eu };
    rota.vai('/agenda');
  };

  type Aberto = { q: 'mais' | 'alergia' | 'sinais'; de: Origem } | { q: 'consulta' | 'arquivo'; i: number; de: Origem } | { q: 'mensagem' | 'pago'; e: Evento; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (): void => void (pop = null);
  const consultas = $derived(h.passos.filter((x) => x.tipo === 'atendimento' || x.tipo === 'trazido'));
  const fixo = (e: Evento): boolean => (e.tipo === 'receita' && !(sessao.pode('Prescrever') && (e.cuidado ? sessao.sistema.cuidado : sessao.sistema.receita))) || (e.tipo === 'dinheiro' && !sessao.pode('VerFinanceiro'));
  async function toca(e: Evento, de: Origem): Promise<void> {
    if (e.tipo === 'consulta') pop = { q: 'consulta', i: consultas.findIndex((c) => c.id === e.id), de };
    else if (e.tipo === 'receita') rota.vai(`/${e.cuidado ? 'prescricao' : 'receita'}/${e.id}`);
    else if (e.tipo === 'infusao') rota.vai(`/infusao/${e.id}`);
    else if (e.tipo === 'documento') rota.vai(`/documentos/${e.id}`);
    else if (e.tipo === 'orcamento') rota.vai(`/orcamentos/${e.id}`);
    else if (e.tipo === 'dinheiro') {
      if (e.etiqueta || !e.valor || e.valor < 0) rota.vai(`/caixa?mes=${e.dia.slice(0, 7)}&dia=${e.dia}`);
      else pop = { q: 'pago', e, de };
    }
    else if (e.tipo === 'exame') vaiAba('exames');
    else if (e.tipo === 'arquivo') pop = { q: 'arquivo', i: h.arquivos.findIndex((a) => a.id === e.id), de };
    else if (e.tipo === 'mensagem') pop = { q: 'mensagem', e, de };
    else {
      const c = agenda.comps.get(e.id) ?? (await le<Compromisso>(`/agenda/compromissos/${e.id}`).catch((x: unknown) => void avisos.ruim(recado(x))));
      if (c) onhorario(c, de);
    }
  }
  const antes = $derived(pacientes.vizinho(p.id, -1));
  const depois = $derived(pacientes.vizinho(p.id, 1));
  const vaiPara = (id: string | null): void => void (id && rota.vai(`/pacientes/${id}${aba ? `?aba=${aba}` : ''}`, true));
  function tecla(e: KeyboardEvent): void {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || document.querySelector('dialog[open]') || (e.target as Element).matches?.('input, textarea, select, [contenteditable]')) return;
    if (e.key === 'j' || e.key === 'k') vaiPara(e.key === 'j' ? depois : antes);
    else if (e.key === 'Escape') rota.vai('/pacientes');
  }
</script>

<svelte:window onkeydown={tecla} />
<div class="preso sem-papel">
  <div class="quem">
    <a class="bt solto so" href="/pacientes" aria-label="Voltar para a lista" {@attach liga}><Icone nome="esq" /></a>
    <Rosto {nome} t={40} vivo={Boolean(hoje)} />
    <div class="nome">
      <h1 class="corta">{nome}</h1>
      <p class="corta">{[p.nome_social && `registro: ${p.nome}`, idadeDe(p, sessao.hoje), fala && (p.convenio ?? 'Particular')].filter(Boolean).join(', ')}{#if p.telefone}<span class="fone">{telefone(p.telefone)}</span>{/if}</p>
    </div>
    <div class="avisos">
      {#if h.leuAlergias === 'falhou'}<button class="etiqueta atencao dedo" onclick={h.mostraAlergias}>Não deu para ver as alergias. Tentar de novo</button>
      {:else if h.leuAlergias}<button class={['etiqueta dedo', { critico: grave, atencao: (h.alergias.length || h.escritas.length) && !grave }]} onclick={(e) => (pop = { q: 'alergia', de: origemDe(e) })}>{#if h.alergias.length}<Icone nome="alerta" />Alergia a {lista(h.alergias.map((a) => a.substancia.toLowerCase()))}{h.alergias.some((a) => a.trazida && !a.conferida) ? ', confira' : ''}{:else}{semAlergia(h.perguntada, h.escritas.length > 0, h.negada)}{/if}{h.alergias.length && h.escritas.length ? '. Há outra escrita e fora da ficha' : ''}</button>{#if pal.receita && naoConheco(h.alergias)}<span class="etiqueta atencao">{naoConheco(h.alergias)}</span>{/if}{/if}
      {#if vencido}<button class="etiqueta critico dedo" onclick={() => { vaiAba('cadastro'); completa = 'convenio'; }}>Convênio venceu em {diaCheio(p.convenio_validade!)}</button>{/if}
    </div>
    <div class="acoes">
      {#if p.telefone}<a class="bt so liga" href="tel:{p.telefone.replace(/\D/g, '')}" aria-label="Ligar para {primeiro(nome)}"><Icone nome="telefone" /></a>{/if}
      {#if antes || depois}<span class="passa"><button class="bt solto so" aria-label="{pal.bicho ? 'Animal' : 'Pessoa'} anterior da lista" title="Anterior (K)" disabled={!antes} onclick={() => vaiPara(antes)}><Icone nome="cima" /></button><button class="bt solto so" aria-label="{pal.bicho ? 'Próximo animal' : 'Próxima pessoa'} da lista" title="Próxima (J)" disabled={!depois} onclick={() => vaiPara(depois)}><Icone nome="baixo" /></button></span>{/if}
      {#if sinais && !morreu}<button class="bt" onclick={(e) => (pop = { q: 'sinais', de: origemDe(e) })}>Sinais e peso</button>{/if}
      {#if edita || lePront}<Solta id={p.id} {nome} onpronto={chegou} />{/if}
      <button class="bt so" aria-label="Mais ações" onclick={(e) => (pop = { q: 'mais', de: origemDe(e) })}><Icone nome="tres" /></button>
      {#if sessao.pode('EditarAgenda') && !morreu}<button class={['bt', { tinta: !atende }]} onclick={marca}>Marcar</button>{/if}
      {#if atende}<button class="bt tinta" disabled={indo} onclick={(e) => atendeAgora(origemDe(e))}>{minhaAgora ? `Voltar à ${pal.ato}` : 'Atender'}</button>{/if}
    </div>
  </div>
  <div class="abas-daqui"><Abas nome="Partes da ficha" opcoes={abas} valor={aba} onmuda={vaiAba} /></div>
</div>

<div class={['corpo', { so: aba === 'cadastro' }]}>
  {#if p.junto_de}<p class="junta"><span class="cresce">Esta ficha foi juntada à de {p.junto_de.nome}. O que era dela está lá.</span><a class="bt" href="/pacientes/{p.junto_de.id}" {@attach liga}>Abrir a que vale</a></p>{/if}
  {#if aba === 'cadastro'}{#await import('./DoCadastro.svelte') then { default: DoCadastro }}<DoCadastro {p} {nome} {completa} {onmudou} />{/await}
  {:else}
    <div class="meio">
      {#if falta}
        <div class="tranca sobe">
          
          <p class="cresce"><b>O prontuário está fechado.</b> Abrir fica registrado com o seu nome e a hora.</p>
          <button class="bt" disabled={h.abrindo} onclick={abre}>{h.abrindo ? 'Abrindo' : 'Abrir o prontuário'}</button>
        </div>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {/if}
      {#if h.aberto && !aba && daArea}{#key p.id}{#await import('../areas/atendimento/Faixa.svelte') then { default: Faixa }}<Faixa paciente={p.id} {nome} atendimento={null} minha={atende} />{/await}{/key}{/if}
      {#if enviados.de(p.id).length}{#await import('./AgoraHaPouco.svelte') then { default: AgoraHaPouco }}<AgoraHaPouco paciente={p.id} onmudou={chegou} />{/await}{/if}
      {#if aba === 'exames' && h.aberto}{#await import('./Exames.svelte') then { default: Exames }}<div class="cartao mesa"><Exames id={p.id} {vez} onmudou={chegou} /></div>{/await}{/if}
      {#if aba === 'imagens'}{#if h.aberto}{#await import('../imagens/NaConsulta.svelte') then { default: Imagens }}<div class="cartao mesa">{#key p.id}<Imagens paciente={p.id} {nome} />{/key}</div>{/await}{/if}
      {:else if aba === 'dinheiro' && recebe}{#await import('../recibos/DaPessoa.svelte') then { default: DaPessoa }}<DaPessoa id={p.id} {nome} />{/await}{/if}
      {#if aba === 'documentos'}{#await import('./Arquivos.svelte') then { default: Arquivos }}<Arquivos id={p.id} {nome} {vez} onmudou={chegou} />{/await}{/if}
      {#if aba !== 'imagens' && !(falta && (aba === 'receitas' || aba === 'exames'))}<Rio {h} {nome} so={aba ? DA_ABA[aba] : null} vazio={falta ? (aba ? 'Abra o prontuário para ver o que há aqui.' : 'Nada fora do prontuário.') : VAZIO[aba]} {fixo} onabre={toca} />{/if}
    </div>
    <aside aria-label="Resumo de {primeiro(nome)}">
      {#if pal.bicho}{#key p.id}{#await import('../areas/animal/Cartao.svelte') then { default: Cartao }}<Cartao paciente={p.id} {nome} onobito={() => void le<Paciente>(`/pacientes/${p.id}`).then(onmudou, () => {})} />{/await}{/key}{/if}
      <section>
        <h2>{hoje ? 'Agora' : 'Próximo horário'}</h2>
        {#if hoje}
          <button class="item agora" onclick={(e) => onhorario(hoje!, origemDe(e))}><b>{hoje.situacao === 'atendimento' ? `Em ${pal.ato} desde ${horaDe(hoje.comecou_em ?? hoje.inicio, sessao.fuso)}` : `${pal.Espera} desde ${horaDe(hoje.chegou_em ?? hoje.inicio, sessao.fuso)}`}</b><small>{agenda.nomeTipo(hoje.tipo_id) || 'Horário'} das {horaDe(hoje.inicio, sessao.fuso)} com {agenda.prof(hoje.profissional_id)?.curto ?? 'a equipe'}</small></button>
        {:else if proximo}
          <button class="item" style:--p={pasta(proximo.prof)} onclick={(e) => toca(proximo!, origemDe(e))}><b>{alta(diaFalado(partes(proximo.quando, sessao.fuso).dia, sessao.hoje))}, {horaDe(proximo.quando, sessao.fuso)}</b><small>{proximo.titulo}{proximo.prof ? ` com ${agenda.prof(proximo.prof)?.curto ?? ''}` : ''}</small></button>
        {:else}<p class="apoio">Nada marcado daqui para a frente.</p>{/if}
      </section>
      {#if aba !== 'dinheiro' && (sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro'))}{#await import('./Deve.svelte') then { default: Deve }}<Deve id={p.id} {nome} />{/await}{/if}
      <Tarefas id={p.id} />
      {#if ultimos.length}
        <section class="sobe">
          <h2>Da última vez</h2>
          {#each ultimos as [t, e] (t)}<button class="item" style:--p={pasta(e.prof)} disabled={fixo(e)} onclick={(x) => toca(e, origemDe(x))}><small>{t}, {faz(e.dia, sessao.hoje)}</small><span class="duas">{e.texto}</span></button>{/each}
        </section>
      {/if}
      <section class="contato">
        <h2>Contato</h2>
        {#if p.telefone}<a class="dado" href="tel:{p.telefone.replace(/\D/g, '')}"><span>Telefone</span>{telefone(p.telefone)}</a>{/if}
        {#if p.email}<a class="dado" href="mailto:{p.email}"><span>E-mail</span><i class="corta">{p.email}</i></a>{/if}
        {#if fala}<p class="dado"><span>Convênio</span><i class="corta">{p.convenio ?? 'Particular'}</i></p>{/if}
        {#if edita && p.convenio && p.convenio_id === null}<p class="faltam">O convênio está só escrito. <button class="trecho" onclick={() => { vaiAba('cadastro'); completa = 'convenio'; }}>Escolher na lista</button></p>{/if}
        {#if p.nascimento}<p class="dado"><span>Nascimento</span>{diaCheio(p.nascimento)}</p>{/if}
        {#if edita && faltam.length}<p class="faltam">Falta {lista(faltam.map((k) => FALTA[k]))}. <button class="trecho" onclick={() => { const k = faltam[0]!; vaiAba('cadastro'); completa = k; }}>Completar</button></p>{/if}
      </section>
    </aside>
  {/if}
</div>

{#if pop?.q === 'mais'}{const de = $derived(pop.de)}{#await import('./Mais.svelte') then { default: Mais }}<Mais {p} {nome} {de} onfecha={some} {onmudou} />{/await}
{:else if pop?.q === 'alergia'}{#await import('../atendimento/PopAlergia.svelte') then { default: PopAlergia }}<PopAlergia paciente={p.id} nome={p.nome_social ?? p.nome} escritas={h.escritas} negada={h.negada} alergias={h.alergias} perguntada={h.perguntada} de={pop!.de} leitura={!registraAlergia()} onfecha={some} onmuda={h.buscaAlergias} />{/await}
{:else if pop?.q === 'sinais'}{const de = $derived(pop.de)}{#await import('../areas/ficha/PopFicha.svelte') then { default: PopFicha }}<PopFicha paciente={p.id} {nome} leitura {de} onfecha={some} />{/await}
{:else if pop?.q === 'consulta'}{const x = $derived(pop)}{#await import('../atendimento/PopUltima.svelte') then { default: PopUltima }}<PopUltima {nome} passos={consultas.slice(x.i)} de={x.de} leitura onfecha={some} onpuxa={() => {}} onmarcas={() => {}} />{/await}
{:else if pop?.q === 'arquivo'}{const x = $derived(pop)}{#await import('./PopArquivo.svelte') then { default: PopArquivo }}<PopArquivo paciente={p.id} itens={h.arquivos} i={x.i} de={x.de} onfecha={some} onmudou={chegou} />{/await}
{:else if pop?.q === 'pago'}{const x = $derived(pop)}{#await import('../recibos/PopPago.svelte') then { default: PopPago }}<PopPago p={{ id: x.e.id, valor: x.e.valor ?? 0, dia: x.e.dia, paciente: eu }} titulo={x.e.titulo} caixa de={x.de} onfecha={some} />{/await}
{:else if pop?.q === 'mensagem'}{const x = $derived(pop)}{#await import('../pecas/Pop.svelte') then { default: Pop }}<Pop titulo={x.e.titulo} sub="{diaCheio(x.e.dia)}, {horaDe(x.e.quando, sessao.fuso)}" de={x.de} largura={400} onfecha={some}>{#snippet children()}<p class="carta-dela">{x.e.texto}</p>{/snippet}</Pop>{/await}{/if}

<style>
  /* Quem é a pessoa nunca sai da vista: a faixa prende logo abaixo do cabeçalho. */
  .preso {
    position: sticky;
    top: 60px;
    z-index: 5;
    border-bottom: 1px solid var(--linha);
    background: var(--papel);
  }
  .quem {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 64px;
    padding: 8px 24px 2px 14px;
  }
  .nome {
    min-width: 0;
    flex: 0 1 auto;
  }
  h1 {
    font-size: 17px;
  }
  .nome p {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .fone {
    margin-left: 12px;
  }
  .avisos {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 6px;
    min-width: 0;
  }
  /* Alergia cortada parece lista completa: o aviso quebra a linha e nunca some. */
  .avisos .etiqueta {
    min-width: 0;
    text-align: left;
    white-space: normal;
  }
  .acoes {
    display: flex;
    gap: 8px;
  }
  .passa {
    display: flex;
    margin-right: 2px;
  }
  .liga {
    display: none;
  }
  .abas-daqui {
    padding: 0 24px;
    margin-bottom: -1px;
  }
  .abas-daqui :global(.abas) {
    margin-left: -11px;
  }
  .corpo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 272px;
    gap: 20px 36px;
    align-items: start;
    max-width: 1240px;
    padding: 20px 24px 60px;
  }
  .so {
    grid-template-columns: minmax(0, 1fr);
  }
  .meio {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 18px;
  }
  .mesa {
    padding: 8px 18px;
  }
  .tranca,
  .junta {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 50px;
    padding: 7px 8px 7px 16px;
    border-radius: var(--r-g);
    background: var(--bandeja);
    color: var(--tinta-2);
  }
  .tranca b {
    color: var(--tinta);
    font-weight: 600;
  }
  .junta {
    grid-column: 1 / -1;
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  aside {
    position: sticky;
    top: 186px;
    display: grid;
    gap: 22px;
  }
  aside h2 {
    margin-bottom: 8px;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 550;
    letter-spacing: 0;
  }
  .item {
    position: relative;
    display: block;
    width: calc(100% + 12px);
    margin-left: -12px;
    padding: 6px 8px 6px 12px;
    border-radius: var(--r);
    text-align: left;
  }
  .item:hover {
    background: var(--nevoa);
  }
  .item::before {
    content: '';
    position: absolute;
    inset: 8px auto 8px 0;
    width: 3px;
    border-radius: 2px;
    background: var(--p);
  }
  .agora::before {
    background: var(--ambar);
  }
  .item b,
  .item small {
    display: block;
  }
  .item b {
    font-weight: 600;
  }
  .item small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .duas {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .dado {
    display: flex;
    gap: 10px;
    min-height: 30px;
    align-items: center;
  }
  .dado span {
    width: 82px;
    flex: none;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .dado i {
    min-width: 0;
    font-style: normal;
  }
  a.dado {
    min-height: var(--alvo);
  }
  a.dado:hover {
    color: var(--link);
  }
  .faltam {
    margin-top: 6px;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.7;
  }
  .carta-dela {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--suave);
    white-space: pre-wrap;
  }
  @media (max-width: 1180px) {
    /* O telefone sai do alto antes de o aviso de alergia perder letra: ele está em Cadastro. */
    .fone {
      display: none;
    }
    .corpo {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
      order: -1;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 20px;
    }
  }
  @media (max-width: 900px) {
    .preso {
      top: 54px;
    }
    .quem {
      flex-wrap: wrap;
      gap: 6px 10px;
      padding: 8px 16px 4px 6px;
    }
    .nome {
      flex: 1;
    }
    .avisos {
      order: 3;
      flex: 1 1 100%;
      padding-left: 10px;
    }
    .avisos:empty {
      display: none;
    }
    .acoes {
      flex-wrap: wrap;
      order: 4;
      flex: 1 1 100%;
      padding-left: 10px;
    }
    .acoes > :global(.bt:not(.so)) {
      flex: 1;
    }
    .passa {
      display: none;
    }
    .liga {
      display: inline-flex;
    }
    .fone {
      display: none;
    }
    .abas-daqui {
      padding: 0 8px;
    }
    .abas-daqui :global(.abas) {
      margin-left: 0;
    }
    .corpo {
      padding: 14px 16px 40px;
    }
    .tranca {
      flex-wrap: wrap;
      padding: 10px;
    }
    .tranca p {
      flex: 1 1 70%;
    }
    .tranca .bt {
      flex: 1 1 100%;
    }
  }
  @media (max-width: 560px) {
    /* No bolso, o telefone virou botão e o resto do contato está em Cadastro. */
    .contato {
      display: none;
    }
    aside {
      grid-template-columns: minmax(0, 1fr);
      gap: 14px;
      padding-bottom: 14px;
      border-bottom: 1px solid var(--linha);
    }
  }
  @media (max-width: 360px) {
    .acoes {
      padding-left: 0;
    }
    .acoes > :global(.bt:not(.so) svg) {
      display: none;
    }
  }
</style>
