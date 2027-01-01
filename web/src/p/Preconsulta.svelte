<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ErroApi, recado } from '../nucleo/api';
  import { Fila } from '../nucleo/fila';
  import { igual } from '../nucleo/igual';
  import { horaDe, diaFalado, partes } from '../nucleo/tempo';
  import { SISTEMAS } from '../areas/sistemas';
  import { primeiro } from '../nucleo/texto';
  import type { Clinica } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Apoio from './Apoio.svelte';
  import Assina from './Assina.svelte';
  import Pergunta from './Pergunta.svelte';
  import { chama, insiste, passa, rascunho } from './porta';
  import { comResposta, disse, faltam, ondeParou, passosDe, quem, vazias } from './respostas';
  import { tela } from './tela.svelte';
  import type { Aberto, Ajuda, Assinatura, Pre, Respostas } from './tipos';
  import Vez from './Vez.svelte';

  const { clinica, nome, telefone, inicial }: { clinica: Clinica; nome: string; telefone?: string | null | undefined; inicial: Pre } = $props();
  // svelte-ignore state_referenced_locally
  const { perguntas, apoio } = inicial;
  const passos = passosDe(perguntas);
  /** Depois da última pergunta vem o horário. */
  const FIM = passos.length + 1;
  // svelte-ignore state_referenced_locally
  const ato = SISTEMAS[inicial.area].ato;
  /** O prontuário é do animal, e quem responde é o tutor: o nome que veio no link não é o de quem lê. */
  // svelte-ignore state_referenced_locally
  const bicho = inicial.area === 'veterinaria';
  // svelte-ignore state_referenced_locally
  let r = $state.raw(vazias(inicial.respostas));
  // svelte-ignore state_referenced_locally
  let enviada = $state(Boolean(inicial.enviada_em));
  // svelte-ignore state_referenced_locally
  let conferida = $state(inicial.conferida);
  // svelte-ignore state_referenced_locally
  let vez = $state.raw(inicial);
  /** 0 é a entrada, depois as perguntas e, no `FIM`, o horário. Antes do dia, a primeira pergunta é se a pessoa vem. */
  // svelte-ignore state_referenced_locally
  let n = $state(enviada || conferida || inicial.situacao === 'cancelado' || (['marcado', 'confirmado'].includes(inicial.situacao) && partes(inicial.inicio, clinica.fuso).dia !== partes(Date.now(), clinica.fuso).dia) ? FIM : 0);
  let volta = $state(false);
  let edita = $state('');
  let outra = $state('');
  let remedio = $state('');
  let assinatura = $state.raw<Assinatura | null>(null);
  let refaz = $state(false);
  let termo = $state(false);
  let indo = $state(false);
  let erro = $state('');
  let salvo = $state(true);
  let titulo = $state<HTMLElement>();
  let ruim = $state(false);
  /** O nome que já se sabe. O do tutor sai da assinatura que ele acabou de dar. */
  const sabido = $derived(bicho ? primeiro(r.autorizacao?.nome ?? '') || (inicial.tutor ?? '') : nome);
  const oi = $derived(r.chamar?.trim() || (bicho ? (inicial.tutor ?? '') : nome));
  const falta = $derived(faltam(r, perguntas));
  const comecou = $derived(falta.length < 6 || perguntas.some((p) => disse(r, p)));
  const retoma = (): Promise<void> => vai(ondeParou(r, perguntas) + 1);
  const dia = $derived(partes(inicial.inicio, clinica.fuso).dia);
  /** O que foi escrito em outro aparelho não vem para este: quem tem o link pode não ser quem respondeu. */
  // svelte-ignore state_referenced_locally
  const noutro = inicial.guardadas === true;
  const NOUTRO = 'A clínica já tem respostas desta visita. Por segurança, elas só aparecem no aparelho em que foram escritas. Se você responder aqui, valem as daqui.';

  // svelte-ignore state_referenced_locally
  const fila = new Fila<Respostas>(inicial.versao, {
    manda: (v, versao) => chama<{ versao: number }>('PUT', '/preconsulta', { versao, respostas: v }, { tentativas: 1 }),
    entende: (e) => (passa(e) ? 'repete' : e instanceof ErroApi && e.codigo === 'versao_antiga' ? 'conflito' : 'recusado'),
    muda: (e, x) => {
      salvo = e === 'salvo';
      tela.semRede = e === 'sem_conexao';
      if (e === 'conflito') void confere();
      if (e === 'recusado') {
        erro = recado(x);
        if (x instanceof ErroApi && x.codigo === 'ja_conferida') conferida = true;
      }
    },
    guarda: { le: () => null, poe: (v) => rascunho.poe(v, fila.versao), tira: () => rascunho.tira() },
  });
  /** A nossa resposta pode ter chegado sem a gente saber. Se não, vale o que a pessoa tem na mão. */
  async function confere(): Promise<void> {
    try {
      const a = await insiste(() => chama<Aberto>('POST', '/abrir'), (e) => (tela.semRede = e));
      if (a.assunto !== 'preconsulta') return;
      fila.resolve(a.preconsulta.versao, igual(vazias(a.preconsulta.respostas), r) ? null : r);
    } catch (e) {
      erro = recado(e);
    }
  }
  function poe(x: Partial<Respostas>): void {
    r = { ...r, ...x };
    enviada = false;
    erro = '';
    fila.poe(r);
  }
  async function vai(k: number): Promise<void> {
    volta = k < n;
    n = k;
    erro = '';
    edita = '';
    ruim = false;
    await tick();
    scrollTo(0, 0);
    titulo?.focus();
  }
  $effect(() => {
    tela.passo = n > 0 && n < FIM;
    tela.letra = r.ajudas.includes('letra');
    if (n < FIM) tela.agua(0.2 + (0.6 * n) / passos.length);
  });
  onMount(() => {
    const g = rascunho.le<Respostas>();
    if (g && !conferida && !igual(g.v, r)) {
      r = vazias(g.v);
      enviada = false;
      n = 0;
      fila.poe(r);
    } else rascunho.tira();
    const acorda = (): void => fila.acorda();
    const some = (): void => {
      const x = document.hidden ? fila.resto() : null;
      if (x) void chama('PUT', '/preconsulta', { versao: fila.versao, respostas: x }, { segura: true, tentativas: 1 }).catch(() => {});
    };
    addEventListener('online', acorda);
    document.addEventListener('visibilitychange', some);
    return () => {
      removeEventListener('online', acorda);
      document.removeEventListener('visibilitychange', some);
      fila.encerra();
    };
  });

  const passo = $derived(passos[n - 1]);
  const T = $derived.by((): [string, string] => {
    if (typeof passo === 'object') return [passo.texto, passo.principal ? `${inicial.profissional} lê antes de você entrar.` : bicho ? `Sobre ${nome}.` : ''];
    return ({
      dados: [bicho ? 'Os dados estão certos?' : 'Ainda é você aqui?', 'Toque no que mudou.'],
      motivo: ['O que traz você?', `${inicial.profissional} lê antes de você entrar.`],
      alergia: bicho ? [`${nome} tem alergia a alguma coisa?`, 'Remédio, comida, pulga, qualquer uma.'] : ['Tem alergia a alguma coisa?', 'Remédio, comida, látex, qualquer uma.'],
      remedios: bicho ? [`${nome} toma algum remédio?`, 'Vale vermífugo, antipulgas e o que toma de vez em quando.'] : ['Toma algum remédio?', 'Vale vitamina, chá e o que toma de vez em quando.'],
      autorizacao: ['Sua autorização', ''],
      chamar: ['Do seu jeito', ''],
    } satisfies Record<string, [string, string]>)[passo ?? 'dados'];
  });
  const pronto = $derived.by((): string => {
    if (typeof passo === 'object') return ruim ? 'Confira o número' : '';
    if (passo === 'dados') return edita ? 'Toque em Pronto antes' : '';
    if (passo === 'autorizacao') return r.autorizacao && !refaz ? '' : assinatura ? '' : 'Falta sua assinatura';
    if (passo === 'chamar') return (r.chamar ?? sabido).trim() ? '' : bicho ? 'Diga seu nome' : 'Diga como quer ser chamado';
    if (!passo || !falta.includes(passo)) return '';
    return { motivo: 'Escolha um motivo', alergia: r.alergia === 'sim' ? 'Diga a que tem alergia' : 'Escolha uma resposta', remedios: 'Inclua um ou marque que não toma' }[passo as 'motivo'];
  });
  /** Pergunta da profissão sem resposta: segue do mesmo jeito, e o botão diz isso. */
  const pula = $derived(typeof passo === 'object' && !ruim && !disse(r, passo));
  const NA_HORA = `Prefere contar na ${ato}`;
  const segueDiz = $derived.by((): string => {
    if (pula) return typeof passo === 'object' && passo.principal ? `Prefiro contar na ${ato}` : 'Pular';
    if (typeof passo === 'object') return 'Continuar';
    return passo === 'dados' ? 'Está tudo certo' : passo === 'autorizacao' && assinatura ? 'Autorizo e assino' : passo === 'chamar' ? 'Terminar' : 'Continuar';
  });
  async function segue(): Promise<void> {
    if (pronto || indo) return;
    // A visita precisa de um motivo, e preferir contar pessoalmente é um.
    if (pula && typeof passo === 'object' && passo.principal && !r.motivo) poe({ motivo: NA_HORA });
    if (passo === 'dados' && !r.dados_certos) poe({ dados_certos: true });
    if (passo === 'autorizacao' && assinatura) {
      poe({ autorizacao: assinatura });
      refaz = false;
    }
    if (passo === 'chamar') {
      if (!r.chamar) poe({ chamar: sabido });
      return envia();
    }
    return vai(n + 1);
  }
  async function envia(): Promise<void> {
    if (falta.length) return vai(passos.findIndex((p) => p === falta[0] || (falta[0] === 'motivo' && typeof p === 'object' && p.principal)) + 1);
    indo = true;
    erro = '';
    try {
      await insiste(async () => {
        if (!(await fila.esvazia())) throw erro ? new ErroApi(422, 'recusado', erro) : new ErroApi(0, 'sem_conexao', '');
        const x = await chama<{ versao: number }>('POST', '/preconsulta/enviar');
        fila.resolve(x.versao, null);
      }, (e) => (tela.semRede = e));
      enviada = true;
      await vai(FIM);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const DADOS = $derived([
    ['nome', bicho ? 'Nome do animal' : 'Nome', r.cadastro.nome ?? inicial.cadastro.nome, inicial.cadastro.nome],
    ['telefone', bicho ? 'Seu celular' : 'Celular', r.cadastro.telefone ?? (inicial.cadastro.telefone_final ? `final ${inicial.cadastro.telefone_final}` : 'Não temos'), ''],
    ['email', bicho ? 'Seu e-mail' : 'E-mail', r.cadastro.email ?? inicial.cadastro.email ?? 'Não temos', ''],
    ['convenio', 'Convênio', r.cadastro.convenio ?? inicial.cadastro.convenio ?? 'Particular', inicial.cadastro.convenio ?? ''],
  ] as const);
  let valor = $state('');
  function guardaDado(k: string): void {
    const cadastro = { ...r.cadastro, [k]: valor.trim() } as Record<string, string>;
    if (!valor.trim() || valor.trim() === DADOS.find((d) => d[0] === k)?.[3]) delete cadastro[k];
    if (!igual(cadastro, r.cadastro)) poe({ cadastro });
    edita = '';
  }
  const COMUNS = bicho ? ['Pulga', 'Frango', 'Carne de boi', 'Vacina', 'Penicilina'] : ['Dipirona', 'Penicilina', 'Látex', 'Frutos do mar', 'Iodo'];
  const temAl = (s: string): boolean => r.alergias.some((a) => a.substancia === s);
  const marcaAl = (s: string): void => poe({ alergias: temAl(s) ? r.alergias.filter((a) => a.substancia !== s) : [...r.alergias, { substancia: s }] });
  const reacao = (s: string, v: string): void => poe({ alergias: r.alergias.map((a) => (a.substancia === s ? { substancia: s, ...(v.trim() && { reacao: v }) } : a)) });
  function incluiAl(): void {
    const t = outra.trim();
    if (t.length > 1 && !temAl(t)) marcaAl(t);
    outra = '';
  }
  function incluiRem(): void {
    const t = remedio.trim();
    if (t) poe({ remedios: [...r.remedios, t], sem_remedio: false });
    remedio = '';
  }
  // svelte-ignore state_referenced_locally
  const MOTIVOS = inicial.area === 'podologia' ? ['Retorno', 'Dor ou incômodo', 'Unha ou calo', 'Só cuidar dos pés', 'Outro assunto'] : ['Retorno', 'Dor ou incômodo', 'Mostrar exames', 'Receita ou atestado', 'Outro assunto'];
  const AJUDAS: [Ajuda, string][] = [['letra', 'Letra maior'], ['calma', 'Um lugar mais calmo para esperar'], ['roda', 'Acesso para cadeira de rodas'], ['libras', 'Intérprete de Libras']];
</script>

{#if n === 0}
  <div class="corpo inicio">
    <div class="sobe"><h1 class="grande">Oi{oi && `, ${oi}`}.</h1><p class="diz">{bicho ? `A ${ato} de ${nome}` : `Sua ${ato}`} é {diaFalado(dia, partes(Date.now(), clinica.fuso).dia)}, às <b>{horaDe(inicial.inicio, clinica.fuso)}</b>, com {quem(inicial.profissional)}.</p><p class="apoio sub">Responda {perguntas.length ? passos.length : 'seis'} perguntas{perguntas.length ? ' curtas' : ''} agora e não preencha nada {perguntas.length ? 'ao chegar' : 'no balcão'}.</p></div>
    <div class="chao">
      {#if noutro}<p class="apoio" role="status">{NOUTRO}</p>{/if}
      <button class="bt tinta todo" onclick={retoma}>{comecou ? 'Continuar' : 'Começar'}</button>
      <button class="bt link" onclick={() => vai(FIM)}>Só quero avisar que cheguei</button>
      <p class="miudo">Dá para parar e voltar pelo mesmo endereço. Só a equipe que atende {bicho ? nome : 'você'} lê as respostas.</p>
    </div>
    {#if apoio}<Apoio a={apoio} />{/if}
  </div>
{:else if n < FIM}
  <header class="linha">
    <button class="bt solto so" aria-label="Voltar" onclick={() => vai(n - 1)}><Icone nome="esq" /></button>
    <div class="barra" role="progressbar" aria-label="Seu progresso" aria-valuemin="1" aria-valuemax={passos.length} aria-valuenow={n}><i style:transform="scaleX({n / passos.length})"></i></div>
    <span class="conta">{n} de {passos.length}</span>
  </header>
  {#key n}
    <div class={['corpo', volta ? 'vem' : 'entra']}>
      <div><h1 bind:this={titulo} id="titulo" tabindex="-1" class={{ longo: T[0].length > 60 }}>{T[0]}</h1>{#if T[1]}<p class="apoio sub">{T[1]}</p>{/if}</div>
      {#if typeof passo === 'object'}<Pergunta p={passo} v={r.perguntas?.[passo.id]} nomeada="titulo" onresponde={(v) => poe(comResposta(r, passo, v))} onruim={(x) => (ruim = x)} />
      {:else if passo === 'dados'}
        <div class="dados">
          {#each DADOS as [k, rot, v, base] (k)}
            {#if edita === k}
              <form onsubmit={(e) => { e.preventDefault(); guardaDado(k); }}><label class="campo"><span>{rot}</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" autofocus autocomplete="off" type={k === 'email' ? 'email' : k === 'telefone' ? 'tel' : 'text'} maxlength={k === 'telefone' ? 30 : k === 'convenio' ? 80 : 160} bind:value={valor} /></label><button class="bt tinta">Pronto</button></form>
            {:else}<button class="dado" aria-label="Mudar {rot.toLowerCase()}: {v}" onclick={() => { valor = r.cadastro[k] ?? base; edita = k; }}><span class="cresce"><span class="miudo">{rot}</span><b>{v}</b></span>{#if r.cadastro[k]}<span class="etiqueta cor">Mudou</span>{/if}</button>{/if}
          {/each}
        </div>
      {:else if passo === 'motivo'}
        <div class="ops" role="radiogroup" aria-label="Motivo">{#each MOTIVOS as m (m)}<button class="op" role="radio" aria-checked={r.motivo === m} onclick={() => poe({ motivo: m })}>{m}{#if r.motivo === m}<Icone nome="certo" />{/if}</button>{/each}</div>
        {#if r.motivo}<label class="campo sobe"><span>Quer contar mais? Se quiser.</span><textarea class="entrada" rows="4" maxlength="4000" placeholder="Do seu jeito, sem termo médico" value={r.conta ?? ''} oninput={(e) => poe({ conta: e.currentTarget.value })}></textarea><small class="miudo">Dá para falar em vez de escrever, no microfone do teclado.</small></label>{/if}
      {:else if passo === 'alergia'}
        <div class="ops" role="radiogroup" aria-label="Alergia">{#each [['nao', bicho ? 'Não tem' : 'Não tenho'], ['sim', bicho ? 'Tem' : 'Tenho'], ['nsei', 'Não sei dizer']] as const as [k, t] (k)}<button class="op" role="radio" aria-checked={r.alergia === k} onclick={() => poe({ alergia: k, ...(k !== 'sim' && { alergias: [] }) })}>{t}{#if r.alergia === k}<Icone nome="certo" />{/if}</button>{/each}</div>
        {#if r.alergia === 'sim'}
          <div class="ops sobe">
            <h2>A quê?</h2>
            <div class="fichas" role="group" aria-label="A que tem alergia">{#each [...new Set([...COMUNS, ...r.alergias.map((a) => a.substancia)])] as s (s)}<button class="op" aria-pressed={temAl(s)} onclick={() => marcaAl(s)}>{s}</button>{/each}</div>
            <form class="linha" onsubmit={(e) => { e.preventDefault(); incluiAl(); }}><input class="entrada" aria-label="Outra alergia" placeholder="Outra" maxlength="120" autocomplete="off" bind:value={outra} /><button class="bt" disabled={outra.trim().length < 2}>Incluir</button></form>
            {#each r.alergias as a (a.substancia)}<label class="campo sobe"><span>O que acontece com {a.substancia.toLowerCase()}?</span><input class="entrada" placeholder="Se souber, como coceira ou falta de ar" maxlength="200" value={a.reacao ?? ''} oninput={(e) => reacao(a.substancia, e.currentTarget.value)} /></label>{/each}
          </div>
        {/if}
      {:else if passo === 'remedios'}
        {#if r.remedios.length}<ul>{#each r.remedios as x, i (`${x}${i}`)}<li class="linha sobe"><b class="cresce">{x}</b><button class="bt solto so" aria-label="Tirar {x}" onclick={() => poe({ remedios: r.remedios.filter((_, k) => k !== i) })}><Icone nome="x" /></button></li>{/each}</ul>{/if}
        <form class="ops" onsubmit={(e) => { e.preventDefault(); incluiRem(); }}><label class="campo"><span>Nome do remédio</span><input class="entrada" autocomplete="off" maxlength="200" placeholder="Como está na caixa" bind:value={remedio} /></label><button class="bt" disabled={!remedio.trim()}>{r.remedios.length ? 'Incluir outro' : 'Incluir'}</button></form>
        {#if !r.remedios.length}<button class="op" role="checkbox" aria-checked={r.sem_remedio} onclick={() => poe({ sem_remedio: !r.sem_remedio })}>Não {bicho ? 'toma' : 'tomo'} nenhum{#if r.sem_remedio}<Icone nome="certo" />{/if}</button>{/if}
      {:else if passo === 'autorizacao'}
        <p>{inicial.termo}</p>
        <button class="bt link esq" aria-expanded={termo} onclick={() => (termo = !termo)}>{termo ? 'Fechar a explicação' : 'Ler com mais detalhe'}</button>
        {#if termo}
          <div class="termo sobe"><p><b>O que guardamos.</b> Suas respostas e esta assinatura.</p><p><b>Para quê.</b> Para a equipe atender {bicho ? nome : 'você'} melhor. Nada vai para propaganda.</p><p><b>Quem lê.</b> Só quem participa {bicho ? `do atendimento de ${nome}` : 'do seu atendimento'}. Cada leitura fica registrada.</p><p><b>Seu direito.</b> Ver, corrigir ou pedir uma cópia, falando com a clínica. O prontuário segue o prazo que a lei exige.</p></div>
        {/if}
        {#if r.autorizacao && !refaz}<p class="ok">Assinado por {r.autorizacao.nome}</p><button class="bt link esq" onclick={() => { refaz = true; assinatura = null; }}>Assinar de novo</button>
        {:else}<Assina nome={bicho ? '' : (r.cadastro.nome ?? inicial.cadastro.nome)} onmuda={(a) => (assinatura = a)} />{/if}
      {:else}
        <label class="campo"><span>{bicho ? 'Como podemos chamar você' : 'Como quer ser chamado'}</span><input class="entrada" autocomplete="off" maxlength="80" value={r.chamar ?? sabido} oninput={(e) => poe({ chamar: e.currentTarget.value })} /></label>
        <h2 id="t-aj">O que deixa sua visita melhor</h2>
        <div class="dados" role="group" aria-labelledby="t-aj">{#each AJUDAS as [k, t] (k)}{const on = $derived(r.ajudas.includes(k))}<button class="dado" role="switch" aria-checked={on} onclick={() => poe({ ajudas: on ? r.ajudas.filter((x) => x !== k) : [...r.ajudas, k] })}><span class="cresce">{t}</span><i class="chave"></i></button>{/each}</div>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <div class="chao">
        <button class={['bt todo', { tinta: !pronto && !pula }]} aria-disabled={Boolean(pronto)} onclick={segue}>{pronto || (indo ? 'Enviando' : segueDiz)}</button>
        {#if !falta.length && passo !== 'chamar' && !enviada}<button class="bt link" disabled={indo} onclick={envia}>Enviar agora</button>{/if}
        <p class="miudo" role="status">{salvo ? (comecou ? 'Guardado' : '') : 'Guardando'}</p>
      </div>
      {#if apoio}<Apoio a={apoio} curto />{/if}
    </div>
  {/key}
{:else}
  {#if enviada || conferida}<p class="ok sobe fim" role="status">{conferida ? 'A equipe já leu suas respostas.' : `Pronto${oi && `, ${oi}`}. Suas respostas chegaram.`}</p>{/if}
  {#if noutro && !conferida}<p class="apoio sobe noutro">{NOUTRO}</p>{/if}
  <Vez {clinica} {telefone} paciente={nome} chamar={oi || sabido} minutos={Math.ceil(passos.length / 3)} inicial={vez} onmuda={(v) => (vez = { ...vez, ...v })} onadianta={enviada || conferida ? undefined : retoma} onrevisa={enviada && !conferida ? () => vai(1) : undefined} />
  {#if apoio}<div class="preso"><Apoio a={apoio} curto /></div>{/if}
{/if}

<style>
  .noutro {
    margin-top: 16px;
  }
  /* A quem ligar não pode ficar embaixo da dobra: segue o pé da tela. */
  .preso {
    position: sticky;
    bottom: 12px;
  }
  b {
    font-weight: 600;
  }
  .inicio {
    padding-top: 66px;
  }
  .longo {
    font-size: 1.5em;
    line-height: 1.2;
  }
  .sub {
    margin-top: 6px;
  }
  header {
    margin-left: -14px;
  }
  .barra {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--cor) 18%, white);
    overflow: hidden;
  }
  .barra i {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--cor);
    transform-origin: 0;
    transition: transform 600ms var(--curva);
  }
  .conta {
    font-weight: 600;
    font-size: 0.94em;
    font-variant-numeric: tabular-nums;
  }
  .entra {
    animation: entra 460ms var(--curva);
  }
  .vem {
    animation: vem 460ms var(--curva);
  }
  @keyframes entra {
    from {
      opacity: 0;
      transform: translateX(28px);
    }
  }
  @keyframes vem {
    from {
      opacity: 0;
      transform: translateX(-28px);
    }
  }
  .ops {
    display: grid;
    gap: 10px;
  }
  .dado {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 52px;
    padding: 8px 0;
  }
  .dados {
    border-top: 1px solid var(--linha-forte);
  }
  .dados > * {
    border-bottom: 1px solid var(--linha-forte);
  }
  .dado .miudo,
  .dado b {
    display: block;
  }
  form.linha .entrada {
    flex: 1;
    min-width: 0;
  }
  .dados form {
    display: grid;
    gap: 10px;
    padding: 14px 0;
  }
  textarea {
    resize: vertical;
    line-height: 1.5;
  }
  li {
    min-height: 50px;
    border-bottom: 1px solid var(--linha-forte);
  }
  .esq {
    align-self: flex-start;
    margin-left: -10px;
  }
  .termo {
    display: grid;
    gap: 10px;
    padding: 18px;
    border-radius: var(--r-g);
    background: #fff;
    border: 1px solid var(--linha-forte);
  }
  .ok {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 16px;
    border-radius: var(--r-g);
    background: var(--feito-suave);
    color: var(--feito);
    font-weight: 600;
  }
  .fim {
    margin-top: 26px;
  }
  .chave {
    position: relative;
    width: 52px;
    height: 30px;
    flex: none;
    border-radius: var(--r);
    background: var(--tinta-3);
    transition: background-color 220ms;
  }
  .chave::after {
    content: '';
    position: absolute;
    left: 3px;
    top: 3px;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: #fff;
    transition: transform 280ms var(--curva);
  }
  [aria-checked='true'] .chave {
    background: var(--cor);
  }
  [aria-checked='true'] .chave::after {
    transform: translateX(22px);
  }
</style>
