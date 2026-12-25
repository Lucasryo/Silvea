<script lang="ts">
  import { pal } from './areas/palavras.svelte';
  import type { Component, Snippet } from 'svelte';
  import { agenda } from './agenda/estado.svelte';
  import { vagas } from './agenda/vagas.svelte';
  import { liga, rota } from './nucleo/rota.svelte';
  import { ajuda } from './nucleo/ajuda.svelte';
  import { pede, recado } from './nucleo/api';
  import { app } from './nucleo/app.svelte';
  import { avisos } from './nucleo/avisos.svelte';
  import { conversas } from './nucleo/conversas.svelte';
  import { pedidos } from './nucleo/pedidos.svelte';
  import { pedindo } from './faz/estado.svelte';
  import { decideIa, pedemIa } from './ligacoes/decide.svelte';
  import { comunicados } from './nucleo/comunicados.svelte';
  import { sessao } from './nucleo/sessao.svelte';
  import type { Tela } from './nucleo/telas';
  import { horaDe } from './nucleo/tempo';
  import { dizPrazo, plural, primeiro } from './nucleo/texto';
  import type { Clinica, Eu } from './nucleo/tipos';
  import { passos } from './desfazer/passos.svelte';
  import type { Acao } from './menu/Busca.svelte';
  import Espia from './pecas/Espia.svelte';
  import { noAndroid } from './nucleo/noapp';
  import Logo from './pecas/Logo.svelte';
  import Icone from './pecas/Icone.svelte';
  import { origemDe, type Origem } from './pecas/lugar';
  import { seguraFoco } from './pecas/foco';
  import Pop from './pecas/Pop.svelte';
  import Rosto from './pecas/Rosto.svelte';
  import Vazio from './pecas/Vazio.svelte';

  const { telas, atual, eu, clinica }: { telas: Tela[]; atual: Tela | undefined; eu: Eu; clinica: Clinica } = $props();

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
      },
      () => (falhou = t === atual),
    );
  });
  $effect(() => {
    if (!sessao.pode('VerAgenda')) return;
    agenda.liga();
    return () => agenda.desliga();
  });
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

  let pop = $state<{ q: 'mais' | 'busca' | 'criar' | 'sino' | 'perfil' | 'instalar' | 'ficha' | 'agenda' | 'fichas'; de?: Origem } | null>(null);
  const abre = (q: NonNullable<typeof pop>['q'], e?: Event): void => void (pop = { q, ...(e && { de: origemDe(e) }) });

  const meu = $derived(eu.usuario.profissional_id);
  const hoje = $derived(agenda.doDia(sessao.hoje));
  const esperando = $derived(hoje.filter((c) => c.situacao === 'chegou' && (!meu || c.profissional_id === meu)));
  const proximos = $derived(hoje.filter((c) => (c.situacao === 'chegou' || c.situacao === 'confirmado' || c.situacao === 'marcado') && (!meu || c.profissional_id === meu)).slice(0, 3));
  const conta = (r: string): number => (r === 'agenda' && !meu ? esperando.length : r === 'atendimento' && meu ? esperando.length : r === 'interno' ? conversas.novos : 0);
  const comNovos = $derived((conversas.canais ?? []).filter((c) => c.novos && c.id !== conversas.aberta));
  const sinos = $derived(agenda.chegadas.length + comNovos.length + (pedemIa.n ? 1 : 0));

  const acoes = $derived<Acao[]>([
    ...(sessao.pode('EditarAgenda') ? [{ nome: 'Novo agendamento', faz: () => { pedidos.marcar = { paciente: null }; rota.vai('/agenda'); } }] : []),
    ...(sessao.pode('EditarPaciente') ? [{ nome: `Nova ficha de ${pal.um}`, faz: () => abre('ficha') }] : []),
    ...(sessao.pode('Prescrever') && sessao.sistema.receita ? [{ nome: 'Nova receita', faz: () => { pedidos.receita = null; rota.vai('/receita'); } }] : []),
    ...(sessao.pode('Prescrever') && sessao.sistema.cuidado ? [{ nome: 'Nova prescrição', faz: () => rota.vai('/prescricao') }] : []),
    ...(sessao.pode('EditarAgenda') ? [{ nome: 'Fechar o dia', faz: () => { pedidos.fecha = true; rota.vai('/'); } }] : []),
    ...(sessao.pode('VerAgenda') ? [{ nome: 'Imprimir a agenda', faz: () => abre('agenda') }] : []),
    ...(sessao.pode('VerFichaPaciente') ? [{ nome: 'Imprimir fichas em branco', faz: () => abre('fichas') }] : []),
  ]);
  /** Pedir ajuda não é criar nada: fica só na busca, com os outros verbos. */
  const daBusca = $derived<Acao[]>([...acoes, { nome: 'Pedir ajuda à Silvea', faz: () => ajuda.abre() }, ...(app.jeito ? [{ nome: 'Instalar a Silvea neste aparelho', faz: () => abre('instalar') }] : [])]);
  const busca = $derived(sessao.tem('busca_geral'));
  /** No celular cabem poucos: o que passar vai para Mais, para o alvo não encolher. */
  const noMenu = $derived(telas.filter((t) => t.dentro === undefined));
  const aqui = (t: Tela): 'page' | undefined => (t === atual || (atual?.dentro && atual.dentro === t.raiz) ? 'page' : undefined);
  const SECOES = ['', 'Clínica', 'Dinheiro', 'Gestão'] as const;
  const secoes = $derived(SECOES.map((s) => ({ s, itens: noMenu.filter((t) => (t.secao ?? '') === s) })).filter((x) => x.itens.length));
  const mae = $derived(atual?.dentro ? telas.find((t) => t.raiz === atual.dentro) : undefined);
  const naBarra = $derived(noMenu.length > 4 ? noMenu.slice(0, 3) : noMenu);
  const resto = $derived(noMenu.slice(naBarra.length));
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
  /** Quem cuida do sistema viu que o teste está no fim. Sem isso, ninguém da Silvea pode deixar a clínica só para leitura. */
  async function viuPrazo(): Promise<void> {
    try {
      await pede('POST', '/teste/visto');
      if (sessao.eu?.teste) sessao.eu = { ...sessao.eu, teste: { ...sessao.eu.teste, avisada: true } };
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  $effect(() => comunicados.liga());
  $effect(() => (decideIa() ? pedemIa.liga() : undefined));
  // O desfazer vale no sistema inteiro. A gaveta e o cartão dele só carregam quando alguém pede.
  $effect(() => passos.liga());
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

<svelte:window onkeydown={tecla} />
<a class="pula" href="#tela">Pular para a tela</a>
<div class="moldura">
  <nav class="menu sem-papel" aria-label="Menu">
    <a class="marca" href="/{noMenu[0]?.raiz ?? ''}" {@attach liga} aria-label="Silvea"><Logo t={22} /></a>
    <p class="casa corta" title={clinica.nome}><span class="corta">{clinica.nome}</span></p>
    <div class="indice">
      {#each secoes as g (g.s)}
        {#if g.s}<h2>{g.s === 'Clínica' && sessao.areas.length < 2 ? sessao.sistema.nome : g.s}</h2>{/if}
        <ul>
          {#each g.itens as t (t.raiz)}
            {const n = $derived(conta(t.raiz))}
            <li>
              <Espia>
                <a href="/{t.raiz}" {@attach liga} aria-current={aqui(t)}>
                  <span class="cresce">{t.nome}</span>{#if n}<b class="n" aria-label={t.raiz === 'interno' ? plural(n, 'recado novo', 'recados novos') : `${plural(n, 'pessoa', 'pessoas')} ${pal.espera}`}>{n}</b>{/if}
                </a>
                {#snippet cartao()}
                  {#if t.raiz === 'agenda' || t.raiz === 'atendimento'}
                    <h3>{esperando[0] ? `${primeiro(esperando[0].paciente.nome)} já está ${pal.espera}` : proximos[0] ? `${primeiro(proximos[0].paciente.nome)} é a próxima pessoa` : 'Ninguém esperando'}</h3>
                    <ul class="prox">
                      {#each proximos as c, i (c.id)}<li class="linha sobe" style:--i={i}><Rosto nome={c.paciente.nome} t={30} /><span><b>{c.paciente.nome}</b><small>{horaDe(c.inicio, sessao.fuso)}, {c.situacao === 'chegou' ? 'já chegou' : c.situacao === 'confirmado' ? 'confirmou' : 'a confirmar'}</small></span></li>{/each}
                    </ul>
                  {:else}<h3>{t.nome}</h3><p class="apoio">{t.diz ?? 'Escreva como fala, e a dose, as vezes e os dias se arrumam sozinhos.'}</p>{/if}
                {/snippet}
              </Espia>
            </li>
          {/each}
        </ul>
      {/each}
    </div>
    {#if eu.teste && !clinica.suspensa}<p class="teste">Teste, {dizPrazo(eu.teste.dias)}</p>{/if}
    <button class="eu" onclick={(e) => abre('perfil', e)}>
      <Rosto nome={eu.usuario.nome} t={32} vivo={sessao.ligado} /><span class="cresce"><b class="corta">{eu.usuario.nome}</b><small>{sessao.ligado ? 'Ao vivo' : 'Reconectando'}</small></span>
    </button>
  </nav>

  <header class="cabeca sem-papel">
    <p class="onde">{#if mae}<a class="dedo" href="/{mae.raiz}" {@attach liga}>{mae.nome}</a><Icone nome="dir" />{/if}<b>{atual?.nome ?? ''}</b></p>
    {#if busca}<button class="busca" onclick={(e) => abre('busca', e)}><Icone nome="busca" /><span class="cresce">Buscar ou fazer</span><kbd>Ctrl K</kbd></button>{/if}
    {#if vagas.itens.length}<button class="bt surge vagas" data-vagas title="Horários que abriram e ninguém preencheu ainda" onclick={(e) => (vagas.pop = { id: null, de: origemDe(e) })}>{vagas.itens.length === 1 ? 'Vaga' : 'Vagas'}<b class="n">{vagas.itens.length}</b></button>{/if}
    <button class="bt solto voltar" title="Tudo que foi feito, com volta. Ctrl Z desfaz o último passo" onclick={(e) => (passos.historia = { de: origemDe(e) })}>Desfazer</button>
    <button class="bt solto so sino" aria-label={sinos ? `Avisos: ${sinos}` : 'Avisos'} onclick={(e) => abre('sino', e)}><Icone nome="sino" />{#if sinos}<b>{sinos}</b>{/if}</button>
    {#if acoes.length}<button class="bt criar" onclick={(e) => abre('criar', e)}>Criar</button>{/if}
  </header>

  <main id="tela" tabindex="-1" {@attach seguraFoco}>
    {#each comunicados.itens as c (c.id)}<p class="recado sem-papel surge" role="status"><b>Silvea</b><span class="cresce">{c.texto}</span><button class="bt solto" onclick={() => comunicados.vi(c.id)}>Entendi</button></p>{/each}
    {#if app.nova}<p class="recado sem-papel surge" role="status"><span class="cresce">Há uma versão nova da Silvea. Atualize quando terminar o que está fazendo.</span><button class="bt solto" onclick={() => location.reload()}>Atualizar</button></p>
    {:else if app.convida}<p class="recado sem-papel surge"><span class="cresce">Deixe a Silvea na tela inicial do celular, com ícone e tela cheia.</span><button class="bt solto" onclick={(e) => abre('instalar', e)}>Ver como</button><button class="bt solto so" aria-label="Agora não" onclick={() => app.dispensa()}><Icone nome="x" /></button></p>{/if}
    {#if eu.teste?.perto && !eu.teste.avisada && !clinica.suspensa}<p class="recado sem-papel surge" role="status"><span class="cresce"><b>O teste {dizPrazo(eu.teste.dias)}.</b> Nada se apaga e nada é cobrado sozinho. Quer seguir, ou levar os seus dados? Fale com a Silvea.</span><button class="bt solto" onclick={(e) => ajuda.abre({ assunto: 'O fim do teste', de: origemDe(e) })}>Falar</button><button class="bt solto" onclick={viuPrazo}>Entendi</button></p>{/if}
    {#if clinica.suspensa}<p class="so-leitura sem-papel" role="status">A clínica está só para leitura. Nada se perdeu: dá para ler, imprimir e baixar.</p>{/if}
    {#if falhou}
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
{#if pedidos.video}<pedidos.video />{/if}
{#if Camada}<Camada />{/if}
{#if Faz}<Faz oncontinua={() => abre('busca')} />{/if}
{#if Encostados}<Encostados />{/if}
{#if pop?.q === 'busca'}
  {#await import('./menu/Busca.svelte') then { default: Busca }}<Busca {telas} tela={atual?.raiz ?? ''} acoes={daBusca} de={pop.de} onfecha={() => pop?.q === 'busca' && (pop = null)} />{/await}
{:else if pop?.q === 'mais'}
  <Pop titulo="Mais telas" de={pop.de} largura={320} onfecha={() => pop?.q === 'mais' && (pop = null)}>
    {#snippet children(fecha)}
      <div class="lista">{#each resto as t, i (t.raiz)}<button class="sobe" style:--i={i} data-foco={i === 0 || undefined} onclick={() => { fecha(); rota.vai(`/${t.raiz}`); }}>{t.nome}</button>{/each}</div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'perfil'}
  {const de = $derived(pop.de)}{#await import('./menu/Perfil.svelte') then { default: Perfil }}<Perfil {eu} {de} onfecha={() => pop?.q === 'perfil' && (pop = null)} oninstala={() => abre('instalar')} />{/await}
{:else if pop?.q === 'instalar'}{const de = $derived(pop.de)}{#await import('./menu/Instalar.svelte') then { default: Instalar }}<Instalar {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'ficha'}{const de = $derived(pop.de)}{#await import('./pecas/NovoPaciente.svelte') then { default: NovoPaciente }}
  <Pop titulo="Ficha nova" sub="O nome já basta para começar." tipo="centro" largura={440} {de} onfecha={() => (pop = null)}>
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
            <li class="linha sobe" style:--i={i}><Rosto nome={c.nome} /><span class="cresce"><b>{c.nome}</b><small>Chegou às {horaDe(c.quando, sessao.fuso)}</small></span>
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
    grid-template: 60px minmax(0, 1fr) / 224px minmax(0, 1fr);
    min-height: 100dvh;
  }
  .menu {
    grid-row: 1 / 3;
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    height: 100dvh;
    border-right: 1px solid var(--linha);
  }
  .marca {
    display: flex;
    align-items: center;
    flex: none;
    height: 60px;
    padding: 0 20px;
    border-bottom: 1px solid var(--linha);
  }
  .casa {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 38px;
    flex: none;
    margin: 12px 12px 0;
    padding: 0 11px;
    font-size: 13.5px;
    font-weight: 600;
  }
  .indice {
    flex: 1;
    min-height: 0;
    padding: 8px 12px 16px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--linha-forte) transparent;
  }
  .indice h2 {
    padding: 14px 11px 5px;
    color: var(--tinta-3);
    font-size: 11.5px;
    font-weight: 550;
    letter-spacing: 0;
  }
  .indice a {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    padding: 0 11px;
    border-radius: var(--r);
    color: var(--tinta-2);
    font-size: 13.5px;
    font-weight: 500;
    transition: color 140ms, background-color 140ms;
  }
  .indice a:hover {
    background: var(--nevoa);
    color: var(--tinta);
  }
  .indice a[aria-current] {
    color: var(--tinta);
    font-weight: 600;
  }
  .indice a[aria-current] :global(svg) {
    color: var(--tinta);
  }
  /* Onde você está: um fio de âmbar, não uma mancha. */
  .indice a[aria-current]::before {
    content: '';
    position: absolute;
    left: -12px;
    top: 50%;
    width: 3px;
    height: 16px;
    border-radius: 0 3px 3px 0;
    background: var(--ambar);
    translate: 0 -50%;
    animation: cresce 260ms var(--curva);
  }
  @keyframes cresce {
    from {
      height: 0;
    }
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
  .teste {
    flex: none;
    padding: 9px 18px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .vagas {
    gap: 7px;
  }
  .eu {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
    min-height: 58px;
    padding: 8px 18px;
    border-top: 1px solid var(--linha);
    font-size: 13px;
  }
  .eu:hover {
    background: var(--nevoa);
  }
  .eu b,
  .prox b {
    display: block;
    font-weight: 600;
  }
  .eu span {
    min-width: 0;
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
    .menu {
      display: none;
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
