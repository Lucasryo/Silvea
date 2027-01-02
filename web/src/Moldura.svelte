<script lang="ts">
  import { prova } from './nucleo/prova.svelte';
  import { pal } from './areas/palavras.svelte';
  import { onMount, type Component, type Snippet } from 'svelte';
  import { agenda } from './agenda/estado.svelte';
  import { comeca } from './atendimento/comeca.svelte';
  import { segueAgenda } from './agenda/segue.svelte';
  import { vagas } from './agenda/vagas.svelte';
  import { Espera, fica } from './nucleo/fica';
  import { avisos } from './nucleo/avisos.svelte';
  import { liga, rota } from './nucleo/rota.svelte';
  import { ajuda } from './nucleo/ajuda.svelte';
  import { app } from './nucleo/app.svelte';
  import { conversas } from './nucleo/conversas.svelte';
  import { pedidos } from './nucleo/pedidos.svelte';
  import { pedindo } from './faz/estado.svelte';
  import { decideIa, pedemIa } from './ligacoes/decide.svelte';
  import { comunicados } from './nucleo/comunicados.svelte';
  import { sessao } from './nucleo/sessao.svelte';
  import type { Tela } from './nucleo/telas';
  import { horaDe } from './nucleo/tempo';
  import type { Clinica, Eu } from './nucleo/tipos';
  import { passos } from './desfazer/passos.svelte';
  import type { Acao } from './menu/Busca.svelte';
  import Lateral from './menu/Lateral.svelte';
  import { lugaresDe } from './menu/lugares';
  import { enxuto } from './primeiro/menuCurto.svelte';
  import { noAndroid } from './nucleo/noapp';
  import Icone from './pecas/Icone.svelte';
  import { origemDe, type Origem } from './pecas/lugar';
  import { seguraFoco } from './pecas/foco';
  import Pop from './pecas/Pop.svelte';
  import Rosto from './pecas/Rosto.svelte';
  import Vazio from './pecas/Vazio.svelte';

  const { telas, atual, barrada, eu, clinica }: { telas: Tela[]; atual: Tela | undefined; /** A tela do endereço, quando esta pessoa não a alcança. */ barrada?: Tela | undefined; eu: Eu; clinica: Clinica } = $props();

  let Atual = $state.raw<Component | null>(null);
  let raiz = $state('');
  /** O índice das configurações só baixa para quem entra nelas. */
  let Casa = $state.raw<Component<{ telas: Tela[]; atual: string; children: Snippet }> | null>(null);
  const daCasa = (t: Tela | undefined): boolean => t?.raiz === 'configuracoes' || t?.raiz === 'conta' || t?.dentro === 'configuracoes';
  let falhou = $state(false);
  $effect(() => {
    const t = atual;
    if (!t) return;
    falhou = false;
    Promise.all([t.carrega(), daCasa(t) ? import('./config/Casa.svelte') : null]).then(
      ([m, c]) => {
        if (t !== atual) return;
        if (c) Casa = c.default;
        Atual = m.default;
        raiz = t.raiz;
        vistas.add(t.raiz);
      },
      () => (falhou = t === atual),
    );
  });
  /** As telas que este aparelho já tem, e as partes da consulta que já abriram nela. */
  const vistas = new Set<string>();
  $effect(() => void (navigator.onLine && vistas.add(rota.caminho)));
  const espera = new Espera();
  $effect(() => espera.andou(rota.caminho));
  $effect(() => rota.guarda((para, vai) => {
    const de = rota.caminho;
    if (!fica({ de, para, naRede: navigator.onLine, visto: (x) => vistas.has(x) })) return false;
    espera.pede(de, vai);
    avisos.ruim(de.startsWith('/atendimento/') ? 'Sem internet. O seu texto continua aqui: a outra parte abre quando ela voltar.' : 'Sem internet. Esta tela abre quando ela voltar.', vai, 'Ir assim mesmo');
    return true;
  }));
  segueAgenda();
  // O dono do bicho e a sessão contada só interessam a quem tem o módulo: o pedaço nem baixa nas outras clínicas.
  $effect(() => {
    if (!sessao.pode('VerAgenda') || !(sessao.tem('veterinaria') || sessao.tem('sessoes_fisio'))) return;
    let solta: (() => void) | undefined, saiu = false;
    void import('./areas/legenda-busca.svelte').then((m) => (saiu ? undefined : (solta = m.segue())), () => {});
    return () => {
      saiu = true;
      solta?.();
    };
  });
  // A busca vem logo depois da tela, para o primeiro Ctrl K abrir na hora.
  $effect(() => {
    const t = setTimeout(() => void import('./menu/Busca.svelte').catch(() => {}), 1200);
    return () => clearTimeout(t);
  });
  $effect(() => {
    conversas.liga();
    return () => conversas.desliga();
  });

  let pop = $state<{ q: 'mais' | 'lugar' | 'busca' | 'criar' | 'sino' | 'perfil' | 'instalar' | 'ficha' | 'agenda' | 'fichas'; de?: Origem } | null>(null);
  const abre = (q: NonNullable<typeof pop>['q'], e?: Event): void => void (pop = { q, ...(e && { de: origemDe(e) }) });

  const meu = $derived(eu.usuario.profissional_id);
  const hoje = $derived(agenda.doDia(sessao.hoje));
  const esperando = $derived(hoje.filter((c) => c.situacao === 'chegou' && (!meu || c.profissional_id === meu)));
  const conta = (r: string): number => (r === 'agenda' && !meu ? esperando.length : r === 'atendimento' && meu ? esperando.length : r === 'interno' ? conversas.novos : 0);
  const comNovos = $derived((conversas.canais ?? []).filter((c) => c.novos && c.id !== conversas.aberta));
  const sinos = $derived(agenda.chegadas.length + comNovos.length + (pedemIa.n ? 1 : 0));

  const acoes = $derived<Acao[]>([
    ...(sessao.pode('EditarAgenda') ? [{ nome: 'Novo agendamento', onde: 'agenda', busca: 'marcar consulta horario agendar encaixe sessao retorno', faz: () => { pedidos.marcar = { paciente: null }; rota.vai('/agenda'); } }] : []),
    ...(sessao.pode('EditarPaciente') ? [{ nome: `Nova ficha de ${pal.um}`, onde: 'pacientes', busca: 'cadastrar novo paciente animal cliente pessoa cadastro', faz: () => abre('ficha') }] : []),
    ...(sessao.pode('Prescrever') && sessao.sistema.receita ? [{ nome: 'Nova receita', onde: 'atendimento', busca: 'prescrever remedio medicamento renovar repetir', faz: () => { pedidos.receita = null; rota.vai('/receita'); } }] : []),
    ...(sessao.pode('Prescrever') && sessao.sistema.cuidado ? [{ nome: 'Nova prescrição', onde: 'atendimento', faz: () => rota.vai('/prescricao') }] : []),
    ...(sessao.pode('EditarAgenda') || sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro') ? [{ nome: 'Fechar o dia', onde: 'agenda', busca: 'caixa fechamento encerrar conferir', faz: () => { pedidos.fecha = true; rota.vai('/'); } }] : []),
    ...(sessao.pode('VerAgenda') ? [{ nome: 'Imprimir a agenda', onde: 'agenda', busca: 'impressora lista papel', faz: () => abre('agenda') }] : []),
    ...(sessao.pode('VerFichaPaciente') ? [{ nome: 'Imprimir fichas em branco', onde: 'pacientes', faz: () => abre('fichas') }] : []),
  ]);
  /** Pedir ajuda não é criar nada: fica só na busca, com os outros verbos. */
  const daBusca = $derived<Acao[]>([...acoes, { nome: 'Pedir ajuda à Silvea', busca: 'suporte socorro problema erro duvida falar atendente chamado', faz: () => ajuda.abre() }, ...(app.jeito ? [{ nome: 'Instalar a Silvea neste aparelho', busca: 'aplicativo app celular icone baixar', faz: () => abre('instalar') }] : [])]);
  const busca = $derived(sessao.tem('busca_geral'));
  /** No celular cabem poucos: o que passar vai para Mais, para o alvo não encolher. */
  const noMenu = $derived(enxuto.telas(telas.filter((t) => t.dentro === undefined), atual?.dentro || atual?.raiz));
  const aqui = (t: Tela): 'page' | undefined => (t === atual || (atual?.dentro && atual.dentro === t.raiz) ? 'page' : undefined);
  const lugares = $derived(lugaresDe(noMenu));
  /** A conversa tem lugar próprio, acima do menu: não disputa vaga com as telas. */
  const assistente = $derived(telas.find((t) => t.raiz === 'assistente'));
  /** Onde o canto de baixo já tem botão próprio, ou a tela pede a página inteira, a gota fica só no menu. */
  const SEM_GOTA = ['assistente', 'atendimento', 'interno', 'receita', 'prescricao', 'comecar', 'ensaio', 'importar', 'arcada'];
  const comGota = $derived(Boolean(assistente && atual && !SEM_GOTA.includes(atual.raiz)));
  /** O lugar da tela aberta, quando ele tem mais de uma: o nome no alto vira a porta para as irmãs. */
  const lugar = $derived(lugares.find((l) => l.telas.length > 1 && atual && l.telas.includes(atual)));
  const mae = $derived(atual?.dentro ? telas.find((t) => t.raiz === atual.dentro) : undefined);
  const naBarra = $derived((noMenu.length > 4 ? lugares.slice(0, 3) : lugares).map((l) => l.telas[0]!));
  /** O que não coube na barra, com o nome do lugar em cima. */
  const resto = $derived([...(assistente ? [assistente] : []), ...noMenu.filter((t) => !naBarra.includes(t))]);
  const noMais = $derived([...(assistente ? [{ id: 'assistente', nome: assistente.nome, telas: [assistente], partes: [], longe: false }] : []), ...lugares.map((l) => ({ ...l, telas: l.telas.filter((t) => !naBarra.includes(t)) })).filter((l) => l.telas.length)]);
  // No aplicativo do Android, o dia de quem atende é desenhado por ele, com esta mesma barra.
  $effect(() => {
    if (!noAndroid) return;
    let solta: (() => void) | undefined, saiu = false;
    void import('./nucleo/noapp-liga.svelte').then((m) => {
      if (!saiu) solta = m.ligaNoApp(() => ({ abas: naBarra.map((t) => ({ raiz: t.raiz, nome: t.nome, n: conta(t.raiz) })), mais: resto.length > 0, busca }), abre);
    }, () => {});
    return () => {
      saiu = true;
      solta?.();
    };
  });
  /** O recado do teste e do pagamento é só de quem cuida do sistema, nunca por cima de uma consulta nem na própria tela do plano. */
  const EM_CONSULTA = ['atendimento', 'receita', 'prescricao', 'infusao', 'arcada'];
  const longeDaConsulta = $derived(sessao.pode('ConfigurarModulos') && Boolean(atual) && !EM_CONSULTA.includes(atual!.raiz) && !pedidos.video && atual!.raiz !== 'meu-plano');
  const naoPagou = $derived(eu.assinatura?.situacao === 'atrasada' || eu.assinatura?.situacao === 'cancelada');
  const doPlano = $derived(longeDaConsulta && !clinica.suspensa && (naoPagou || Boolean(eu.teste?.perto && !eu.teste.avisada)));
  onMount(() => enxuto.liga());
  $effect(() => comunicados.liga());
  $effect(() => (decideIa() ? pedemIa.liga() : undefined));
  // O desfazer vale no sistema inteiro. A gaveta e o cartão dele só carregam quando alguém pede.
  $effect(() => passos.liga());
  // O passo que voltou pode ser o que deu agenda a esta pessoa: o menu volta junto.
  $effect(() => passos.aoVoltar(() => void sessao.abre().catch(() => {})));
  let Camada = $state.raw<Component | null>(null);
  $effect(() => {
    if (!Camada && (passos.historia || passos.aberto)) import('./desfazer/Camada.svelte').then((m) => (Camada = m.default), () => {});
  });
  // O pedido em palavras: a mão, o que falta da frase e as janelas dele só baixam depois do primeiro pedido.
  let Faz = $state.raw<Component<{ oncontinua: () => void }> | null>(null);
  $effect(() => {
    if (!Faz && pedindo.ativo) import('./faz/Camada.svelte').then((m) => (Faz = m.default), () => {});
  });
  $effect(() => ajuda.liga((onde) => rota.vai(onde)));
  // O que a agenda encosta no pé da tela, a vaga e a falta, só baixa quando acontece.
  let Encostados = $state.raw<Component | null>(null);
  $effect(() => {
    if (!Encostados && (vagas.nova || vagas.pop || agenda.faltou)) import('./agenda/Encostados.svelte').then((m) => (Encostados = m.default), () => {});
  });
  const escreve = (e: Event): boolean => !!(e.target as Element | null)?.closest?.('input, textarea, select, [contenteditable]');
  function tecla(e: KeyboardEvent): void {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'z' && !e.defaultPrevented && !escreve(e) && !document.querySelector('dialog[open]')) {
      e.preventDefault();
      void passos.ultimo(e.shiftKey);
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && busca && !document.querySelector('dialog[open]')) {
      e.preventDefault();
      abre('busca');
    }
  }
</script>

<svelte:window onkeydown={tecla} oninput={() => espera.escreveu()} ononline={() => espera.voltou(rota.caminho, (vai) => avisos.mostra('A internet voltou. A tela que você pediu já abre.', vai, 'Abrir'))} />
<a class="pula" href="#tela">Pular para a tela</a>
<div class="moldura">
  <Lateral {lugares} {assistente} {atual} {eu} {clinica} {acoes} {conta} onperfil={(e) => abre('perfil', e)} />

  <header class="cabeca sem-papel">
    <p class="onde">{#if mae}<a class="dedo" href="/{mae.raiz}" {@attach liga}>{mae.nome}</a><Icone nome="dir" />{/if}{#if lugar && atual}<button class="irmas" aria-haspopup="dialog" aria-label="{atual.nome}, ver as outras de {lugar.nome}" onclick={(e) => abre('lugar', e)}><b>{atual.nome}</b><Icone nome="baixo" /></button>{:else}<b>{atual?.nome ?? barrada?.nome ?? ''}</b>{/if}</p>
    {#if busca}<button class="busca" onclick={(e) => abre('busca', e)}><Icone nome="busca" /><span class="cresce">Buscar ou fazer</span><kbd>Ctrl K</kbd></button>{/if}
    {#if vagas.itens.length}<button class="bt surge vagas" data-vagas title="Horários que abriram e ninguém preencheu ainda" onclick={(e) => (vagas.pop = { id: null, de: origemDe(e) })}>{vagas.itens.length === 1 ? 'Vaga' : 'Vagas'}<b class="n">{vagas.itens.length}</b></button>{/if}
    <button class="bt solto so voltar" aria-label="Desfazer" title="Desfazer: tudo que foi feito, com volta. Ctrl Z desfaz o último passo" onclick={(e) => (passos.historia = { de: origemDe(e) })}><Icone nome="volta" /></button>
    <button class="bt solto so sino" aria-label={sinos ? `Avisos: ${sinos}` : 'Avisos'} onclick={(e) => abre('sino', e)}><Icone nome="sino" />{#if sinos}<b>{sinos}</b>{/if}</button>
    <!-- Com a busca ligada, criar já está nela, no menu e no botão de cada tela. -->
    {#if acoes.length && !busca}<button class="bt criar" onclick={(e) => abre('criar', e)}>Criar</button>{/if}
  </header>

  <main id="tela" class={{ folga: comGota, grade: raiz === 'agenda' }} tabindex="-1" {@attach seguraFoco}>
    {#if prova.quer || prova.confirma || eu.avisos || eu.prova === 'falta' || eu.prova === 'espera'}{#await import('./acesso/DaConta.svelte') then { default: DaConta }}<DaConta faixa={!EM_CONSULTA.includes(raiz ?? '') && !pedidos.video} />{/await}{/if}
    {#each comunicados.itens as c (c.id)}<p class="recado sem-papel surge" role="status"><b>Silvea</b><span class="cresce">{c.texto}</span><button class="bt solto" onclick={() => comunicados.vi(c.id)}>Entendi</button></p>{/each}
    {#if app.nova}<p class="recado sem-papel surge" role="status"><span class="cresce">Há uma versão nova da Silvea. Atualize quando terminar o que está fazendo.</span><button class="bt solto" onclick={() => location.reload()}>Atualizar</button></p>
    {:else if app.convida}<p class="recado sem-papel surge"><span class="cresce">Deixe a Silvea na tela inicial do celular, com ícone e tela cheia.</span><button class="bt solto" onclick={(e) => abre('instalar', e)}>Ver como</button><button class="bt solto so" aria-label="Agora não" onclick={() => app.dispensa()}><Icone nome="x" /></button></p>{/if}
    {#if doPlano}{#await import('./ligacoes/RecadoDoPlano.svelte') then { default: RecadoDoPlano }}<RecadoDoPlano />{/await}{/if}
    {#if longeDaConsulta && !clinica.suspensa && sessao.pode('ConfigurarModulos')}{#await import('./ligacoes/TermosNovos.svelte') then { default: TermosNovos }}<TermosNovos />{:catch}{''}{/await}{/if}
    {#if clinica.suspensa}<p class="so-leitura sem-papel" role="status"><span class="cresce">A clínica está só para leitura. Nada se perdeu: dá para ler, imprimir e baixar.</span>{#if longeDaConsulta && eu.assinatura?.situacao !== 'ativa'}<button class="bt" onclick={() => rota.vai('/meu-plano')}>{naoPagou ? 'Resolver o pagamento' : 'Ver o plano'}</button>{/if}</p>{/if}
    {#if barrada}
      {const cuida = $derived(sessao.pode('ConfigurarModulos'))}
      <Vazio titulo="{barrada.nome} não está aberta para você" texto={cuida ? 'O recurso está desligado nesta clínica, ou o seu acesso não inclui esta tela.' : 'O seu acesso não inclui esta tela, ou a clínica não usa este recurso. Quem cuida dos acessos pode mudar isso em Equipe.'}><button class="bt tinta" onclick={() => rota.vai('/', true)}>Ir para {telas[0]?.nome ?? 'o começo'}</button>{#if cuida}<button class="bt" onclick={() => rota.vai('/modulos')}>Ver os recursos</button>{/if}</Vazio>
    {:else if falhou}
      <Vazio titulo="A tela não abriu" texto="Pode ser a internet."><button class="bt tinta" onclick={() => location.reload()}>Tentar de novo</button><button class="bt" onclick={(e) => ajuda.abre({ assunto: `A tela ${atual?.nome ?? ''} não abre`, de: origemDe(e) })}>Pedir ajuda</button></Vazio>
    {:else if Casa && daCasa(atual)}<Casa {telas} atual={atual!.raiz}>{#if Atual && raiz === atual!.raiz}{#key raiz}<Atual />{/key}{/if}</Casa>
    {:else if Atual && raiz === atual?.raiz}{#key raiz}<Atual />{/key}{/if}
  </main>

  <nav class="barra sem-papel" aria-label="Menu">
    {#each naBarra as t (t.raiz)}
      {const n = $derived(conta(t.raiz))}
      <a href="/{t.raiz}" {@attach liga} aria-current={aqui(t)}>{t.nome}{#if n}<b class="n">{n}</b>{/if}</a>
    {/each}
    {#if resto.length}<button aria-current={resto.some(aqui) ? 'page' : undefined} onclick={(e) => abre('mais', e)}>Mais</button>{/if}
    <button onclick={(e) => abre(busca ? 'busca' : 'criar', e)}>{busca ? 'Buscar' : 'Criar'}</button>
    <button onclick={(e) => abre('perfil', e)}>Eu</button>
  </nav>
</div>

{#if ajuda.pedido}{#await import('./ligacoes/PedeAjuda.svelte') then { default: PedeAjuda }}<PedeAjuda tela={atual} />{/await}{/if}
{#if comeca.duvida}{#await import('./atendimento/PopComeca.svelte') then { default: PopComeca }}<PopComeca />{/await}{/if}
{#if pedidos.video}<pedidos.video />{/if}
{#each pedidos.receber ? [pedidos.receber] : [] as p (p)}{#await import('./pix/ReceberDe.svelte') then { default: ReceberDe }}<ReceberDe {p} onfecha={() => (pedidos.receber = null)} />{/await}{/each}
{#if Camada}<Camada />{/if}
{#if Faz}<Faz oncontinua={() => abre('busca')} />{/if}
{#if Encostados}<Encostados />{/if}
{#if comGota}{#await import('./assistente/Flutua.svelte') then { default: Flutua }}<Flutua />{/await}{/if}
{#if pop?.q === 'busca'}
  {#await import('./menu/Busca.svelte') then { default: Busca }}<Busca {telas} tela={atual?.raiz ?? ''} acoes={daBusca} de={pop.de} onfecha={() => pop?.q === 'busca' && (pop = null)} />{/await}
{:else if pop?.q === 'mais'}
  <Pop titulo="Mais telas" de={pop.de} largura={360} onfecha={() => pop?.q === 'mais' && (pop = null)}>
    {#snippet children(fecha)}
      {#each noMais as l, k (l.id)}
        {#if l.telas.length > 1 || naBarra.some((t) => l.telas[0]?.nome !== l.nome && t.nome === l.nome)}<h3 class="grupo">{l.nome}</h3>{/if}
        <div class="lista dois">{#each l.telas as t, i (t.raiz)}{const n = $derived(conta(t.raiz))}<button class="sobe" style:--i={i + k} data-foco={(!k && !i) || undefined} aria-current={aqui(t)} onclick={() => { fecha(); rota.vai(`/${t.raiz}`); }}><span class="cresce">{t.nome}</span>{#if n}<b class="n">{n}</b>{/if}</button>{/each}</div>
      {/each}
    {/snippet}
  </Pop>
{:else if pop?.q === 'lugar' && lugar}
  <Pop titulo={lugar.nome} de={pop.de} largura={300} onfecha={() => pop?.q === 'lugar' && (pop = null)}>
    {#snippet children(fecha)}
      <div class="lista">{#each lugar?.telas ?? [] as t, i (t.raiz)}<button class="sobe" style:--i={i} data-foco={t === atual || undefined} aria-current={aqui(t)} onclick={() => { fecha(); rota.vai(`/${t.raiz}`); }}>{t.nome}</button>{/each}</div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'perfil'}
  {const de = $derived(pop.de)}{#await import('./menu/Perfil.svelte') then { default: Perfil }}<Perfil {eu} {de} onfecha={() => pop?.q === 'perfil' && (pop = null)} oninstala={() => abre('instalar')} />{/await}
{:else if pop?.q === 'instalar'}{const de = $derived(pop.de)}{#await import('./menu/Instalar.svelte') then { default: Instalar }}<Instalar {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'ficha'}{const de = $derived(pop.de)}{#await import('./pecas/NovoPaciente.svelte') then { default: NovoPaciente }}
  <Pop capa="paciente" titulo={pal.bicho ? 'Novo animal' : 'Nova ficha'} sub={pal.bicho ? 'O nome do animal e o do tutor já bastam.' : 'O nome já basta para começar.'} tipo="centro" largura={440} {de} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<NovoPaciente onpronto={(p) => { fecha(); rota.vai(`/pacientes/${p.id}`); }} />{/snippet}
  </Pop>{/await}
{:else if pop?.q === 'agenda'}{const de = $derived(pop.de)}{#await import('./agenda/PopPapel.svelte') then { default: PopPapel }}<PopPapel {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'fichas'}{const de = $derived(pop.de)}{#await import('./pacientes/PopFichas.svelte') then { default: PopFichas }}<PopFichas {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'criar'}
  <Pop titulo="Criar" limpo largura={300} de={pop.de} onfecha={() => pop?.q === 'criar' && (pop = null)}>
    {#snippet children(fecha)}
      <div class="lista">
        {#each acoes as a, i (a.nome)}<button class="sobe" style:--i={i} data-foco={i === 0 || undefined} onclick={() => { fecha(); setTimeout(a.faz, 160); }}>{a.nome}</button>{/each}
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'sino'}
  <Pop titulo="Avisos" sub={agenda.chegadas.length ? 'Quem chegou desde que você abriu o sistema.' : ''} largura={360} de={pop.de} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      {#if comNovos.length || pedemIa.n}
        <div class="lista novos">
          {#if pedemIa.n}<button class="sobe" onclick={() => { fecha(); rota.vai('/interno/ia'); }}><span class="cresce corta">A IA pede o seu sim<small class="corta">O que ela quer mudar e ainda não mudou</small></span><b class="n">{pedemIa.n}</b></button>{/if}
          {#each comNovos as c, i (c.id)}<button class="sobe" style:--i={i} onclick={() => { fecha(); rota.vai(`/interno?c=${c.id}`); }}><span class="cresce corta">{conversas.nome(c)}<small class="corta">{c.ultimo?.texto ?? ''}</small></span><b class="n">{c.novos}</b></button>{/each}
        </div>
      {/if}
      {#if agenda.chegadas.length}
        <ul class="prox">
          {#each agenda.chegadas as c, i (c.id)}
            {const ficha = $derived(sessao.pode('VerFichaPaciente') ? agenda.comps.get(c.id)?.paciente.id : undefined)}
            <li class="linha sobe" style:--i={i}><button class="quem cresce" disabled={!ficha} onclick={() => { fecha(); rota.vai(`/pacientes/${ficha}`); }}><Rosto nome={c.nome} /><span><b>{c.nome}</b><small>Chegou às {horaDe(c.quando, sessao.fuso)}</small></span></button>
              <button class="bt solto so" aria-label="Tirar {c.nome} dos avisos" onclick={() => (agenda.chegadas = agenda.chegadas.filter((x) => x.id !== c.id))}><Icone nome="certo" /></button></li>
          {/each}
        </ul>
        <button class="bt todo" style:margin-top="12px" onclick={() => { agenda.chegadas = []; fecha(); }}>Já vi todos</button>
      {:else if !comNovos.length && !pedemIa.n}<p class="apoio">Nenhum aviso agora. Quando alguém chegar, aparece aqui.</p>{/if}
    {/snippet}
  </Pop>
{/if}

<style>
  .so-leitura {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 24px;
    background: var(--atencao-suave);
    color: var(--atencao);
    font-weight: 600;
  }
  .so-leitura .bt {
    flex: none;
    color: var(--tinta);
  }
  @media (max-width: 900px) {
    .so-leitura {
      flex-wrap: wrap;
      padding-inline: 16px;
    }
    .so-leitura .cresce {
      min-width: 230px;
    }
  }
  .recado {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 6px 24px;
    background: var(--suave);
  }
  .recado b {
    font-weight: 600;
  }
  .pula {
    position: fixed;
    left: 12px;
    top: -60px;
    z-index: 40;
    padding: 10px 16px;
    border-radius: var(--r);
    background: var(--tinta);
    color: var(--papel);
    font-weight: 600;
  }
  .pula:focus {
    top: 12px;
  }
  .moldura {
    display: grid;
    grid-template: 60px minmax(0, 1fr) / 204px minmax(0, 1fr);
    min-height: 100dvh;
  }
  .n {
    display: grid;
    place-items: center;
    min-width: 19px;
    height: 19px;
    padding: 0 5px;
    border-radius: 6px;
    background: var(--bandeja);
    color: var(--tinta-2);
    font-size: 11.5px;
    font-weight: 600;
  }
  .vagas {
    gap: 7px;
  }
  .prox b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .cabeca {
    position: sticky;
    top: 0;
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 60px;
    padding: 0 24px;
    border-bottom: 1px solid var(--linha);
    background: var(--papel);
  }
  .onde {
    display: flex;
    align-items: center;
    gap: 5px;
    margin-right: auto;
    min-width: 0;
    color: var(--tinta-3);
    font-size: 15px;
    white-space: nowrap;
  }
  .onde a:hover {
    color: var(--tinta);
  }
  .onde b {
    color: var(--tinta);
    font-weight: 600;
    letter-spacing: -0.014em;
  }
  .irmas {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
    min-height: var(--alvo);
    margin-left: -8px;
    padding: 0 4px 0 8px;
    border-radius: var(--r);
  }
  .irmas:hover {
    background: var(--nevoa);
  }
  .grupo {
    margin: 14px 0 2px;
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 500;
  }
  .lista [aria-current] {
    box-shadow: inset 2px 0 var(--ambar);
    border-radius: 2px;
  }
  .busca {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 260px;
    min-height: var(--alvo);
    padding: 0 7px 0 10px;
    border-radius: var(--r);
    background: var(--bandeja);
    color: var(--tinta-2);
    font-size: 13.5px;
    transition: background-color 140ms;
  }
  .busca:hover {
    background: var(--linha);
  }
  kbd {
    padding: 2px 6px;
    border: 1px solid var(--linha-forte);
    border-radius: 5px;
    background: var(--papel);
    color: var(--tinta-2);
    font: 500 11px Inter, sans-serif;
  }
  .sino {
    position: relative;
  }
  .sino b {
    position: absolute;
    left: calc(50% + 1px);
    top: calc(50% - 17px);
    display: grid;
    place-items: center;
    min-width: 9px;
    height: 17px;
    padding: 0 4px;
    border: 2px solid var(--papel);
    border-radius: 999px;
    box-sizing: content-box;
    background: var(--ambar);
    font-size: 11px;
    animation: pulo 480ms var(--curva);
    color: var(--sobre-cor);
  }
  @keyframes pulo {
    from {
      transform: scale(0.2);
    }
    55% {
      transform: scale(1.25);
    }
  }
  .prox {
    display: grid;
    gap: 10px;
    margin-top: 12px;
  }
  /* O nome de quem chegou abre a ficha. */
  .quem {
    display: flex;
    align-items: center;
    gap: 11px;
    min-width: 0;
    min-height: var(--alvo);
    border-radius: var(--r);
    color: inherit;
    text-align: left;
  }
  .quem:enabled:hover {
    background: var(--nevoa);
  }
  .lista {
    margin: 2px -10px -10px;
  }
  .lista button {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    min-height: max(40px, var(--alvo));
    padding: 0 11px;
    border-radius: var(--r);
    font-weight: 550;
  }
  .lista button :global(svg) {
    color: var(--tinta-3);
  }
  .dois {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    margin-bottom: 0;
  }
  .novos {
    margin: 0 -10px 10px;
  }
  .lista button span {
    text-align: left;
  }
  .lista button small {
    font-weight: 400;
  }
  .lista button:hover {
    background: var(--nevoa);
  }
  main {
    min-width: 0;
    outline: none;
  }
  /* No fim da página, o último botão sobe acima da gota do canto. */
  .folga {
    padding-bottom: 62px;
  }
  @media (min-width: 901px) {
    .folga.grade {
      padding-bottom: 0;
    }
  }
  .barra {
    display: none;
  }
  @media (max-width: 900px) {
    /* A parte aberta já aparece logo embaixo, no seletor da casa. */
    .onde a ~ :global(*) {
      display: none;
    }
    .onde a {
      color: var(--tinta);
      font-weight: 600;
    }
    /* Com a vaga aberta ao lado, o nome da tela é que cede. A linha tem a altura do dedo. */
    .onde > * {
      overflow: hidden;
      line-height: var(--alvo);
      text-overflow: ellipsis;
    }
    .moldura {
      display: block;
      padding-bottom: calc(56px + env(safe-area-inset-bottom));
    }
    .recado {
      padding: 6px 8px 6px 16px;
    }
    .cabeca {
      height: 54px;
      padding: 0 12px 4px 16px;
    }
    .cabeca .busca,
    .cabeca .criar {
      display: none;
    }
    .barra {
      position: fixed;
      inset: auto 0 0;
      z-index: 10;
      display: flex;
      padding: 3px 4px env(safe-area-inset-bottom);
      border-top: 1px solid var(--linha);
      background: var(--papel);
    }
    .barra > * {
      position: relative;
      /* Nome comprido ganha mais lugar que o curto: no de 390 px, partes iguais encostavam um no outro. */
      flex: 1 1 auto;
      padding: 0 2px;
      display: grid;
      justify-items: center;
      align-content: center;
      gap: 3px;
      min-height: 50px;
      min-width: 44px;
      color: var(--tinta-3);
      font-size: 12.5px;
      font-weight: 550;
    }
    .barra [aria-current] {
      color: var(--tinta);
      font-weight: 650;
    }
    .barra [aria-current]::before {
      content: '';
      position: absolute;
      top: -4px;
      width: 100%;
      max-width: 44px;
      height: 3px;
      border-radius: 2px;
      background: var(--ambar);
    }
    .barra .n {
      position: absolute;
      top: 2px;
      right: -2px;
      min-width: 16px;
      height: 16px;
      padding: 0 4px;
      font-size: 11px;
    }
  }
  /* Com o teclado aberto sobra meia tela: quem escreve fica com ela inteira. */
  @media (max-width: 900px) and (max-height: 600px) {
    :global(body:has(textarea:focus, input:focus:not([type='checkbox'], [type='radio'], [type='range']))) .barra {
      display: none;
    }
  }
  @media print {
    .moldura,
    main {
      display: block;
      min-height: 0;
      padding: 0;
    }
  }
  /* No bolso pequeno, a vaga e o desfazer apertam o respiro para o nome da tela caber. */
  @media (max-width: 360px) {
    .cabeca .vagas,
    .cabeca .voltar {
      padding-inline: 6px;
    }
  }
</style>
