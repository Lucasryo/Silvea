<script lang="ts">
  import { onDestroy } from 'svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { tamanho } from '../nucleo/envio';
  import Desfazer from '../pecas/Desfazer.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Amanha from './Amanha.svelte';
  import { Chega, doCampo, doSolto } from './chega.svelte';
  import GotaLe from './GotaLe.svelte';
  import Parecidas from './Parecidas.svelte';
  import { caladas, comAndamento, conta, dizFalta, duvidas, faltaDizer, outrasDe, entram, foi, GUIAS, mil, nivel, nomeDoArquivo, parece, quantas, resumo, trabalhando, vaoEntrar, type Andamento, type Curta, type Ditas, type Etapa, type Mudanca, type Parte } from './mudanca';

  /**
   * A mudança de um sistema para o outro. A pessoa solta o que tem, a gota lê, e a clínica dela vai se montando ao lado.
   * Nada entra antes do sim, e tudo sai num passo. Quem fecha a janela volta exatamente aqui.
   */
  const { id: pedida, volta = '' }: { id: Id | null; volta?: string } = $props();
  let m = $state.raw<Mudanca | null>(null);
  let erro = $state('');
  let sobre = $state(false);
  let indo = $state(false);
  let caem = $state.raw<{ k: number; nome: string }[]>([]);
  let campo = $state<HTMLInputElement>();
  let pasta = $state<HTMLInputElement>();
  let fonte = $state('');
  let mandando = $state(false);
  type Aberto = { q: 'guia' | 'carta' | 'volta' | 'larga'; de: Origem } | { q: 'parte'; p: Id; de: Origem } | { q: 'profissional' | 'tipo'; nome: string; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (): void => void (pop = null);
  const chega = new Chega(() => m!.id);
  let t: ReturnType<typeof setTimeout> | undefined;
  let vivo = true;
  let k = 0;
  /** Os nomes e os horários que vão entrando se refazem de cinco em cinco segundos. */
  const TUDO = 5000;
  let inteira = 0;
  onDestroy(() => {
    vivo = false;
    clearTimeout(t);
    chega.para();
  });
  const anda = $derived(Boolean(m && trabalhando(m.situacao)));
  const ds = $derived(m ? duvidas(m) : []);
  let ditas = $state.raw<Ditas>({ todas: null, uma: {} });
  const falta = $derived(faltaDizer(m?.parecidas, ditas));
  /** Colunas sem resposta: entram guardadas, e só quem vê prontuário lê. */
  const guardadas = $derived(m?.partes.reduce((n, p) => n + caladas(p), 0) ?? 0);
  const novas = $derived(m?.partes.reduce((n, p) => n + vaoEntrar(p), 0) ?? 0);
  const vem = $derived(m ? resumo(m.partes.map((p) => ({ tipo: p.tipo, n: conta(p, 'nova') }))) : []);
  const completa = $derived(m?.partes.reduce((n, p) => n + conta(p, 'completa'), 0) ?? 0);
  const fica = $derived(m?.partes.reduce((n, p) => n + conta(p, 'erro'), 0) ?? 0);
  const recusados = $derived(m?.arquivos.filter((a) => a.situacao === 'recusado') ?? []);
  const deFora = $derived(m?.arquivos.filter((a) => !a.de_id) ?? []);
  const cheia = $derived(m ? nivel(m, mandando ? chega.parte : null) : 0);
  const vazia = $derived(Boolean(m && m.situacao === 'chegando' && !deFora.length && !mandando));
  const TITULO: Partial<Record<Etapa, string>> = { lendo: 'Lendo o que você trouxe', conferindo: 'Conferindo cada linha', entrando: 'Trazendo para a clínica', provando: 'Abrindo tudo de novo para conferir', desfazendo: 'Tirando o que entrou' };

  function chegou(n: Mudanca, tudo = true): void {
    const antes = m?.situacao;
    if (tudo) inteira = Date.now();
    m = n;
    clearTimeout(t);
    if (!fonte) fonte = n.fonte === 'Sistema antigo' ? '' : n.fonte;
    if (trabalhando(n.situacao)) {
      if (vivo) t = setTimeout(() => void olha(), document.hidden ? 4000 : 1000);
    } else if (antes === 'provando' || antes === 'entrando') {
      // A prova começa pelo começo, mesmo para quem estava olhando o fim da lista.
      scrollTo({ top: 0 });
      festa.mostra('A mudança está feita', 'Confira a prova. Se algo estiver errado, tudo sai num passo.');
    }
  }
  async function busca(): Promise<void> {
    const qual = m?.id ?? pedida;
    try {
      const n = qual ? await le<Mudanca>(`/mudancas/${qual}`) : await pede<Mudanca>('POST', '/mudancas', {});
      if (vivo) chegou(n);
      erro = '';
    } catch (e) {
      falhou(e);
    }
  }
  function falhou(e: unknown): void {
    erro = recado(e);
    if (vivo && m && trabalhando(m.situacao)) t = setTimeout(() => void busca(), 3000);
  }
  /** Enquanto trabalha, vem só o quanto andou. Tudo de novo quando muda algo além disso. */
  async function olha(): Promise<void> {
    if (!m || Date.now() - inteira >= TUDO) return busca();
    try {
      const a = await le<Andamento>(`/mudancas/${m.id}?andamento=true`);
      if (!vivo || !m) return;
      const n = comAndamento(m, a);
      if (!n) return await busca();
      chegou(n, false);
      erro = '';
    } catch (e) {
      falhou(e);
    }
  }
  /** Sem nada aberto, mostra a última que terminou: é a prova dela que a pessoa procura. */
  async function comeca(): Promise<void> {
    if (!pedida && rota.parametros.get('nova') === null) {
      const l = await le<{ itens: Curta[] }>('/mudancas').catch(() => null);
      const u = l?.itens[0];
      if (u && u.situacao !== 'desfeita') return rota.vai(`/importar/mudanca/${u.id}${volta ? `?volta=${volta}` : ''}`, true);
    }
    await busca();
    if (!pedida && m) rota.vai(`/importar/mudanca/${m.id}${volta ? `?volta=${volta}` : ''}`, true);
  }
  void comeca();

  async function age(rotaDele: string, corpo: object = {}, metodo: 'POST' | 'PATCH' = 'POST'): Promise<void> {
    indo = true;
    erro = '';
    try {
      chegou(await pede<Mudanca>(metodo, `/mudancas/${m!.id}/${rotaDele}`, { versao: m!.versao, ...corpo }));
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'passo_errado')) await busca();
      throw e;
    } finally {
      indo = false;
    }
  }
  const tenta = (f: Promise<void>): Promise<void> => f.catch((e: unknown) => void (erro = recado(e)));
  async function solta(l: { caminho: string; f: File }[]): Promise<void> {
    sobre = false;
    if (!l.length || !m || mandando || !['chegando', 'conferida'].includes(m.situacao)) return;
    mandando = true;
    erro = '';
    caem = l.slice(0, 8).map((x) => ({ k: k++, nome: nomeDoArquivo(x.caminho) }));
    try {
      await chega.manda(l);
      if (chega.erro) erro = chega.erro;
      else if (vivo) {
        // Tudo aqui: a leitura começa sozinha. Ler não grava nada na clínica.
        await busca();
        await age('ler');
      }
    } catch (e) {
      erro = recado(e);
      await busca();
    }
    mandando = false;
    chega.total = chega.foi = 0;
  }
  async function guardaFonte(nome: string): Promise<void> {
    fonte = nome;
    if (nome.trim().length < 2) return;
    await tenta(pede<Mudanca>('POST', '/mudancas', { fonte: nome.trim() }).then((n) => void (n.id === m?.id && (m = n))));
  }
  async function larga(): Promise<void> {
    await pede('DELETE', `/mudancas/${m!.id}`);
    avisos.mostra('Os arquivos foram apagados. Nada tinha entrado.');
    m = null;
    rota.vai('/importar');
  }
  const abre = (p: Parte, e: Event): void => void (pop = { q: 'parte', p: p.id, de: origemDe(e) });
  /** A Silvea nunca solta em cima do navegador e abre o arquivo: fora do lugar, não faz nada. */
  const naJanela = (e: DragEvent): void => {
    if (!e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    sobre = e.type === 'dragover';
  };
</script>

<svelte:window ondragover={naJanela} ondragleave={(e) => !e.relatedTarget && (sobre = false)} ondrop={(e) => { naJanela(e); if (e.dataTransfer) void doSolto(e.dataTransfer).then(solta, () => (erro = 'Não consegui abrir o que você soltou. Escolha pelo botão.')); }} onbeforeunload={(e) => mandando && e.preventDefault()} />

{#snippet escolhe(forte: boolean)}<button class={['bt', { tinta: forte }]} disabled={mandando || indo} onclick={() => campo?.click()}>Escolher arquivos</button><button class="bt" disabled={mandando || indo} onclick={() => pasta?.click()}>Escolher uma pasta</button>{/snippet}

{#if m}
  <div class={['palco', { sozinho: vazia }]}>
    <div class="lado">
      {#if vazia}
        <section class={['cena', { sobre }]} aria-labelledby="mud">
          <GotaLe nivel={0.12} viva={sobre} {caem} t={150} />
          <h2 id="mud">{sobre ? 'Pode soltar' : 'Solte aqui o que o sistema antigo exportou'}</h2>
          <p>Do jeito que veio: ZIP, planilhas, pastas de fotos e PDF, agenda do Google, contatos. Eu descubro o que é cada coisa, mostro, e só entra quando você disser sim.</p>
          <div class="linha quebra">{@render escolhe(true)}</div>
          <p class="miudo">Até 10 GB. Os arquivos ficam só na sua clínica e se apagam depois de entrar.</p>
        </section>
        <section class="de">
          <label class="campo cresce"><span>De qual sistema você vem?</span><input class="entrada" list="fontes" maxlength="60" placeholder="O nome dele" bind:value={fonte} onchange={() => guardaFonte(fonte)} /><datalist id="fontes">{#each GUIAS as g (g.nome)}<option value={g.nome}></option>{/each}</datalist></label>
          <button class="bt" onclick={(e) => (pop = { q: 'guia', de: origemDe(e) })}>Como pedir o arquivo</button>
        </section>
      {:else if m.situacao === 'pronta'}
        {#await import('./Provada.svelte')}<Osso n={6} />{:then { default: Provada }}<Provada id={m.id} onparte={(p, de) => (pop = { q: 'parte', p, de })} />{/await}
      {:else if m.situacao === 'desfeita'}
        <section class="cena"><GotaLe nivel={0} t={96} /><h2>Esta mudança foi desfeita</h2><p>O que entrou saiu. Quem alguém já tinha mexido continua na clínica.</p><button class="bt tinta" onclick={() => { rota.vai('/importar/mudanca?nova'); }}>Começar outra</button></section>
      {:else}
        <section class={['topo-dela', { sobre }]} aria-live="polite">
          <GotaLe nivel={cheia} viva={anda || mandando} {caem} t={92} />
          <div class="cresce">
            {#if mandando || m.situacao === 'chegando'}
              <h2>{mandando ? 'Recebendo os seus arquivos' : 'O envio parou no meio'}</h2>
              <p>{#if mandando}{tamanho(chega.foi)} de {tamanho(chega.total)}. Deixe esta página aberta até terminar.{:else}Solte os mesmos arquivos outra vez: continua de onde parou, sem mandar tudo de novo.{/if}</p>
              {#if !mandando}<div class="linha quebra">{@render escolhe(true)}{#if m.contas_arquivos.lidos || deFora.every((a) => a.recebido >= a.tamanho)}<button class="bt" disabled={indo} onclick={() => tenta(age('ler'))}>Ler o que já chegou</button>{/if}</div>{/if}
            {:else if anda}<h2>{TITULO[m.situacao]}</h2><p>Pode sair desta tela: continua sozinho, sem atrapalhar quem atende.</p>
            {:else}
              <h2>{ds.length ? (ds.length === 1 ? 'Só falta uma resposta sua' : `Faltam ${ds.length} respostas suas`) : novas ? 'Entendi tudo. É só trazer' : 'Nada novo nestes arquivos'}</h2>
              <p>{vem.length ? entram(vem) : completa ? '' : 'O que veio já está na clínica ou não deu para ler.'} {completa ? `${plural(completa, 'registro que já está aqui ganha', 'registros que já estão aqui ganham')} só o que faltar.` : ''}</p>
            {/if}
          </div>
        </section>

        {#if m.situacao === 'conferida' && ds.length}
          <ul class="duvidas" aria-label="O que preciso saber">{#each ds.slice(0, 12) as d, i (d.q === 'parte' ? d.p.id : d.q + d.n.nome)}<li class="sobe" style:--i={i}>
            {#if d.q === 'parte'}<button onclick={(e) => abre(d.p, e)}><b>{d.diz}</b><small class="corta">{nomeDoArquivo(d.p.arquivo)}, {mil(d.p.total)} {d.p.total === 1 ? 'linha' : 'linhas'}</small></button>
            {:else}<button onclick={(e) => (pop = { q: d.q, nome: d.n.nome, de: origemDe(e) })}><b>{d.q === 'tipo' ? `“${d.n.nome}” é qual atendimento?` : `Quem é “${d.n.nome}”?`}</b><small>{quantas(d.n.quantas, 'agenda')}</small></button>{/if}</li>{/each}</ul>
        {/if}

        {#if m.situacao === 'conferida' && m.parecidas.quantas}<Parecidas de={m.parecidas} resposta={ditas} onmuda={(r) => (ditas = r)} />{/if}

        {#if m.partes.length}
          <ul class="partes" aria-label="O que cada arquivo é">{#each m.partes as p, i (p.id)}
            <li class="sobe" style:--i={Math.min(i, 8)}><button class="carta" onclick={(e) => abre(p, e)}>
              <span class="num">{mil(p.total)}</span><b>{p.nome}</b><small class="corta">{p.folha === 'agenda' ? 'Vieram da agenda' : nomeDoArquivo(p.arquivo) + (p.folha ? `, ${p.folha}` : '')}</small>
              <span class={['certeza', { baixa: p.certeza < 60 && p.folha !== 'agenda' && p.tipo !== 'arquivos' }]}>{p.tipo === 'arquivos' ? 'Ligados ao paciente pelo nome' : parece(p)}</span>
              {#if m.situacao === 'conferida'}<span class="vira">{conta(p, 'nova') ? `${mil(conta(p, 'nova'))} vão entrar` : conta(p, 'completa') ? '' : 'nada novo'}{conta(p, 'completa') ? `${conta(p, 'nova') ? ', ' : ''}${mil(conta(p, 'completa'))} para completar` : ''}{conta(p, 'repete') ? `, ${mil(conta(p, 'repete'))} já aqui` : ''}{#if conta(p, 'erro')}<em>, {mil(conta(p, 'erro'))} com problema</em>{/if}</span>
              {:else}<span class="trilho"><i style:transform="scaleX({foi(m, p)})"></i></span>{/if}
            </button></li>{/each}</ul>
        {/if}
        {#if recusados.length}<details><summary>{recusados.length === 1 ? '1 arquivo eu não consegui usar' : `${mil(m.contas_arquivos.recusados)} arquivos eu não consegui usar`}</summary><ul>{#each recusados as a (a.id)}<li><b>{a.caminho}</b><small>{a.porque}</small></li>{/each}</ul></details>{/if}
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}

      {#if m.situacao === 'conferida' && !mandando}
        <footer class="surge"><p class="cresce"><b>{falta ? 'Falta dizer quem é a mesma pessoa.' : 'Nada entrou ainda.'}</b> {dizFalta(fica)}{fica ? ', com o motivo escrito' : ''}.{guardadas ? ` ${guardadas === 1 ? 'A coluna que não reconheci fica guardada' : `As ${guardadas} colunas que não reconheci ficam guardadas`}, só para quem vê prontuário.` : ''}{m.sem_dono.fechados ? ` ${plural(m.sem_dono.fechados, 'nome de quem atende ou de serviço só abre', 'nomes de quem atende ou de serviço só abrem')} para quem vê prontuário.` : ''}</p><button class="bt solto" onclick={(e) => (pop = { q: 'larga', de: origemDe(e) })}>Desistir</button><button class="bt" disabled={indo} onclick={() => campo?.click()}>Juntar mais arquivos</button><button class="bt tinta" disabled={indo || !novas || falta} onclick={() => tenta(age('confirmar', { ...outrasDe(m?.parecidas, ditas), guardar: guardadas > 0 }))}>{ds.length ? 'Trazer assim mesmo' : 'Trazer tudo'}</button></footer>
      {:else if m.situacao === 'pronta'}
        <footer class="surge"><p class="cresce">Saiu um arquivo mais novo de lá? Mande de novo: só entra o que mudou.</p><button class="bt solto critico" onclick={(e) => (pop = { q: 'volta', de: origemDe(e) })}>Desfazer a mudança</button><button class="bt" onclick={() => rota.vai('/importar/mudanca?nova')}>Trazer mais</button>{#if volta}<a class="bt tinta" href="/comecar" {@attach liga}>Seguir os primeiros passos</a>{:else}<a class="bt tinta" href="/pacientes" {@attach liga}>Ver a clínica</a>{/if}</footer>
      {:else if m.situacao === 'chegando' && !vazia && !mandando}<button class="bt solto" onclick={(e) => (pop = { q: 'larga', de: origemDe(e) })}>Desistir e apagar o que chegou</button>{/if}
    </div>
    {#if !vazia && m.situacao !== 'desfeita'}<aside><Amanha {m} /></aside>{/if}
  </div>
  <input bind:this={campo} type="file" hidden multiple onchange={() => { const l = doCampo(campo!.files); campo!.value = ''; void solta(l); }} />
  <input bind:this={pasta} type="file" hidden multiple webkitdirectory onchange={() => { const l = doCampo(pasta!.files); pasta!.value = ''; void solta(l); }} />
{:else if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else}<Osso n={6} />{/if}

{#if pop && m}
  {#if pop.q === 'guia'}{const de = $derived(pop.de)}{#await import('./PopGuia.svelte') then { default: PopGuia }}<PopGuia {fonte} {de} onfecha={some} onescolhe={(n) => void guardaFonte(n)} oncarta={(de) => (pop = { q: 'carta', de })} />{/await}
  {:else if pop.q === 'carta'}{const de = $derived(pop.de)}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Pedido ao sistema antigo" sub="No papel da clínica. Assine e mande por e-mail ou pelo atendimento deles." folhas={[{ nome: 'Carta', caminho: `/mudancas/carta?fonte=${encodeURIComponent(fonte)}` }]} {de} onfecha={some} />{/await}
  {:else if pop.q === 'parte'}{const p = $derived(m.partes.find((x) => pop?.q === 'parte' && x.id === pop.p))}{const de = $derived(pop.de)}{#if p}{#await import('./PopParte.svelte') then { default: PopParte }}<PopParte {m} {p} {de} onfecha={some} onmuda={(c) => age(`partes/${p.id}`, c, 'PATCH')} />{/await}{/if}
  {:else if pop.q === 'profissional' || pop.q === 'tipo'}{const q = $derived(pop.q)}{const nome = $derived(pop.nome)}{const n = $derived(m.sem_dono[q].find((x) => x.nome === nome))}{const de = $derived(pop.de)}{#if n}{#await import('./PopQuem.svelte') then { default: PopQuem }}<PopQuem {q} {n} opcoes={q === 'tipo' ? m.tipos_atendimento : m.equipe} {de} onfecha={some} onescolhe={(id) => age('nomes', { [q]: { [n.nome]: id } })} />{/await}{/if}
  {:else if pop.q === 'larga'}<Desfazer titulo="Desistir desta mudança?" rotulo="O que se apaga" volta={['Os arquivos que você mandou e o que li deles.']} fica={['A clínica fica como está: nada tinha entrado.']} acao="Apagar os arquivos" de={pop.de} onfecha={some} onfaz={larga} />
  {:else if pop.q === 'volta'}<Desfazer titulo="Desfazer a mudança inteira?" sub="Veio de {m.fonte}" volta={['Saem os pacientes, evoluções, horários, contas e arquivos que vieram e que ninguém tocou.']} fica={['Quem já teve consulta, horário novo ou mudança na ficha continua, com as alergias dele.', 'O que já estava na clínica antes.']} pede="pin" acao="Desfazer a mudança" de={pop.de} onfecha={some} onfaz={(o) => age('desfazer', o)} />{/if}
{/if}

<style>
  .palco {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(320px, 420px);
    gap: 32px;
    align-items: start;
  }
  .sozinho {
    grid-template-columns: minmax(0, 760px);
    justify-content: center;
  }
  .lado {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 18px;
    align-content: start;
  }
  aside {
    position: sticky;
    top: 80px;
  }
  .cena {
    display: grid;
    justify-items: center;
    gap: 12px;
    padding: 44px 28px 30px;
    border: 1.5px dashed var(--linha-forte);
    border-radius: 20px;
    text-align: center;
    transition: border-color 220ms, background-color 220ms, transform 320ms var(--curva);
  }
  .cena.sobre {
    border-color: var(--cor);
    background: var(--suave);
    transform: scale(1.01);
  }
  .cena h2 {
    margin-top: 8px;
    font-size: 24px;
    letter-spacing: -0.03em;
    text-wrap: balance;
  }
  .cena p {
    max-width: 520px;
    color: var(--tinta-2);
    text-wrap: pretty;
  }
  .cena .linha {
    justify-content: center;
    margin-top: 6px;
  }
  .de {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 12px;
  }
  .de .bt {
    min-height: 40px;
  }
  .de .cresce {
    min-width: 200px;
  }
  .topo-dela {
    display: flex;
    align-items: center;
    gap: 22px;
    min-height: 116px;
    padding: 4px 0;
    border-radius: var(--r-g);
    transition: background-color 220ms;
  }
  .topo-dela.sobre {
    background: var(--suave);
  }
  .topo-dela h2 {
    font-size: 22px;
    letter-spacing: -0.028em;
    text-wrap: balance;
  }
  .topo-dela p {
    margin-top: 5px;
    color: var(--tinta-2);
  }
  .topo-dela .linha {
    margin-top: 12px;
  }
  .duvidas {
    display: grid;
    gap: 8px;
  }
  .duvidas button {
    display: grid;
    gap: 1px;
    width: 100%;
    min-height: 52px;
    padding: 9px 16px;
    border-radius: var(--r);
    background: var(--suave);
    transition: transform 200ms var(--curva), box-shadow 200ms;
  }
  .duvidas button:hover {
    transform: translateY(-1px);
    box-shadow: var(--sombra);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .partes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 196px), 1fr));
    gap: 10px;
  }
  .partes button {
    display: grid;
    gap: 2px;
    align-content: start;
    width: 100%;
    height: 100%;
    padding: 13px 15px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .num {
    font-size: 25px;
    font-weight: 600;
    letter-spacing: -0.035em;
    line-height: 1.15;
  }
  .certeza {
    margin-top: 6px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .baixa {
    color: var(--atencao);
    font-weight: 550;
  }
  .vira {
    font-size: 13px;
    font-weight: 550;
  }
  em {
    color: var(--critico);
    font-style: normal;
  }
  .trilho {
    display: block;
    height: 5px;
    margin-top: 9px;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
  }
  .trilho i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: 0 0;
    transition: transform 900ms linear;
  }
  summary {
    min-height: var(--alvo);
    align-content: center;
    cursor: pointer;
    font-weight: 550;
  }
  details li {
    padding: 8px 0;
    border-top: 1px solid var(--linha);
    overflow-wrap: anywhere;
  }
  footer {
    position: sticky;
    bottom: calc(16px + var(--menu));
    z-index: 2;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    padding: 12px 14px 12px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra);
  }
  footer .cresce {
    flex: 1 1 100%;
  }
  @media (max-width: 1180px) {
    .palco {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
      grid-row: 2;
    }
  }
  @media (max-width: 760px) {
    .cena {
      padding: 26px 16px 22px;
    }
    .cena h2 {
      font-size: 20px;
    }
    .topo-dela {
      gap: 14px;
    }
    .topo-dela h2 {
      font-size: 18px;
    }
    footer {
      position: static;
    }
    footer > :global(.bt) {
      flex: 1 1 auto;
    }
  }
</style>
