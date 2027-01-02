<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { atendimento } from '../atendimento/linha';
  import { ehErro, ErroApi, le, pede, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Documento, DocumentoCurto, Lista, ModeloDocumento } from '../nucleo/tipos';
  import { passos } from '../desfazer/passos.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { porQueAMao } from '../certificado/regra';
  import { errados, horasDe } from './certo';
  import { Papelada } from './estado.svelte';
  import Folha from './Folha.svelte';
  import Fonte from './Fonte.svelte';
  import Mesa from './Mesa.svelte';
  import { asMesmas, chave, ehHora, fixo, junta, naHora, oUltimo, pedacos, situacao, sugere } from './texto';

  const { inicial, modelo }: { inicial: Documento; /** De onde o texto veio: diz a norma e se falta alguém ler. */ modelo?: ModeloDocumento | undefined } = $props();
  // svelte-ignore state_referenced_locally
  const p = new Papelada(inicial);
  const d = $derived(p.dados);
  const nome = $derived(d.paciente.nome_social ?? d.paciente.nome);
  const clinica = $derived(sessao.clinica!);
  const h = (q: string): string => horaDe(q, sessao.fuso);
  const quando = (q: string): string => `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, ${h(q)}`;
  let pop = $state<{ q: 'emite' | 'papel' | 'link' | 'cancela'; de: Origem } | null>(null);
  let mexeTexto = $state(false);
  let cid = $state(false);
  let pedeCid = $state(false);
  let motivo = $state('');

  /** Lacuna sem resposta na tela, mesmo antes de o servidor confirmar. */
  const campos = $derived([...new Map(pedacos(p.folha.base).flatMap((x) => ('campo' in x ? [[chave(x.campo), x.campo] as const] : []))).entries()]);
  const falta = $derived(campos.filter(([c]) => !p.folha.campos[c]?.trim() && !p.sozinhos[c]).map(([, n]) => n));
  /** O que não pode ir para o papel, com o porquê. Só se diz depois que a pessoa sai da lacuna. */
  const erros = $derived(errados(p.folha.base, (n) => { const c = chave(n), v = p.folha.campos[c]?.trim(), s = p.sozinhos[c]; return (fixo(n) ? s || v : v || s) ?? ''; }));
  let escrevendo = $state('');
  /** Quem ainda digita não ouve bronca. Parou com a resposta torta, lê o porquê sem precisar sair do campo: o Emitir já apagou. */
  let parou = $state(false);
  const agora = $derived(p.folha.campos[escrevendo.replace(/^campo-/, '')] ?? '');
  $effect(() => {
    void [escrevendo, agora];
    parou = false;
    const t = setTimeout(() => (parou = true), 900);
    return () => clearTimeout(t);
  });
  const perguntas = $derived(campos.filter(([c, n]) => (!fixo(n) || naHora(n)) && (!p.sozinhos[c] || p.folha.campos[c] || erros[c])).map(([, n]) => n));
  const respondidas = $derived(perguntas.filter((n) => !falta.includes(n) && !erros[chave(n)]).length);
  /** O horário de hoje desta pessoa, com quem assina se ela tiver mais de um. É dele que saem as horas da declaração. */
  const visita = $derived.by(() => {
    const v = agenda.doDia(sessao.hoje).filter((c) => c.paciente.id === d.paciente.id && !['cancelado', 'faltou'].includes(c.situacao));
    const c = v.find((x) => x.profissional_id === d.profissional?.id) ?? v[0];
    return c ? { chegou: c.chegou_em && h(c.chegou_em), marcado: h(c.inicio), terminou: c.terminou_em && h(c.terminou_em) } : null;
  });
  const resposta = (n: string): string => { const c = campos.find(([k]) => k === n)?.[0]; return c ? (p.folha.campos[c] || p.sozinhos[c] || '') : ''; };
  const horas = (c: string): string[] => horasDe(c, { visita, chegada: resposta('hora de chegada'), saida: resposta('hora de saida'), agora: h(new Date(sessao.agora).toISOString()), so: campos.filter(([, n]) => ehHora(n)).length === 1 });
  const noCadastro = $derived(falta.filter((n) => fixo(n) && !naHora(n)));
  /** Quem lê e assina. Do animal, é o tutor. */
  const assinante = $derived(primeiro(d.paciente_assinatura?.nome ?? (pal.dono === pal.um ? nome : (p.sozinhos['nome do tutor'] ?? ''))) || `O ${pal.dono}`);
  const citaCid = $derived(pedeCid || /\bcid(-?1[01])?\b/i.test(p.folha.base.replace(/\[[^\]]*\]/g, '') + Object.values(p.folha.campos).join(' ')));
  const paciente = $derived(d.assina === 'paciente' || d.assina === 'os_dois');
  const s = $derived(situacao(d, h));
  const trilha = $derived([
    { t: 'Escrito', s: `${d.por}, ${quando(d.criado_em)}`, ok: true },
    { t: 'Emitido', s: d.emitido_em ? quando(d.emitido_em) : 'Falta', ok: Boolean(d.emitido_em) },
    ...(d.link || d.visto_em || paciente ? [{ t: 'Lido no celular', s: d.visto_em ? quando(d.visto_em) : d.link ? 'O endereço foi criado e ainda não abriu' : 'Ainda não', ok: Boolean(d.visto_em) }] : []),
    ...(paciente ? [{ t: `Assinado pelo ${pal.dono}`, s: d.paciente_assinou_em ? `${d.paciente_assinatura?.nome ?? assinante}, ${quando(d.paciente_assinou_em)}` : 'Espera a assinatura', ok: Boolean(d.paciente_assinou_em) }] : []),
    ...(d.cancelado_em ? [{ t: 'Cancelado', s: `${quando(d.cancelado_em)}. ${d.cancelado_motivo ?? ''}`, ok: false }] : []),
  ]);
  /** A consulta dele ainda está aberta: o PIN que encerra assina este junto. O que só o paciente assina não espera. */
  let noFim = $state(false);
  onMount(() => {
    if (p.escreve && d.atendimento_id && d.assina !== 'paciente') void atendimento(d.atendimento_id).then((a) => (noFim = a.situacao === 'aberto' && a.profissional.id === d.profissional?.id), () => {});
    const volta = (): void => p.acorda();
    const some = (): void => void (document.hidden && p.despede());
    const para = aoVivo.ouve('mudou', (x) => {
      const m = x as Mudou;
      if (m.tipo !== 'documento' || m.id !== d.id || m.versao <= d.versao) return;
      const antes = d.situacao;
      void p.recarrega().then(() => {
        if (antes === 'aguarda_paciente' && d.situacao === 'assinado') {
          if (pop?.q === 'link') pop = null;
          festa.mostra(`${assinante} assinou`, d.titulo);
        }
      }, () => {});
    });
    const de_novo = aoVivo.ouve('recarregue', () => void p.recarrega().catch(() => {}));
    addEventListener('online', volta);
    document.addEventListener('visibilitychange', some);
    addEventListener('pagehide', some);
    if (p.escreve && falta.length) void le<Lista<DocumentoCurto>>(`/documentos?paciente_id=${d.paciente.id}`).then((r) => (ultimo = oUltimo(r.itens, d)), () => {});
    // Folha recém-aberta: o cursor já espera na primeira lacuna. No dedo, não: o teclado taparia a folha.
    if (p.escreve && vazio && falta[0] && matchMedia('(hover: hover)').matches) vaiAte(falta[0]);
    return () => {
      para();
      de_novo();
      removeEventListener('online', volta);
      document.removeEventListener('visibilitychange', some);
      removeEventListener('pagehide', some);
      p.larga();
    };
  });
  /** Sem nenhuma resposta, trocar de modelo é começar de novo com a mesma pessoa. */
  const vazio = $derived(p.folha.base === inicial.base && !Object.values(p.folha.campos).some((v) => v.trim()));
  /** Papel que nasceu na consulta devolve para ela. */
  const saida = $derived(d.atendimento_id ? `/atendimento/${d.atendimento_id}` : '/documentos');
  /** O mesmo papel que a pessoa já levou. Só se abre quando alguém pede para repetir. */
  let ultimo = $state.raw<DocumentoCurto>();
  async function repete(x: DocumentoCurto): Promise<void> {
    try {
      const mesmas = asMesmas(falta, (await le<Documento>(`/documentos/${x.id}`)).campos);
      for (const [c, v] of mesmas) p.responde(c, v);
      if (!mesmas.length) avisos.mostra('O último não tem resposta que sirva aqui.');
      ultimo = undefined;
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  /** O atendimento dele foi marcado como paciente errado: o que o servidor disse. Daqui só se apaga. */
  let errado = $state('');
  let trocando = $state(false);
  /** Rascunho largado volta pelo Desfazer do recado. */
  async function larga(para: string): Promise<void> {
    trocando = true;
    try {
      await pede('DELETE', `/documentos/${d.id}`);
      rota.vai(para, true);
      if (para === saida) avisos.mostra('Rascunho descartado');
    } catch (e) {
      avisos.ruim(recado(e));
      trocando = false;
    }
  }
  // Voltar um passo pode desfazer o próprio documento.
  passos.aoPassar(() => !trocando && void p.recarrega().catch((e: unknown) => e instanceof ErroApi && e.status === 404 && rota.vai(saida, true)));
  const vaiAte = (campo: string): void => document.getElementById(`campo-${chave(campo)}`)?.focus();
  const ESTADO = $derived({ salvo: 'Salvo', salvando: 'Salvando', sem_conexao: 'Sem conexão, guardado aqui', conflito: 'Conferindo com o servidor', recusado: p.recusa || 'Não salvou' }[p.estado]);
</script>

<svelte:document onfocusin={(e) => (escrevendo = (e.target as HTMLElement).id)} onfocusout={() => (escrevendo = '')} />

<Mesa>
  {#snippet folha()}<Folha {d} {clinica} base={p.folha.base} titulo={p.folha.titulo} campos={p.folha.campos} sozinhos={p.sozinhos} onresponde={p.escreve ? (c, v) => p.responde(c, v) : undefined} />{/snippet}
  {#snippet lado()}
    <div><button class="bt solto volta" onclick={() => rota.vai(saida)}><Icone nome="esq" />{d.atendimento_id ? 'Voltar ao atendimento' : 'Documentos'}</button></div>
    <div class="alto">
      <h1>{p.folha.titulo}</h1>
      <p class="apoio">para <b><Pessoa id={d.paciente.id} {nome} /></b></p>
      <p class="linha quebra"><span class={['etiqueta', s.tom]}>{s.t}</span>{#if p.escreve}<span class={['miudo', { erro: p.estado === 'recusado' }]} role="status">{ESTADO}</span>{/if}</p>
    </div>

    {#if p.escreve}
      {#if perguntas.length}
        <section class="bandeja">
          <header><h2 class="cresce">{falta.length ? 'Falta preencher' : respondidas < perguntas.length ? 'Falta acertar' : 'Tudo preenchido'}</h2><small>{respondidas} de {perguntas.length}</small></header>
          {#if ultimo && falta.some((n) => !fixo(n) && !ehHora(n))}{const u = $derived(ultimo)}<button class="bt pequeno repete surge" onclick={() => repete(u)}>Repetir o de {diaFalado(partes(u.quando, sessao.fuso).dia, sessao.hoje)}</button>{/if}
          <ul class="miolo">
            {#each perguntas as c, i (c)}
              {const v = $derived(p.folha.campos[chave(c)]?.trim() || (erros[chave(c)] ? (p.sozinhos[chave(c)] ?? '') : ''))}
              {const erro = $derived(escrevendo === `campo-${chave(c)}` && !parou ? '' : erros[chave(c)])}
              <li class={['sobe', { ok: v && !erros[chave(c)] }]} style:--i={i}>
                <button class="vai" onclick={() => vaiAte(c)}><i>{#if v && !erros[chave(c)]}<Icone nome="certo" />{/if}</i><span class="cresce corta">{v || c}</span></button>
                {#if erro}<p class="erro" role="alert">{alta(c)}: {erro}</p>{/if}
                {const toque = $derived(ehHora(c) && !v ? horas(c) : sugere(c, v, sessao.areas[0]))}
                {#if toque.length}<p class="linha quebra">{#each toque as x (x)}<button class="bt pequeno" onclick={() => p.responde(c, junta(c, v, x))}>{x}</button>{/each}</p>{/if}
              </li>
            {/each}
          </ul>
        </section>
      {:else}<p class="ok linha sobe">Nada a preencher</p>{/if}
      {#await import('../cadastro/Falta.svelte') then { default: Falta }}<Falta paciente={d.paciente.id} {nome} papel="o documento" semCpf={falta.some((n) => chave(n) === 'cpf')} semLugar={!campos.some(([k]) => k === 'endereco do paciente')} onpronto={() => void p.recarrega().catch(() => {})} />{/await}
      {#if noCadastro.length}<p class="apoio">Falta no cadastro: {noCadastro.join(', ')}.</p>{/if}
      {#if noFim}<button class="bt tinta todo" data-mao-fim disabled={falta.length > 0 || Object.keys(erros).length > 0} onclick={() => void p.guardaTudo().then(() => rota.vai(saida, true), (e: unknown) => avisos.ruim(recado(e)))}>Pronto, voltar à {pal.ato}</button><p class="miudo">Sai assinado no PIN que encerra a {pal.ato}.</p>{/if}
      <button class={['bt todo', { tinta: !noFim }]} data-mao-fim={!noFim || undefined} disabled={falta.length > 0 || Object.keys(erros).length > 0} onclick={(e) => (pop = { q: 'emite', de: origemDe(e) })}>{noFim ? 'Emitir agora' : 'Emitir'}</button>
      {#if modelo}<Fonte de={[modelo]} />{/if}
      {#if mexeTexto}
        <label class="campo sobe"><span>Texto só deste documento</span><textarea class="entrada" rows="8" maxlength="20000" value={p.folha.base} oninput={(e) => p.poe({ base: e.currentTarget.value })}></textarea></label>
        <p class="miudo">O que está entre colchetes vira lacuna na folha. O modelo da clínica não muda.</p>
      {/if}
      <div class="menores">
        <button class="bt" onclick={(e) => { const de = origemDe(e); void p.guardaTudo().then(() => (pop = { q: 'papel', de }), (x: unknown) => avisos.ruim(recado(x))); }}>Ver no papel</button>
        {#if !mexeTexto}<button class="bt" onclick={() => (mexeTexto = true)}>Mudar o texto</button>{/if}
        {#if vazio && !d.atendimento_id}<button class="bt" disabled={trocando} onclick={() => larga(`/documentos/novo?paciente=${d.paciente.id}`)}>Trocar modelo</button>{/if}
        <button class="bt" disabled={trocando} onclick={() => larga(saida)}>Descartar</button>
      </div>
    {:else if d.situacao === 'rascunho'}
      <p class="apoio">Só {d.profissional?.nome ?? d.por} pode terminar este documento.</p>
    {:else}
      {#if d.situacao === 'aguarda_paciente'}
        <section class="cartao vivo pilha">
          <p>{assinante} lê e assina com o dedo, no próprio celular.</p>
          <button class="bt tinta todo" onclick={(e) => (pop = { q: 'link', de: origemDe(e) })}>Abrir no celular</button>
        </section>
      {/if}
      <ol aria-label="Caminho do documento">{#each trilha as t, i (t.t)}<li class={['sobe', { ok: t.ok }]} style:--i={i}><b>{t.t}</b><small>{t.s}</small></li>{/each}</ol>
      {#if d.situacao !== 'cancelado'}
        <button class={['bt todo', { tinta: d.situacao !== 'aguarda_paciente' }]} onclick={(e) => (pop = { q: 'papel', de: origemDe(e) })}>Ver e imprimir</button>
        <p class="miudo">{d.paciente_assinou_em ? `A assinatura do ${pal.dono} é um registro interno da clínica.` : porQueAMao(d.aviso_certificado) || (d.papel?.digital ? 'Assinado com certificado digital. Quem receber confere pelo código do papel.' : 'O papel sai com a linha para assinar à mão.')}</p>
        <div class="linha quebra">
          {#if d.situacao !== 'aguarda_paciente'}<button class="bt cresce" onclick={(e) => (pop = { q: 'link', de: origemDe(e) })}>Abrir no celular</button>{/if}
          {#if p.minha}<button class="bt critico" onclick={(e) => { motivo = ''; pop = { q: 'cancela', de: origemDe(e) }; }}>Cancelar documento</button>{/if}
        </div>
      {/if}
    {/if}
  {/snippet}
</Mesa>

{#if pop?.q === 'papel'}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo={d.titulo} sub="Para {nome}" folhas={[{ nome: d.titulo, caminho: `/documentos/${d.id}/papel` }]} de={pop.de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'emite'}
  <Pop capa="assina" titulo="Emitir {p.folha.titulo.toLowerCase()}" sub="Para {nome}. Depois de emitido, o texto não muda mais." de={pop.de} tipo="centro" largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        {#if citaCid}
          <label class="cid"><input type="checkbox" bind:checked={cid} /><span><b>{assinante} autorizou o CID</b><small>O texto cita um CID, que revela a doença a quem receber. Pergunte antes de emitir.</small></span></label>
        {/if}
        {#if errado}<button class="bt critico todo" disabled={trocando} onclick={() => { fecha(); void larga(saida); }}>Apagar rascunho</button>{/if}
        <Pin acao={paciente ? 'Emitir e pedir a assinatura' : 'Emitir'} pronto={!errado && (!citaCid || cid)} foco onassina={async (pin) => {
          try {
            await p.emite(pin, cid);
          } catch (e) {
            if (ehErro(e, 'falta_autorizacao_cid')) pedeCid = true;
            if (ehErro(e, 'paciente_errado')) errado = recado(e);
            throw e;
          }
          fecha();
          avisos.fecha(); // O Desfazer que estava na tela era do rascunho, e emitido não volta por ele.
          festa.mostra('Documento emitido', paciente ? `Agora falta ${assinante.replace(/^O /, 'o ')} assinar.` : `${d.titulo} de ${nome}`);
        }} />
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'link'}
  {#await import('../pecas/PopLink.svelte') then { default: PopLink }}<PopLink assunto="documento" id={d.id} paciente={d.paciente?.id} {nome} de={pop.de} onfecha={() => (pop = null)} onpronto={() => void p.recarrega().catch(() => {})} />{/await}
{:else if pop?.q === 'cancela'}
  <Pop titulo="Cancelar documento" sub="O texto e a assinatura ficam no histórico, e o endereço do {pal.dono} para de abrir." de={pop.de} tipo="centro" largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <label class="campo"><span>Por quê?</span><input class="entrada" maxlength="300" data-foco bind:value={motivo} /></label>
        <Pin acao="Cancelar documento" pronto={motivo.trim().length > 2} onassina={async (pin) => { await p.cancela(pin, motivo.trim()); fecha(); avisos.mostra('Documento cancelado'); }} />
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .repete {
    margin: 2px 8px 10px;
  }
  .volta {
    margin-left: -14px;
    padding-inline: 12px;
  }
  h1 {
    margin-bottom: 4px;
    font-size: 20px;
  }
  .alto .quebra {
    margin-top: 8px;
  }
  b {
    font-weight: 600;
  }
  .menores {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .menores .bt {
    padding-inline: 8px;
  }
  h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  ul.miolo {
    padding: 4px 6px 8px;
  }
  ul li + li {
    border-top: 1px solid var(--linha);
  }
  .vai {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: var(--alvo-g);
    padding: 0 8px;
    font-weight: 550;
    text-align: left;
  }
  .vai span::first-letter {
    text-transform: uppercase;
  }
  .vai i {
    display: grid;
    place-items: center;
    flex: none;
    width: 18px;
    height: 18px;
    border: 1.5px solid color-mix(in srgb, var(--atencao) 65%, var(--papel));
    border-radius: 50%;
    color: var(--papel);
    transition: background-color 200ms, border-color 200ms;
  }
  ul .ok i {
    border-color: var(--feito);
    background: var(--feito);
  }
  ul .ok .vai {
    font-weight: 400;
  }
  li .quebra {
    gap: 6px;
    padding: 0 8px 10px 36px;
  }
  li .erro {
    padding: 0 8px 10px 36px;
    color: var(--critico);
    font-size: 13px;
  }
  p.ok {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--feito-suave);
    color: var(--feito);
    font-weight: 600;
  }
  .vivo {
    padding: 16px;
    border-color: color-mix(in srgb, var(--atencao) 55%, var(--papel));
  }
  ol {
    display: grid;
  }
  ol li {
    position: relative;
    padding: 0 0 16px 24px;
  }
  ol li::before {
    content: '';
    position: absolute;
    left: 2px;
    top: 5px;
    width: 11px;
    height: 11px;
    border: 2px solid var(--fio-3, #9b9da1);
    border-radius: 50%;
    background: var(--papel);
    z-index: 1;
  }
  ol li.ok::before {
    border-color: var(--cor);
    background: var(--cor);
  }
  ol li:not(:last-child)::after {
    content: '';
    position: absolute;
    left: 7px;
    top: 14px;
    bottom: -6px;
    width: 1px;
    background: var(--linha-forte);
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .cid {
    display: flex;
    gap: 12px;
    padding: 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    cursor: pointer;
  }
  .cid input {
    width: 22px;
    height: 22px;
    flex: none;
    accent-color: var(--tinta);
  }
</style>
