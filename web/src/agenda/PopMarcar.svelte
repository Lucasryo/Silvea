<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { busca, ehErro, le } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, duracao, hora, horaDe, instante, partes } from '../nucleo/tempo';
  import type { Dia, Id, Lista, Vaga } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import { fichas } from '../pecas/fichas.svelte';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { recente } from '../pecas/recente.svelte';
  import { umTab } from '../pecas/umtab';
  import CampoHora from './CampoHora.svelte';
  import type { Conta } from './Encaixe.svelte';
  import { agenda } from './estado.svelte';
  import { quanto } from './quanto.svelte';
  import Quem from './Quem.svelte';
  import { quemSao } from './quem.svelte';
  import QuemPaga from './QuemPaga.svelte';
  import Repete, { type Serie } from './Repete.svelte';
  import Servico from './Servico.svelte';
  import { quemPrimeiro, servicoAgora } from './marcar';
  import { depoisDaPrimeira, dizPreco, ehPrimeira, paga, tipoDeSaida } from './servico';
  import { livresDe, opcoes, visao } from './visao.svelte';

  export interface Rascunho { paciente: { id: Id; nome: string } | null; profissional_id: Id; dia: Dia; /** A hora que alguém escolheu. Sem ela, a janela propõe a primeira livre. */ min?: number; tipo_id?: Id | undefined; sala_id?: Id | null | undefined; espera_id?: Id | null; repete?: boolean | undefined; /** Veio do botão de marcar, sem tocar num lugar da agenda: o serviço ninguém disse, e `tudo` é que nem quem atende. */ aberto?: 'servico' | 'tudo' | undefined; /** A clínica ainda não tem ninguém: não há quem procurar, e a janela já abre na ficha nova. */ novo?: boolean | undefined }
  interface Props { r: Rascunho; de: Origem | undefined; onfecha: () => void; onsombra: (s: { chave: string; de: number; ate: number } | null) => void }
  const { r, de, onfecha, onsombra }: Props = $props();

  // O pop-out começa do que foi tocado e depois é da pessoa.
  // svelte-ignore state_referenced_locally
  const ini = r;
  /** Um por janela: o mesmo pedido mandado duas vezes é o mesmo horário. */
  const [este, desta] = [uuid7(), uuid7()];
  let paciente = $state(ini.paciente);
  let prof = $state(ini.profissional_id);
  let dia = $state(ini.dia);
  /** A hora que a pessoa escolheu. Enquanto ela não mexe, vale a primeira livre do dia, de quem atende e do tempo do serviço. */
  let quer = $state<number | null>(ini.min ?? null);
  let horaRuim = $state(false);
  let nova = $state<string | null>(ini.novo && !ini.paciente && sessao.pode('EditarPaciente') ? '' : null);
  const tipos = $derived(agenda.prof(prof)?.tipos ?? []);
  const faz = $derived(tipos.flatMap((t) => agenda.tipos.find((x) => x.id === t.id) ?? []));
  let tipoQuer = $state<Id | undefined>(ini.tipo_id);
  const tipo = $derived(servicoAgora({ quer: tipoQuer, dele: tipos.map((t) => t.id), clinica: agenda.tipos.length, aberto: Boolean(ini.aberto), saida: tipoDeSaida(faz, quemSao.de(paciente?.id)) }));
  /** Alguém disse quem atende. Antes disso, e sem serviço, pessoa, sala e hora seriam palpite: a tela não mostra. */
  let disse = $state(ini.aberto !== 'tudo');
  const espera = $derived(!disse && !tipo);
  let faltou = $state(false);
  const semServico = $derived(tipo ? '' : tipoQuer && agenda.nomeTipo(tipoQuer) ? `${agenda.prof(prof)?.curto ?? 'Esta pessoa'} não faz ${agenda.nomeTipo(tipoQuer)}. Escolha outro serviço ou outra pessoa.` : faltou ? 'Escolha o serviço.' : '');
  const pedido = $derived(tipoQuer ?? tipo);
  const fazem = $derived(pedido ? agenda.profissionais.filter((p) => p.tipos.some((t) => t.id === pedido)) : []);
  const naoFazem = $derived(agenda.profissionais.filter((p) => !fazem.includes(p)));
  /** Quem paga: sem escolher, o da ficha. */
  let pagaQuer = $state<Id | null | undefined>();
  const ficha = $derived(quemSao.de(paciente?.id)?.convenio);
  const convenio = $derived(pagaQuer !== undefined ? pagaQuer : (ficha?.id ?? null));
  /** Convênio só escrito na ficha: não há preço para dizer, e o particular enganaria. */
  const semTabela = $derived(pagaQuer === undefined && Boolean(ficha && !ficha.id));
  $effect(() => void quanto.busca(convenio, dia));
  const precos = $derived(semTabela ? null : quanto.de(convenio, dia));
  let durQuer = $state<number | null>(null);
  const dur = $derived(durQuer ?? agenda.duracaoDe(prof, tipo));
  let sala = $state<Id | null | undefined>(ini.sala_id);
  let aparelho = $state<Id>('');
  let nota = $state('');
  /** Por vídeo ou na clínica. Sem escolher, vale o jeito do tipo. */
  let longe = $state<boolean | null>(null);
  let encaixe = $state(false);
  let erro = $state('');
  let ocupado = $state(false);
  let indo = $state(false);
  let serie = $state.raw<Serie | null>(null);
  let repete = $state<Repete>();
  let acha = $state<AchaPaciente>();
  let semQuem = $state(false);
  /** Repetir a primeira conversa: só a primeira é a primeira, e as outras são o serviço que vem depois. */
  let iguais = $state(false);
  const primeira = $derived(ehPrimeira(agenda.nomeTipo(tipo)) ? agenda.nomeTipo(tipo) : '');
  const depois = $derived(primeira ? depoisDaPrimeira(faz, tipo) : undefined);
  const segue = $derived(depois && !iguais ? { tipo: depois.id, nome: depois.nome, dur: agenda.duracaoDe(prof, depois.id), preco: dizPreco(precos, depois.id, prof) } : null);
  /** A sala fixa de quem atende, enquanto estiver em uso. */
  const fixa = $derived(agenda.prof(prof)?.sala_id ?? null);
  const salaFinal = $derived(sala !== undefined ? sala : agenda.salas.some((s) => s.id === fixa) ? fixa : null);

  $effect(() => void (agenda.leu(dia) || agenda.traz(dia)));
  const faixas = $derived(agenda.leu(dia) ? livresDe(prof, dia, salaFinal, aparelho || null, este) : null);
  /** As horas livres do dia, ou nada enquanto a semana não chega. */
  const livres = $derived(faixas && opcoes({ livres: faixas }, dur, dia < sessao.hoje ? 1440 : dia === sessao.hoje ? sessao.minuto : 0));
  const abre = $derived(Math.max(agenda.abertas(prof, dia)[0]?.de ?? 480, dia === sessao.hoje ? Math.min(1425, Math.ceil(sessao.minuto / 15) * 15) : 0));
  /** A hora que a janela propôs fica até a pessoa mudar o dia, quem atende, o serviço ou a sala: a agenda que mexe por baixo não troca o que ela está lendo. */
  const pedida = $derived([prof, dia, salaFinal, aparelho, dur].join());
  let proposta = $state.raw<{ de: string; min: number } | null>(null);
  $effect.pre(() => {
    if (!espera && livres?.length && untrack(() => proposta?.de) !== pedida) proposta = { de: pedida, min: livres[0]! };
  });
  const firme = $derived(proposta?.de === pedida ? proposta.min : null);
  const min = $derived(quer ?? firme ?? livres?.[0] ?? abre);
  /** A hora na tela estava livre e deixou de estar: a pessoa fica sabendo e decide. */
  let vista = $state.raw<{ de: string; min: number } | null>(null);
  const cabe = $derived(faixas?.some((f) => f.de <= min && min + dur <= f.ate));
  $effect.pre(() => {
    if (!espera && cabe) vista = { de: pedida, min };
  });
  const tomada = $derived(!espera && cabe === false && vista?.de === pedida && vista.min === min);
  const outraHora = $derived(tomada ? (livres?.find((m) => m > min) ?? livres?.at(-1)) : undefined);
  const CABEM_HORAS = 8;
  let todas = $state(false);
  const pilulas = $derived(todas || !livres || livres.length <= CABEM_HORAS + 1 ? (livres ?? []) : livres.slice(0, CABEM_HORAS));
  /** Dia sem hora livre: a próxima que há com esta pessoa. */
  let proxima = $state.raw<{ dia: Dia; min: number } | null>(null);
  let trocouDia = $state(false);
  let pulou = $state('');
  $effect(() => {
    proxima = null;
    if (espera || !livres || livres.length || quer !== null || firme !== null) return;
    const q = busca({ profissional_id: prof, tipo_id: tipo || undefined, duracao_min: dur, de: dia < sessao.hoje ? sessao.hoje : dia, dias: 42 });
    let vale = true;
    le<Lista<Vaga>>(`/agenda/vagas${q}`).then(({ itens }) => {
      if (!vale || !itens[0]) return;
      const p = partes(itens[0].inicio, sessao.fuso);
      proxima = p;
      // Ninguém escolheu o dia ainda: a janela já abre no que tem lugar, e diz.
      if (untrack(() => trocouDia)) return;
      pulou = `${agenda.prof(prof)?.curto ?? 'Esta pessoa'} não tem hora livre ${diaFalado(dia, sessao.hoje)}. Esta é a próxima.`;
      dia = p.dia;
    }, () => {});
    return () => (vale = false);
  });
  /** Fora do expediente não trava: a tela diz, e o botão passa a dizer que é mesmo assim. */
  const fora = $derived(agenda.leu(dia) && !espera ? agenda.fora(prof, dia, { de: min, ate: min + dur }) : '');
  /** Feriado, reunião, sala parada: o servidor recusa, até como encaixe. A janela diz antes do toque, com o motivo. */
  const fechado = $derived.by(() => {
    if (espera || serie) return undefined;
    const de = Date.parse(instante(dia, min, sessao.fuso));
    return [...agenda.bloqueios.values()].find((b) => ((!b.profissional_id && !b.sala_id) || b.profissional_id === prof || (salaFinal && b.sala_id === salaFinal)) && Date.parse(b.inicio) < de + dur * 60_000 && Date.parse(b.fim) > de);
  });
  const passou = $derived(espera ? '' : dia < sessao.hoje ? 'Este dia já passou.' : dia === sessao.hoje && min + 15 < sessao.minuto ? 'Este horário já passou.' : '');

  /** Quem já está neste lugar: o encaixe se mostra antes de alguém tentar marcar por cima. */
  const choca = $derived(serie || espera ? undefined : agenda.doDia(dia).find((c) => c.profissional_id === prof && c.situacao !== 'faltou' && c.versao > 0 && Date.parse(c.inicio) < Date.parse(instante(dia, min, sessao.fuso)) + dur * 60_000 && Date.parse(c.fim) > Date.parse(instante(dia, min, sessao.fuso))));
  /** Alguém entrou nela com a janela aberta. Fechada na agenda é outro aviso. */
  const ocupou = $derived(tomada && !fechado && !serie);
  const cheio = $derived(!ocupou && Boolean(ocupado || choca));
  const mostra = $derived(sessao.tem('encaixe_certo'));
  let conta = $state<Conta>({ pode: true, acima: false });

  /** O que a pessoa precisa ouvir ao telefone, antes de desligar. */
  void agenda.buscaCatalogo();
  const preparo = $derived(agenda.catalogo?.tipos.find((t) => t.id === tipo)?.preparo);

  const doTipo = $derived(agenda.tipos.find((t) => t.id === tipo)?.por_video ?? false);

  /**
   * Quem tocou num horário já disse o dia, a hora e com quem: isso vira uma linha, e o resto abre em Mudar. Aberto, fica
   * aberto. Quem ainda precisa escolher a hora, a repetição ou outra pessoa encontra tudo à vista.
   */
  let abriu = $state(ini.min === undefined || Boolean(ini.aberto || ini.repete));
  const outraPessoa = $derived(Boolean(!tipo && tipoQuer));
  $effect(() => {
    if (outraPessoa) abriu = true;
  });
  const curto = $derived(!abriu && !outraPessoa);
  const resumo = $derived([agenda.profissionais.length > 1 && `com ${agenda.prof(prof)?.curto ?? ''}`, agenda.temSala && agenda.nomeSala(salaFinal).replace(/^./, (l) => l.toLowerCase()), (longe ?? doTipo) && 'por vídeo', 'uma vez só', !pal.sozinho && 'sem recado'].filter(Boolean).join(', '));
  let pessoa = $state<HTMLSelectElement>();
  let grupo = $state<HTMLElement>();
  async function abreTudo(): Promise<void> {
    abriu = true;
    await tick();
    const chega = pessoa ?? grupo;
    chega?.focus({ preventScroll: true });
    chega?.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  /** O campo do paciente só recomeça quando quem trocou foi a tela. Enquanto a pessoa escreve, ele é dela. */
  let refaz = $state(0);
  const acabou = $derived(paciente ? null : recente.quem);
  let vem = $state<HTMLElement>();
  async function sugere(p: { id: Id; nome: string }): Promise<void> {
    paciente = p;
    semQuem = false;
    pagaQuer = undefined;
    erro = '';
    refaz++;
    // O botão tocado sumiu: o foco fica no paciente, sem abrir o teclado do celular.
    await tick();
    vem?.focus({ preventScroll: true });
  }

  /** A ficha nasceu e o botão dela sumiu: no computador o cursor já espera no serviço, e no celular o teclado não abre. */
  async function aoServico(): Promise<void> {
    await tick();
    ((matchMedia('(pointer: fine)').matches && document.querySelector<HTMLElement>('#marcar .acha.surge input')) || vem)?.focus({ preventScroll: true });
  }

  $effect(() => {
    onsombra(!espera && (dia === visao.dia || visao.modo === 'semana') ? { chave: visao.modo === 'semana' ? dia : visao.por === 'prof' ? prof : (salaFinal ?? ''), de: min, ate: min + dur } : null);
    return () => onsombra(null);
  });
  const comPreco = (p: { id: Id; nome: string }): string => [p.nome, pedido && dizPreco(precos, pedido, p.id)].filter(Boolean).join(', ');
  /** O serviço primeiro, a pessoa depois: vai com quem faz e tem a primeira hora livre do dia. */
  function comQuem(t: Id): Id | undefined {
    const desde = dia === sessao.hoje ? sessao.minuto : 0;
    return quemPrimeiro(agenda.profissionais.filter((p) => p.tipos.some((x) => x.id === t)).map((p) => ({ id: p.id, livre: opcoes({ livres: livresDe(p.id, dia, null) }, agenda.duracaoDe(p.id, t), desde)[0] ?? null })));
  }
  function escolhe(t: Id, p: Id | ''): void {
    const com = p || (espera ? comQuem(t) : prof);
    tipoQuer = t;
    durQuer = null;
    faltou = false;
    disse = true;
    if (com && com !== prof) {
      prof = com;
      sala = undefined;
    }
    mexe();
  }
  function mexe(): void {
    erro = '';
    ocupado = encaixe = false;
  }
  function poeHora(m: number): void {
    quer = m;
    horaRuim = false;
    mexe();
  }
  function poeDia(d: Dia, m: number | null = quer): void {
    trocouDia = true;
    pulou = '';
    dia = d;
    quer = m;
    mexe();
  }
  // Desfizeram a ficha que estava escolhida: não há mais quem marcar.
  $effect(() => passos.aoVoltar(() => {
    const x = paciente?.id;
    if (x) fichas.traz(x).catch((e: unknown) => {
      if (!ehErro(e, 'nao_encontrado')) return;
      fichas.esquece(x);
      if (paciente?.id !== x) return;
      paciente = null;
      refaz++;
    });
  }));
  function marcou(quem: Id, fecha: () => void): void {
    recente.esquece(quem);
    fecha();
  }
  async function marca(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (!paciente) {
      semQuem = true;
      return acha?.aponta();
    }
    if (!tipo) return void (faltou = true);
    if (horaRuim) return void (erro = 'Confira a hora do começo.');
    if (ocupou) return;
    const pagador = paga(pagaQuer, ficha);
    if (serie) {
      indo = true;
      const x = await agenda.marcaSerie({ id: desta, paciente, profissional_id: prof, sala_id: salaFinal, tipo_id: tipo, ...(segue && { depois_tipo_id: segue.tipo }), duracao_min: dur, nota: nota.trim() || null, espera_id: ini.espera_id ?? null, ...(aparelho && { equipamento_id: aparelho }), ...(longe !== null && (longe !== doTipo || segue) && { por_video: longe }), ...pagador }, serie.inicios, serie.fala);
      indo = false;
      if (!x) return marcou(paciente.id, fecha);
      erro = x.message;
      return repete?.confere();
    }
    indo = true;
    const era = min;
    const x = await agenda.marca({ id: este, paciente, profissional_id: prof, sala_id: salaFinal, tipo_id: tipo, inicio: instante(dia, min, sessao.fuso), duracao_min: dur, encaixe: encaixe || Boolean(choca), nota: nota.trim() || null, espera_id: ini.espera_id ?? null, ...(aparelho && { equipamento_id: aparelho }), ...(longe !== null && longe !== doTipo && { por_video: longe }), ...(cheio && conta.acima && { acima_do_teto: true }), ...pagador });
    indo = false;
    if (!x) return marcou(paciente.id, fecha);
    erro = x.message;
    ocupado = x.codigo === 'horario_ocupado' || x.codigo === 'sala_ocupada';
    // Quem chegou antes já está na agenda, e a primeira livre andou sozinha: a janela fica na hora que ela tentou, e a pessoa decide.
    if (ocupado) {
      quer ??= era;
      vista = null;
    }
  }
</script>

<Pop capa="agenda" titulo={nova !== null ? 'Ficha nova' : espera ? 'Marcar' : curto ? `Marcar ${diaFalado(dia, sessao.hoje)}, às ${hora(min)}` : `Marcar às ${hora(min)}`} sub={nova !== null ? (pal.bicho ? 'O nome do animal e o do tutor já bastam.' : 'O nome já basta para começar.') : curto ? '' : espera ? alta(diaFalado(dia, sessao.hoje)) : `${alta(diaFalado(dia, sessao.hoje))}, ${agenda.prof(prof)?.curto ?? ''}${agenda.salas.length > 1 ? `, ${agenda.nomeSala(salaFinal).toLowerCase()}` : ''}`} {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if nova !== null}
      {#await import('../pecas/NovoPaciente.svelte') then { default: NovoPaciente }}<NovoPaciente nome={nova} curto={Boolean(ini.novo) && !pal.bicho} botao={ini.novo ? 'Seguir' : 'Criar a ficha'} onpronto={(p) => { paciente = { id: p.id, nome: p.nome_social ?? p.nome }; nova = null; void aoServico(); }} />{:catch}<p class="erro" role="alert">A ficha nova não abriu. Confira a internet e tente de novo.</p>{/await}
    {:else}
      <form id="marcar" class="pilha" onsubmit={(e) => marca(e, fecha)}>
        {#key refaz}<div class="vem" data-mao bind:this={vem} tabindex="-1" role="group" aria-label={pal.Um}>
          <AchaPaciente vivo bind:this={acha} escolhido={paciente} foco={!paciente} sugerido={paciente && paciente.id === recente.quem?.id ? 'Acabou de entrar. Toque para trocar.' : ''} falta={semQuem ? 'Escolha quem vem.' : ''} onescolhe={(p) => { semQuem = false; paciente = p && { id: p.id, nome: p.nome_social ?? p.nome }; pagaQuer = undefined; erro = ''; }} onnovo={sessao.pode('EditarPaciente') ? (n) => (nova = n) : undefined} />
        </div>{/key}
        {#if acabou}{const p = $derived(acabou)}<button type="button" class="acabou" onclick={() => sugere(p)}><b>{p.nome}</b><small>Acabou de entrar. Toque para marcar.</small></button>{/if}
        {#if paciente}{#key paciente.id}<Quem id={paciente.id} para={espera ? null : { inicio: instante(dia, min, sessao.fuso), profissional_id: prof, sala_id: salaFinal }} onfoi={fecha} />{/key}{/if}
        <Servico prof={espera ? '' : prof} {tipo} {precos} aviso={semServico} onescolhe={escolhe} />
        {#if !curto && agenda.profissionais.length > 1}
          <label class="campo"><span>Com quem</span><select bind:this={pessoa} class="entrada" data-mao bind:value={() => (espera ? '' : prof), (v) => { prof = v; disse = true; }} onchange={() => { sala = undefined; durQuer = null; mexe(); }}>
            {#if espera}<option value="" disabled>Quem faz o serviço</option>{/if}
            {#if fazem.length && naoFazem.length}<optgroup label="Fazem {agenda.nomeTipo(pedido)}">{#each fazem as p (p.id)}<option value={p.id}>{comPreco(p)}</option>{/each}</optgroup><optgroup label="Outras pessoas">{#each naoFazem as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</optgroup>
            {:else}{#each agenda.profissionais as p (p.id)}<option value={p.id}>{comPreco(p)}</option>{/each}{/if}
          </select></label>
        {/if}
        {#if paciente && sessao.eu?.convenios}<QuemPaga {ficha} quer={pagaQuer} onmuda={(v) => (pagaQuer = v)} />{/if}
        {#if curto}
          <div class="resumo" data-mao>
            <p class="cresce"><b>{tipo ? `Termina às ${hora(min + dur)}` : `Começa às ${hora(min)}`}</b><span>{resumo.charAt(0).toUpperCase() + resumo.slice(1)}</span></p>
            <button type="button" class="bt link" aria-label="Mudar dia, hora{agenda.temSala ? ', sala' : ''}, repetição ou {pal.sozinho ? 'anotação' : 'recado'}" onclick={abreTudo}>Mudar</button>
          </div>
        {/if}
        {#if !curto && sessao.tem('telemedicina')}<fieldset><legend class="rotulo">Onde</legend><div class="tipos" {@attach umTab}>{#each [false, true] as q (q)}<button type="button" class={{ sim: (longe ?? doTipo) === q }} aria-pressed={(longe ?? doTipo) === q} onclick={() => (longe = q)}>{q ? 'Por vídeo' : 'Na clínica'}</button>{/each}</div></fieldset>{/if}
        {#if !curto && !espera}<div class="dois" data-mao bind:this={grupo} tabindex="-1" role="group" aria-label={agenda.temSala ? 'Dia, hora e sala' : 'Dia e hora'}>
          <div class="campo"><span>Dia</span><input class="entrada" type="date" aria-label="Dia" min={sessao.hoje} bind:value={() => dia, (v) => v && poeDia(v)} /></div>
          {#if agenda.temSala}<div class="campo"><span>Sala</span><select class="entrada" aria-label="Sala" value={salaFinal ?? ''} onchange={(e) => { sala = e.currentTarget.value || null; mexe(); }}><option value="">Sem sala</option>{#each agenda.salas as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></div>{/if}
          <CampoHora nome="Início" {min} ate={1439 - dur} onmuda={poeHora} onruim={(x) => (horaRuim = x)} />
          <div class="campo"><span>Duração</span><Passo nome="Duração" texto={duracao(dur)} onmenos={() => { durQuer = dur - 5; mexe(); }} onmais={() => { durQuer = dur + 5; mexe(); }} menos={dur > 5} mais={dur < 720} /></div>
          {#if pulou}<p class="tudo miudo" role="status">{pulou}</p>{/if}
          {#if pilulas.length}
            <div class="tudo"><p class="rotulo">Horas livres {diaFalado(dia, sessao.hoje)}</p>
              <div class="horas" role="group" aria-label="Horas livres" {@attach umTab}>
                {#each pilulas as m (m)}<button type="button" class="pilula" aria-pressed={m === min} onclick={() => poeHora(m)}>{hora(m)}</button>{/each}
                {#if pilulas.length < (livres?.length ?? 0)}<button type="button" class="pilula" onclick={() => (todas = true)}>Mais {livres!.length - pilulas.length}</button>{/if}
              </div>
            </div>
          {:else if proxima && quer === null}
            {const p = $derived(proxima)}
            <div class="tudo linha quebra"><p class="cresce apoio">Nenhuma hora livre {diaFalado(dia, sessao.hoje)} com {agenda.prof(prof)?.curto ?? 'esta pessoa'}.</p><button type="button" class="bt" onclick={() => poeDia(p.dia, null)}>Ir para {diaFalado(p.dia, sessao.hoje)} às {hora(p.min)}</button></div>
          {/if}
          {#if agenda.equipamentos.length}<div class="campo tudo"><span>Aparelho</span><select class="entrada" aria-label="Aparelho" bind:value={aparelho} onchange={mexe}><option value="">Nenhum</option>{#each agenda.equipamentos as x (x.id)}<option value={x.id}>{x.nome}</option>{/each}</select></div>{/if}
        </div>{/if}
        {#if sessao.eu?.convenios && pagaQuer === undefined && tipo}{#await import('../convenios/Aviso.svelte') then { default: AvisoConvenio }}<AvisoConvenio paciente={paciente?.id} {tipo} {dia} />{/await}{/if}
        {#if ocupou}
          <div class="cheio linha quebra surge" role="alert">
            <p class="cresce"><b>{hora(min)} acabou de ser ocupada{choca ? ` por ${choca.paciente.nome}` : ''}.</b> {outraHora === undefined ? `Não há outra hora livre ${diaFalado(dia, sessao.hoje)}.` : 'Nada foi marcado.'}</p>
            {#if outraHora !== undefined}<button type="button" class="bt" onclick={() => poeHora(outraHora)}>Usar {hora(outraHora)}</button>{/if}
            <button type="button" class="bt solto" onclick={() => { quer = min; vista = null; }}>Ficar às {hora(min)}</button>
          </div>
        {:else if cheio}
          <p class="cheio"><b>{choca ? `${choca.paciente.nome} está neste horário` : 'Este horário já está ocupado'}</b>{choca ? `, até ${horaDe(choca.fim, sessao.fuso)}` : ''}.{mostra && !conta.pode ? '' : ' Dá para entrar como encaixe.'}</p>
          {#if mostra && tipo}{#await import('./Encaixe.svelte') then { default: Encaixe }}<Encaixe {prof} {tipo} {dur} {dia} {min} onmin={poeHora} onconta={(c) => (conta = c)} />{/await}{/if}
        {/if}
        {#if fechado}<p class="cheio" role="status"><b>{fechado.motivo ? `Fechado: ${fechado.motivo}.` : 'Este horário está fechado.'}</b> Escolha outra hora, ou tire o bloqueio na agenda.</p>
        {:else if fora}<p class="cheio" role="status"><b>Fora do expediente.</b> {fora}</p>{/if}
        {#if !curto && !espera}<Repete bind:this={repete} ja={ini.repete} {prof} {tipo} sala={salaFinal} {aparelho} {dur} {dia} {min} {primeira} {segue} oniguais={depois && ((v) => (iguais = v))} onmuda={(s) => (serie = s)} />{/if}
        {#if preparo}<p class="preparo"><b>Avise antes de desligar</b>{preparo}</p>{/if}
        {#if !curto}<input class="entrada" aria-label="{pal.sozinho ? 'Anotação' : 'Recado para a equipe'}, sem dado de saúde" placeholder="{pal.sozinho ? 'Anotação' : 'Recado'}, sem dado de saúde" maxlength="500" bind:value={nota} />{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      </form>
    {/if}
  {/snippet}
  {#snippet pe()}
    {#if nova !== null}<button class="bt solto todo" onclick={() => (nova = null)}>Voltar</button>
    {:else}
      <div class="fim-marcar">
        {#if serie}
          <button class="bt tinta todo" form="marcar" data-mao-fim disabled={indo || serie.lendo || serie.presas > 0 || serie.inicios.length < 2}>{serie.presas ? (serie.presas === 1 ? 'Falta escolher uma data' : `Faltam ${serie.presas} datas`) : `Marcar ${serie.inicios.length} horários`}</button>
        {:else if fechado}
          <button class="bt tinta todo" form="marcar" disabled>Horário fechado</button>
        {:else if ocupou}
          <button class="bt tinta todo" form="marcar" disabled>Escolha a hora</button>
        {:else if cheio}
          <button type="submit" class="bt tinta todo" form="marcar" data-mao-fim disabled={indo || (mostra && !conta.pode)} onclick={() => (encaixe = true)}>{fora ? 'Encaixar mesmo assim' : `Encaixar às ${hora(min)}`}</button>
        {:else}
          <button class="bt tinta todo" form="marcar" data-mao-fim disabled={indo}>{espera ? 'Marcar' : fora || passou ? 'Marcar mesmo assim' : `Marcar às ${hora(min)}`}</button>
        {/if}
        {#if !espera && (!curto || passou)}<p class="miudo fim">{[!curto && `Termina às ${hora(min + dur)}.`, passou].filter(Boolean).join(' ')}</p>{/if}
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  .fim-marcar {
    display: grid;
    gap: 8px;
    width: 100%;
  }
  .tipos {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 6px;
  }
  .tipos button {
    flex: 1 1 auto;
    min-height: var(--alvo);
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 600;
    text-align: center;
  }
  .tipos .sim {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .dois > * {
    min-width: 0;
  }
  /* No celular estreito, o campo do dia passava por cima da sala. */
  .dois input[type='date'] {
    width: 100%;
    min-width: 0;
  }
  .tudo {
    grid-column: 1 / -1;
  }
  .horas {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 6px;
  }
  .horas .pilula {
    font-variant-numeric: tabular-nums;
  }
  .vem:focus,
  .dois:focus {
    outline: none;
  }
  .resumo {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 4px 10px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .resumo b,
  .resumo span {
    display: block;
  }
  .resumo b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .resumo span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .acabou {
    display: grid;
    gap: 1px;
    min-height: var(--alvo-g);
    padding: 8px 14px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r);
    text-align: left;
    transition: background-color 160ms, border-color 160ms;
  }
  .acabou:hover {
    border-color: var(--tinta-3);
    background: var(--nevoa);
  }
  .acabou b {
    font-weight: 550;
  }
  .acabou small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .cheio {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .cheio b {
    color: var(--tinta);
    font-weight: 600;
  }
  .preparo {
    padding-left: 11px;
    border-left: 2px solid var(--linha-forte);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .preparo b {
    display: block;
    color: var(--tinta);
    font-weight: 550;
  }
  .fim {
    text-align: center;
  }
</style>
