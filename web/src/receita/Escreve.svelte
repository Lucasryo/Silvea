<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import { alergiaContada, alergiasDe, atendimento, linhaDe } from '../atendimento/linha';
  import AlergiaDita from '../atendimento/AlergiaDita.svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { le, recado } from '../nucleo/api';
  import { estaEscrita, naoConheco, naoTem, registraAlergia, semAlergia, semRepetir } from '../atendimento/alergia';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { Leitura } from '../nucleo/leitura.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaFalado, horaDe, idadeDe, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { ItemReceita, Receita } from '../nucleo/tipos';
  import Espia from '../pecas/Espia.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import AchaRemedio from './AchaRemedio.svelte';
  import { digita } from './avisa';
  import { DoTexto } from './doTexto.svelte';
  import { Receituario } from './estado.svelte';
  import { trouxe, volta as voltaFicou, type DeFora as Citado, type Ficou, type NaReceita } from './ficou';
  import type { Leitura as Jeito } from './corta';
  import { faltaCaneta, folhaDe, folhasProntas, jaTem, juntaEmUso, paraRepetir } from './folhas';
  import { comForma, fraseDe, MOMENTOS, momentos, noPapel } from './frase';
  import Solto from './Solto.svelte';
  import { lista } from '../nucleo/texto';
  import { porQueAMao } from '../certificado/regra';
  import NaoEntendi from './NaoEntendi.svelte';
  import { unidades } from './palavras';
  import Papel from './Papel.svelte';
  import Remedio from './Remedio.svelte';

  interface Folha { onmudou: () => void; onsai: () => void; onnova: (() => void) | undefined }
  /** `folha`: a receita escrita dentro da consulta, que já mostra de quem é e a alergia. */
  /** `texto`: o que a consulta diz, quando quem abriu já sabe. Sem ele, a folha busca: por qualquer porta, a conferência é a mesma. */
  const { inicial, folha, texto }: { inicial: Receita; folha?: Folha | undefined; texto?: string | (() => Promise<string>) | undefined } = $props();
  // svelte-ignore state_referenced_locally
  const r = new Receituario(inicial);
  const p = $derived(r.dados.paciente);
  const nome = $derived(p.nome_social ?? p.nome);
  const clinica = $derived(sessao.clinica!);
  const situacao = $derived(r.dados.situacao);
  $effect(() => {
    if (situacao !== inicial.situacao) untrack(() => folha?.onmudou());
  });
  let aberto = $state<string | null>(null);
  /** As alergias da ficha e as que a pessoa contou no celular, venha a receita de onde vier. Sem ler, ninguém diz que não tem. */
  const ficha = new Leitura(() => alergiasDe(p.id, inicial.atendimento_id));
  const alergias = $derived(ficha.valor?.itens ?? null);
  const perguntada = $derived(ficha.valor?.perguntada ?? null);
  const semResposta = $derived(alergias !== null && !alergias.length && !perguntada && registraAlergia());
  const semLer = $derived(ficha.estado === 'pronto' ? undefined : ficha.estado);
  /** O remédio e a alergia que o texto da consulta diz e ainda não estão onde deviam. */
  // svelte-ignore state_referenced_locally
  const dito = new DoTexto(inicial.paciente.id, inicial.atendimento_id ?? inicial.id, inicial.atendimento_id);
  /** A consulta dela ainda está aberta: o PIN que encerra assina esta junto. */
  let noFim = $state(false);
  /** O que está em outra receita da mesma consulta conta como feito. */
  let outras = $state.raw<NaReceita[]>([]);
  async function daConsulta(): Promise<string> {
    const dado = typeof texto === 'function' ? await texto() : texto;
    if (!inicial.atendimento_id) return dado ?? '';
    const a = await atendimento(inicial.atendimento_id);
    noFim = a.situacao === 'aberto' && a.profissional.id === sessao.eu?.usuario.profissional_id;
    outras = a.receitas.filter((x) => x.id !== inicial.id && x.situacao !== 'cancelada').flatMap((x) => x.itens.map((i) => ({ nome: i.nome, trecho: i.trecho, frase: fraseDe(i) })));
    return dado ?? a.texto;
  }
  const minhaAssinada = $derived(r.dados.profissional.id === sessao.eu?.usuario.profissional_id);
  const nomesDaFicha = $derived((alergias ?? []).map((a) => a.substancia));
  const ditas = $derived(r.minha && registraAlergia() && (alergias || semLer === 'falhou') ? dito.alergias(nomesDaFicha) : { tem: [], nega: false });
  /** As que outro texto da pessoa diz e a ficha não tem: seguram do mesmo jeito. */
  const escritas = $derived(r.minha && registraAlergia() && !r.dados.cuidado ? semRepetir(ficha.valor?.escritas, ditas.tem) : []);
  const negada = $derived(ficha.valor?.negada_no_texto);
  const nela = $derived<NaReceita[]>([...r.linhas.map((x) => ({ nome: x.nome, trecho: x.trecho, frase: fraseDe(x) })), ...outras]);
  const ficou = $derived(r.minha ? dito.ficou(nela) : []);
  const citados = $derived(r.minha ? dito.fora(nela) : []);
  /** Entra na leitura que a pessoa tocou, ou como está escrito. */
  async function abreItem(x: Ficou, l?: Jeito): Promise<void> {
    const m = await import('./cria').catch(() => null);
    if (!m) return avisos.ruim('A internet falhou. Este remédio ainda não está na receita.', () => void abreItem(x, l));
    const ks = (await m.itensDe(x, l)).map((i) => r.poeItem({ ...i, falta_tipo: !i.medicamento_id && !i.tipo }));
    if (ks[0]) escreveNele(ks[0]);
  }
  const poeCitado = (x: Citado): void => (x.itens.length ? x.itens : [{ nome: '', como: '', trecho: x.trecho }]).forEach((i) => void abreItem({ trecho: x.trecho, nome: i.nome, como: i.como, entendi: Boolean(i.nome), frase: i.trecho }));
  async function fica(l: Ficou[]): Promise<void> {
    try {
      await dito.naoVai(l);
      avisos.mostra(l.length > 1 ? 'Ficaram de fora da receita' : 'Ficou de fora da receita', inicial.atendimento_id ? undefined : () => { for (const x of l) voltaFicou(dito.onde, x); });
    } catch (e) {
      avisos.ruim(recado(e), () => void fica(l));
    }
  }
  /** O texto mudou e a pessoa ficou com o dele: entra o item de agora, ou sai o que ele não manda mais tomar. */
  async function doTexto(k: string, n: string): Promise<void> {
    const a = dito.agora(n);
    if (!a) return tira(k, n);
    const m = await import('./cria').catch(() => null);
    if (!m) return avisos.ruim('A internet falhou. A receita continua como estava.', () => void doTexto(k, n));
    r.refaz(k, await m.itemDito({ ...a, nome: alta(a.nome) }));
  }
  const soltos = $derived(r.minha && dito.estado === 'pronto' ? r.linhas.filter((x) => r.soltos.includes(x.chave)) : []);
  $effect(() => {
    if (soltos.length) untrack(() => r.confereSoltos(dito.agora));
  });
  /** Tirou da receita o que o texto manda tomar: foi de propósito, e a Silvea não repete o que acabou de ouvir. */
  function tira(k: string, n: string): void {
    const antes = dito.daqui(nela), volta = r.tira(k), fora = dito.daqui(nela).filter((y) => !antes.some((z) => z.trecho === y.trecho));
    avisos.mostra(`${n} saiu da receita`, volta);
    // Só a resposta se perdeu: a pergunta aparece, e a pessoa diz de novo.
    dito.naoVai(fora).catch(() => {});
  }
  const releFicha = async (): Promise<void> => { await ficha.le(); await dito.rele(); await r.recarrega(); };
  const contada = $derived(alergiaContada(ficha.valor?.contadas ?? [], alergias ?? []));
  let costumo = $state.raw<{ item: ItemReceita; vezes: number }[]>([]);
  let ultima = $state.raw<Receita | null>(null);
  let aba = $state<'folha' | 'dela'>('folha');
  let motivo = $state('');
  type Aberto = { q: 'alergia' | 'papel' | 'assina' | 'cancela' | 'descarta' | 'celular'; de: Origem } | { q: 'troca'; k: string; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const fecha = (): void => void (pop = null);
  /** Mudou em outra aba com a janela do PIN aberta: ela sai da frente da escolha. */
  $effect(() => {
    if (r.outro && pop?.q === 'assina') fecha();
  });

  /** O pop-out devolve o foco a quem o abriu. Aqui quem segue é o campo do remédio: vai para lá depois. */
  function escreveNele(k: string): void {
    aberto = k;
    setTimeout(() => document.getElementById(`como-${k}`)?.focus(), 170);
  }
  onMount(() => {
    const incompleto = r.minha && (r.faltando[0] ?? (r.linhas.length === 1 ? r.linhas[0] : undefined));
    aberto = incompleto ? incompleto.chave : null;
    if (r.minha) le<{ itens: typeof costumo }>('/receitas/costumo').then((x) => (costumo = x.itens), () => {});
    void ficha.le();
    if (r.minha) void dito.le(daConsulta).then(() => { const x = trouxe(); if (x && !nela.some((y) => y.trecho?.includes(x.x.frase ?? x.x.trecho))) void abreItem(x.x, x.l); });
    linhaDe(p.id).then((l) => {
      const u = l.find((x) => x.tipo === 'receita' && x.situacao === 'assinada' && x.id !== r.id);
      if (u) le<Receita>(`/receitas/${u.id}`).then((x) => (ultima = x)).catch(() => {});
    }).catch(() => {});
    return () => {
      ficha.larga();
      r.larga();
    };
  });
  const tem = (i: ItemReceita): boolean => jaTem(r.linhas, i);
  const daUltima = $derived(ultima?.itens ?? []);
  /** Três cabem na linha. O resto abre no lugar: quem repete um só precisa achar o quarto também. */
  let todos = $state(false);
  const cartas = $derived(todos || daUltima.length < 5 ? daUltima : daUltima.slice(0, 3));
  function repeteTudo(): void {
    const ks = paraRepetir(daUltima, r.linhas).map(repete);
    avisos.mostra(plural(ks.length, 'remédio da última receita entrou', 'remédios da última receita entraram'), () => ks.forEach((k) => r.tira(k)));
  }
  const sobram = $derived(costumo.filter((c) => !tem(c.item) && !daUltima.some((u) => u.nome === c.item.nome)).slice(0, r.linhas.length ? 3 : 6));
  function repete(i: ItemReceita): string {
    return r.repete(i);
  }
  const dela = $derived(MOMENTOS.map((m, k) => ({ m, itens: r.linhas.filter((i) => momentos(i).includes(k)) })).filter((x) => x.itens.length));
  const quando = $derived(r.dados.assinada_em ? partes(r.dados.assinada_em, sessao.fuso) : null);
  const salvo = $derived({ salvo: `Rascunho salvo às ${horaDe(r.salvoEm, sessao.fuso)}`, salvando: 'Salvando', sem_conexao: 'Sem conexão. Guardado neste computador', conflito: 'A receita mudou em outro lugar', recusado: r.recusa || 'Não foi salva' }[r.estado]);
  const fora = $derived(r.linhas.filter((x) => r.desconhecidos.includes(x.chave) && !r.avisos.some((a) => a.chave === x.chave && a.tipo === 'alergia')));
  /** O mesmo remédio em uso por três receitas é um aviso só, com as três datas e uma ciência. */
  // Desfez uma alergia, por exemplo: os avisos são outros.
  passos.aoPassar(() => void ficha.le().then(async () => { if (r.minha) await r.recarrega(); }).catch(() => {}));
  const vistos = $derived(juntaEmUso(r.avisos));
  const separa = (k: string): void => void r.separa(k).catch((e) => avisos.ruim(recado(e)));
  const confere = $derived([
    ...(r.misturados.length ? [{ ok: false, t: 'Um remédio por item', s: r.misturados[0]!.noNome ? `${r.misturados[0]!.nome} e ${r.misturados[0]!.outro} estão num nome só` : `${r.misturados[0]!.outro} está no jeito de tomar de ${r.misturados[0]!.nome}` }] : []),
    { ok: !semLer && !contada && !semResposta && !ditas.tem.length && !escritas.length && !r.avisos.some((a) => a.tipo === 'alergia'), t: 'Alergias da ficha', s: semLer === 'falhou' ? 'não deu para ler, confira com a pessoa' : alergias === null ? 'buscando' : ditas.tem[0] ? `você escreveu alergia a ${lista(ditas.tem).toLowerCase()} e não está na ficha` : escritas[0] ? `${estaEscrita(escritas[0])}, e a ficha não tem` : contada ? `contou alergia a ${contada} e não está na ficha` : alergias.length ? alergias.map((a) => a.substancia).join(', ') : perguntada ? 'nega alergia' : semAlergia(null, false, negada).toLowerCase() },
    { ok: !r.avisos.some((a) => a.tipo === 'repetido'), t: 'Remédio repetido', s: vistos.find((a) => a.tipo === 'repetido')?.texto ?? 'nada igual em uso' },
    ...(vistos.some((a) => a.tipo === 'especie') ? [{ ok: false, t: 'Espécie', s: vistos.find((a) => a.tipo === 'especie')!.texto }] : []),
    { ok: r.linhas.length > 0 && !r.faltando.length, t: 'Como tomar', s: r.faltando.length ? `falta em ${r.faltando[0]!.nome}` : r.linhas.length ? 'a frase de cada um sai no papel como está' : 'nenhum remédio ainda' },
    ...(soltos.length ? [{ ok: false, t: 'O texto mudou', s: `escolha o que vale em ${soltos[0]!.nome}` }] : []),
    ...(ficou.length ? [{ ok: false, t: 'O que o texto diz', s: `falta conferir “${ficou[0]!.trecho}”` }] : []),
    ...(fora.length ? [{ ok: false, t: 'Nome que não conheço', s: `confira você: ${fora.map((x) => x.nome).join(', ')}` }] : []),
  ]);
  const certos = $derived(confere.filter((x) => x.ok).length);
  const prontas = $derived(folhasProntas(r.dados));
  const digital = $derived(prontas.length > 0 && (r.dados.folhas ?? []).every((f) => f.tipo === 'notificacao' || f.papel?.digital));
  /** O que a farmácia só aceita no papel, mesmo com certificado. */
  const caneta = $derived(faltaCaneta(r.dados.folhas ?? []));
  const controlado = $derived(r.linhas.some((x) => folhaDe(x) === 'controlado'));
  const volta = (): void => folha ? folha.onsai() : rota.vai(r.dados.atendimento_id ? `/atendimento/${r.dados.atendimento_id}` : '/receita', true);
  async function descarta(fechaPop: () => void): Promise<void> {
    try {
      await r.descarta();
      fechaPop();
      volta();
      avisos.mostra('Rascunho descartado');
    } catch (e) {
      fechaPop();
      avisos.ruim(recado(e));
    }
  }
</script>

<svelte:window onbeforeunload={(e) => r.pendente && e.preventDefault()} onpagehide={() => r.despede()} ononline={() => { r.acorda(); ficha.acorda(); }} />

<div class={[folha ? 'folha' : 'pagina', 'sem-papel']}>
  {#if !folha}<header class="linha larga quebra">
    <div>
      <h1>Receita de <Pessoa id={p.id} {nome} /></h1>
      <p class="linha quebra sub"><span>{[idadeDe(p, sessao.hoje), `com ${r.dados.profissional.nome}`].filter(Boolean).join(', ')}</span>{#if situacao === 'rascunho'}<span class="etiqueta">Rascunho</span>{:else if situacao === 'assinada'}<span class="etiqueta feito">Assinada {quando ? `${diaFalado(quando.dia, sessao.hoje)}, ${horaDe(r.dados.assinada_em!, sessao.fuso)}` : ''}</span>{:else}<span class="etiqueta critico">Cancelada</span>{/if}</p>
    </div>
    {#if semLer === 'falhou' && !alergias}
      <button class="cartao carta alergia sobe" onclick={() => void ficha.le()}><Icone nome="alerta" /><span><b>Não deu para ler as alergias</b><small>Toque para tentar de novo</small></span></button>
    {:else if alergias}
      <button class={['cartao carta alergia sobe', { tem: alergias.length || contada || escritas.length }]} onclick={(e) => (pop = { q: 'alergia', de: origemDe(e) })}><Icone nome={alergias.length || contada || escritas.length ? 'alerta' : perguntada ? 'certo' : 'duvida'} /><span><b>{alergias.length ? `Alergia a ${alergias.map((a) => a.substancia.toLowerCase()).join(', ')}` : semAlergia(perguntada, Boolean(contada || ditas.tem.length || escritas.length), negada)}</b><small>{escritas[0] ? `${estaEscrita(escritas[0])}. Toque para conferir` : contada ? `Contou alergia a ${contada}. Toque para conferir` : alergias.length ? naoConheco(alergias) || 'Confiro cada remédio com ela' : perguntada ? naoTem(perguntada) : 'Pergunte, e toque para guardar'}</small></span></button>
    {/if}
  </header>{/if}

  {#if situacao === 'assinada' && minhaAssinada && alergias?.length}{#await import('../atendimento/BateuDepois.svelte') then { default: BateuDepois }}<BateuDepois paciente={p.id} {alergias} assinadas={[r.id]} acao="Cancelar receita" onabre={() => (pop = { q: 'cancela', de: { x: innerWidth / 2, y: innerHeight / 2, w: 0, h: 0 } })} />{/await}{/if}
  {#if r.errado && r.minha}<p class="reler" role="alert"><span class="cresce">{r.errado}</span><button type="button" class="bt" onclick={(e) => (pop = { q: 'descarta', de: origemDe(e) })}>Apagar rascunho</button></p>{/if}
  {#if situacao === 'cancelada'}<p class="cancelada">Cancelada: {r.dados.cancelada_motivo}. Fica no histórico e não vale mais.</p>{/if}

  <div class="meio">
    <div class="esq">
      {#if ditas.tem.length || escritas.length}<AlergiaDita paciente={p.id} {nome} ditas={ditas.tem} {escritas} onoutro={(s) => dito.naoEhDele(s)} onmuda={releFicha} />{/if}
      {#if r.minha && dito.estado === 'falhou'}{@render semTexto()}{/if}
      {@render mudaram()}
      <NaoEntendi l={ficou} onpoe={(x, l) => void abreItem(x, l)} onfora={(l) => void fica(l)} />
      {#if r.minha}
        <div class="linha busca">
          <AchaRemedio ja={r.linhas.flatMap((x) => (x.medicamento_id ? [x.medicamento_id] : []))} onescolhe={(m) => (aberto = r.poe(m))} />
          {#if daUltima.length}<button class="bt" disabled={daUltima.every(tem)} onclick={repeteTudo}>Repetir a última</button>{/if}
        </div>
        {#if daUltima.length}
          <section aria-label="Da última receita">
            <h3>Da última receita{#if ultima?.assinada_em}, {diaCheio(partes(ultima.assinada_em, sessao.fuso).dia)}{/if}</h3>
            <div class="favs">
              {#each cartas as i, n (n)}
                {const ja = $derived(tem(i))}
                <button class="cartao carta linha sobe" style:--i={n} disabled={ja} onclick={() => repete(i)}><span class="cresce"><b class="corta">{i.nome}</b><small class={['corta', { ja }]}>{ja ? 'Já na receita' : fraseDe(i)}</small></span></button>
              {/each}
            </div>
            {#if cartas.length < daUltima.length}<button class="bt solto" onclick={() => (todos = true)}>Mais {daUltima.length - cartas.length}</button>{/if}
          </section>
        {/if}
      {/if}
      <section aria-label="Remédios">
        <div class="linha larga"><h2>{r.linhas.length ? plural(r.linhas.length, 'remédio', 'remédios') : 'Nenhum remédio ainda'}</h2>{#if r.minha}<span class={['miudo', { ruim: r.estado !== 'salvo' && r.estado !== 'salvando' }]} role="status">{salvo}</span>{/if}</div>
        <ul class="lista">
          {#each r.linhas as x, n (x.chave)}
            <Remedio {x} {n} aberto={aberto === x.chave} leitura={!r.minha} avisos={vistos.filter((a) => a.chave === x.chave)}
              onabre={() => (aberto = aberto === x.chave ? null : x.chave)} onescreve={(t) => r.escreve(x.chave, t)} ontoca={(c) => r.toca(x.chave, c)} onobserva={(t) => r.observa(x.chave, t)} onconta={(q) => r.conta(x.chave, q)} onajusta={(m) => r.ajusta(x.chave, m)} ontipo={(t) => r.dizTipo(x.chave, t)}
              misturado={r.misturados.find((m) => m.chave === x.chave)} onsepara={() => separa(x.chave)}
              ontroca={(de) => (pop = { q: 'troca', k: x.chave, de })} animal={pal.bicho ? r.dados.paciente.id : null} ontira={() => tira(x.chave, x.nome)} falta={r.faltas.find((y) => y.chave === x.chave)} desconhecido={fora.includes(x)} />
          {:else}<li class="vazia"><p class="apoio">Busque o remédio e escreva como fala: "1 comprimido de 8 em 8 horas por 5 dias".</p></li>{/each}
        </ul>
        {#if citados.length}{#await import('./DeFora.svelte') then { default: DeFora }}<DeFora l={citados} onpoe={poeCitado} />{/await}{/if}
        {#if r.minha && sobram.length}
          <div class="linha quebra costumo" role="group" aria-label="O que você mais receita"><span class="miudo">Você costuma receitar</span>{#each sobram as c, n (`${c.item.nome}${fraseDe(c.item)}`)}<button class="bt sobe" style:--i={n} title={fraseDe(c.item)} onclick={() => { const k = repete(c.item); avisos.mostra(`${c.item.nome}: ${fraseDe(c.item)}`, () => void r.tira(k)); }}>{c.item.nome}</button>{/each}</div>
        {/if}
      </section>
    </div>

    <aside>
      <div class="mesa">
        <Segmento nome="O que ver" opcoes={[{ v: 'folha', t: 'Folha' }, { v: 'dela', t: `Para ${primeiro(nome)}` }]} valor={aba} onmuda={(v) => (aba = v)} />
        {#if aba === 'folha'}<div class="rola papelada" role="region" aria-label="Como a folha sai"><Papel r={r.dados} itens={r.linhas} {clinica} /></div>
        {:else}
          <div class="dela surge">
            <h3>{pal.bicho ? `Como dar para ${nome}` : `${primeiro(nome)}, é assim que você toma`}</h3>
            {#each dela as h (h.m)}<div class="hora"><b>{h.m}</b><ul>{#each h.itens as i (i.chave)}<li><b>{i.nome}</b> {fraseDe(i)}</li>{/each}</ul></div>{/each}
            {#if !r.linhas.length}<p class="apoio">Aparece conforme você escreve.</p>{/if}
          </div>
        {/if}
      </div>
      {#if r.minha}
        {#await import('./NaFarmacia.svelte') then { default: NaFarmacia }}<NaFarmacia folhas={r.dados.folhas ?? []} />{/await}
        {#if noFim}<button class="bt tinta todo assinar" data-mao-fim disabled={!r.linhas.length} onclick={() => void r.guardaTudo().then(volta, (e: unknown) => avisos.ruim(recado(e)))}>Pronta, voltar à {pal.ato}</button><p class="miudo">Sai assinada no PIN que encerra a {pal.ato}.</p>{/if}
        <div class="linha assina">
          <button class={['bt cresce assinar', { tinta: !noFim }]} data-mao-fim={!noFim || undefined} disabled={!r.linhas.length} onclick={(e) => { const de = origemDe(e); if (typeof texto !== 'string') void dito.le(daConsulta); void r.guardaTudo().then(() => { pop = { q: 'assina', de }; if (inicial.atendimento_id) void r.recarrega().catch(() => {}); }); }}>{noFim ? 'Assinar agora' : 'Assinar receita'}</button>
          <Espia>
            <button class={['bt assinar', { certo: certos === confere.length }]} aria-label="{certos} de {confere.length} conferidos">{#if certos === confere.length}{/if}{certos} de {confere.length}</button>
            {#snippet cartao()}<h3>Conferi enquanto você escrevia</h3><ul class="conf">{#each confere as c (c.t)}<li class="linha"><span class={['bola', { ok: c.ok }]}>{#if c.ok}<Icone nome="certo" />{:else}!{/if}</span><span><b>{c.t}</b><small>{c.s}</small></span></li>{/each}</ul>{/snippet}
          </Espia>
        </div>
        <p class="miudo">Só você pode assinar. {pal.bicho ? 'A Silvea não confere espécie nem dose. Avisa só de uma lista curta de remédios conhecidos por fazer mal, com a fonte.' : 'Os avisos cobrem uma lista curta de remédios e não substituem a sua conferência.'}</p>
      {:else if situacao === 'assinada'}
        <button class="bt tinta todo assinar" disabled={!prontas.length} onclick={(e) => (pop = { q: 'papel', de: origemDe(e) })}>Ver e imprimir</button>
        {#if sessao.pode('VerDocumentos')}<button class="bt todo" onclick={(e) => (pop = { q: 'celular', de: origemDe(e) })}>Mostrar no celular do {pal.dono}</button>{/if}
        {#if caneta.length}<p class="caneta" role="status">Imprima e assine à mão: {lista(caneta)}. A farmácia só aceita no papel, em duas vias.</p>{/if}
        <p class={['miudo', { aviso: porQueAMao(r.dados.aviso_certificado) }]}>{porQueAMao(r.dados.aviso_certificado) || (digital ? 'Assinada com o seu certificado digital. A farmácia confere pelo código do papel.' : 'O papel sai com a linha para assinar à mão.')}{controlado && !digital ? ' O controlado sai em folha separada, com as vias que a farmácia pede.' : ''}</p>
      {/if}
      <div class="linha quebra">
        {#if folha}{#if !r.minha && folha.onnova}<button class="bt cresce" onclick={folha.onnova}>Outra receita</button>{/if}
        {:else if r.dados.atendimento_id}<button class="bt cresce" onclick={volta}><Icone nome="esq" />Voltar ao atendimento</button>{/if}
        {#if r.minha}<button class="bt solto" onclick={(e) => (pop = { q: 'descarta', de: origemDe(e) })}>Descartar</button>
        {:else if situacao === 'assinada' && minhaAssinada}<button class="bt critico" onclick={(e) => (pop = { q: 'cancela', de: origemDe(e) })}>Cancelar receita</button>{/if}
      </div>
    </aside>
  </div>
</div>

{#snippet mudaram()}{#each soltos as x (x.chave)}<Solto nome={x.nome} era={fraseDe(x)} agora={dito.agora(x.nome)} onfica={() => r.prende(x.chave, dito.agora(x.nome)?.trecho ?? '')} onagora={() => void doTexto(x.chave, x.nome)} />{/each}{/snippet}
{#snippet semTexto()}<p class="reler" role="alert"><span class="cresce">Não deu para reler o texto da consulta. Confira se falta remédio ou alergia.</span><button type="button" class="bt" onclick={() => void dito.le(daConsulta)}>Tentar de novo</button></p>{/snippet}
{#if pop?.q === 'papel'}{const de = $derived(pop.de)}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Receita de {nome}" folhas={prontas} {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'alergia'}
  {#await import('../atendimento/PopAlergia.svelte') then { default: PopAlergia }}<PopAlergia paciente={p.id} {nome} {escritas} {negada} alergias={alergias ?? []} {perguntada} substancia={ditas.tem[0] ?? contada ?? ''} de={pop.de} leitura={!registraAlergia()} onfecha={fecha} onmuda={releFicha} />{/await}
{:else if pop?.q === 'troca'}
  <!-- svelte-ignore state_referenced_locally -->
  {const k = pop.k}
  {const x = $derived(r.linhas.find((y) => y.chave === k))}
  <Pop titulo="Trocar {x?.nome ?? 'o remédio'}" sub="O jeito de tomar fica, se a unidade for a mesma." de={pop.de} largura={420} onfecha={fecha}>
    {#snippet children(fechaPop)}
      <div class="pilha">
        {#each vistos.filter((a) => a.chave === k) as a (a.id)}<p class="erro">{a.texto}</p>{/each}
        <AchaRemedio solta foco onescolhe={(m) => { fechaPop(); r.troca(k, m); escreveNele(k); }} />
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'assina'}
  {#snippet daFicha()}
    {#if ditas.tem.length || escritas.length}<AlergiaDita paciente={p.id} {nome} ditas={ditas.tem} {escritas} onoutro={(s) => dito.naoEhDele(s)} onmuda={releFicha} />
    {:else if semResposta}{#await import('../atendimento/AlergiaAqui.svelte') then { default: AlergiaAqui }}<AlergiaAqui paciente={p.id} {nome} nega={ditas.nega} {negada} onmuda={releFicha} />{/await}{/if}
    {#if dito.estado === 'falhou'}{@render semTexto()}{/if}
    {@render mudaram()}
    <NaoEntendi l={ficou} onpoe={(x, l) => void abreItem(x, l).then(() => r.guardaTudo())} onfora={(l) => void fica(l)} />
    {#await import('../cadastro/Falta.svelte') then { default: Falta }}<Falta paciente={p.id} {nome} papel="a receita" />{/await}
  {/snippet}
  <!-- svelte-ignore state_referenced_locally -->
  {const de = pop.de}
  {#await import('../pecas/PopAssina.svelte') then { default: PopAssina }}<PopAssina titulo="Assinar a receita" sub="{plural(r.linhas.length, 'remédio', 'remédios')} para {nome}" {de} {contada} {semLer} onler={() => void ficha.le()} oncontada={() => (pop = { q: 'alergia', de })} vazia={!r.linhas.length} misturados={r.misturados} onsepara={separa} semResposta={semResposta || ficou.length > 0 || dito.estado === 'falhou'} espera={semLer === 'lendo' || dito.estado === 'lendo' || ditas.tem.length + escritas.length > 0 || ficou.length > 0 || soltos.length > 0} ficha={daFicha} fora={fora.map((x) => x.nome)}
    itens={r.linhas.map((x) => ({ chave: x.chave, nome: comForma(x), ...noPapel(x), total: x.quantidade ? `${x.quantidade} ${unidades(x.unidade, x.quantidade)}` : '', trecho: x.trecho && r.diferem.includes(x.chave) ? x.trecho : '' }))}
    faltas={r.faltando.map((x) => ({ chave: x.chave, texto: `${x.nome}: ${r.faltas.find((f) => f.chave === x.chave)?.texto ?? 'diga como tomar.'}` }))} avisos={vistos.map((a) => { const x = r.linhas.find((y) => y.chave === a.chave); return { ...a, nome: x?.nome ?? '', digita: digita(a, x) }; })}
    ok="Nenhum aviso para esta receita" nota={r.dados.folhas?.some((f) => f.farmacia?.eletronica === false) ? 'O que a farmácia só aceita em papel sai com a linha para assinar à mão, mesmo com certificado digital.' : 'Com certificado digital, o papel já sai assinado. Sem ele, sai com a linha para assinar à mão.'} onassina={(pin, cientes) => r.assina(pin, cientes.flatMap((c) => (vistos.find((a) => a.id === c.id)?.ids ?? [c.id]).map((id) => ({ ...c, id }))))} onfecha={() => (pop = r.errado ? { q: 'descarta', de } : null)} onabre={escreveNele} ontroca={(k) => (pop = { q: 'troca', k, de })} onpronto={() => { aberto = null; avisos.fecha(); festa.mostra('Receita assinada', caneta.length ? `Falta imprimir e assinar à mão: ${lista(caneta)}` : r.dados.folhas?.some((f) => f.papel?.digital) ? 'O papel já saiu assinado por você' : 'É só imprimir e assinar à mão'); }} />{/await}
{:else if pop?.q === 'celular'}
  {#await import('../pecas/PopLink.svelte') then { default: PopLink }}<PopLink assunto="receita" id={r.id} paciente={p.id} {nome} de={pop.de} onfecha={fecha} />{/await}
{:else if pop?.q === 'descarta'}
  <Pop titulo={r.errado ? 'Esta receita é do paciente errado' : 'Descartar este rascunho?'} sub={r.errado || 'Ele some da ficha. Logo depois, dá para desfazer.'} de={pop.de} onfecha={fecha}>
    {#snippet children(fechaPop)}<div class="linha"><button class="bt cresce" data-foco onclick={fechaPop}>{r.errado ? 'Agora não' : 'Continuar escrevendo'}</button><button class="bt critico cresce" onclick={() => descarta(fechaPop)}>{r.errado ? 'Apagar rascunho' : 'Descartar'}</button></div>{/snippet}
  </Pop>
{:else if pop?.q === 'cancela'}
  <Pop titulo="Cancelar a receita" sub="Não dá para desfazer. Ela fica no histórico como cancelada." de={pop.de} onfecha={fecha}>
    {#snippet children(fechaPop)}
      <div class="pilha">
        <label class="campo"><span>Por que cancelar?</span><input class="entrada" maxlength="500" data-foco bind:value={motivo} /></label>
        {#await import('../pecas/Pin.svelte') then { default: Pin }}<Pin acao="Cancelar receita" pronto={motivo.trim().length >= 3} onassina={async (pin) => { await r.cancela(pin, motivo.trim()); fechaPop(); avisos.mostra('Receita cancelada'); }} />{/await}
      </div>
    {/snippet}
  </Pop>
{:else if r.outro}
  {const o = r.outro}
  <Pop titulo={o.situacao === 'rascunho' ? 'A receita mudou em outro lugar' : `Esta receita já foi ${o.situacao}`} sub="Pode ser outra aba ou outro computador seu." tipo="centro" largura={620} onfecha={() => {}}>
    {#snippet children()}
      <div class="pilha">
        <div class="dois">
          {#each [{ t: 'Aqui', v: r.linhas as ItemReceita[] }, { t: 'No servidor', v: o.itens }] as l (l.t)}
            <section><h3>{l.t}</h3><ul>{#each l.v as i, n (n)}<li><b>{i.nome}</b><small>{fraseDe(i) || 'sem como tomar'}</small></li>{:else}<li><small>vazia</small></li>{/each}</ul></section>
          {/each}
        </div>
        {#if o.situacao === 'rascunho'}<div class="linha quebra"><button class="bt tinta cresce" data-foco onclick={() => r.resolve(true)}>Ficar com a daqui</button><button class="bt cresce" onclick={() => r.resolve(false)}>Usar a do servidor</button></div>
        {:else}<button class="bt tinta todo" data-foco onclick={() => r.resolve(false)}>Ver a receita {o.situacao}</button>{/if}
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .reler {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13.5px;
  }
  .costumo {
    gap: 8px;
    margin-top: 12px;
  }
  .pagina,
  .folha {
    display: grid;
    gap: 16px;
    align-content: start;
  }
  .sub {
    margin-top: 6px;
    color: var(--tinta-2);
  }
  .alergia {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 48px;
    padding: 8px 18px 9px 14px;
    border-radius: var(--r);
  }
  .alergia.tem {
    border-color: var(--critico-suave);
    background: var(--critico-suave);
    color: var(--critico);
  }
  .alergia b {
    display: block;
    font-weight: 600;
    font-size: 14px;
  }
  .alergia.tem small {
    color: inherit;
  }
  .cancelada {
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--critico-suave);
    color: var(--critico);
    font-weight: 600;
  }
  .meio {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 420px;
    align-items: start;
    gap: 24px 40px;
  }
  .esq {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 18px;
  }
  .busca {
    align-items: flex-start;
  }
  .busca .bt {
    min-height: 44px;
  }
  .favs {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    margin-top: 10px;
  }
  .favs button {
    min-height: 50px;
    padding: 8px 14px 9px 16px;
    border-radius: var(--r-g);
  }
  .favs button:disabled {
    background: var(--nevoa);
    color: var(--feito);
  }
  .favs b {
    display: block;
    font-weight: 600;
    color: var(--tinta);
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .favs .ja {
    color: var(--feito);
  }
  .lista {
    display: grid;
    gap: 10px;
    margin-top: 12px;
  }
  .vazia {
    padding: 26px 20px;
    border: 1.5px dashed var(--linha-forte);
    border-radius: var(--r-g);
    text-align: center;
  }
  .ruim {
    padding: 4px 12px;
    border-radius: 6px;
    background: var(--atencao-suave);
    color: var(--atencao);
    font-weight: 600;
  }
  aside {
    position: sticky;
    top: 16px;
    display: grid;
    gap: 12px;
  }
  .mesa {
    display: grid;
    gap: 12px;
    padding: 12px 20px 18px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .papelada {
    max-height: 520px;
  }
  .caneta {
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-weight: 600;
  }
  .assinar {
    min-height: 44px;
    font-size: 14px;
  }
  .certo {
    color: var(--feito);
  }
  .dela {
    min-height: 476px;
    padding: 20px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    font-size: 14px;
  }
  .dela h3 {
    font-size: 15px;
    margin-bottom: 14px;
  }
  .hora {
    display: grid;
    grid-template-columns: 116px 1fr;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  .hora > b {
    font-size: 14px;
    font-weight: 600;
    color: var(--link);
  }
  .hora li b,
  .conf b,
  .dois b {
    font-weight: 600;
  }
  .conf {
    display: grid;
    margin-top: 8px;
  }
  .conf li {
    padding: 9px 0;
    border-top: 1px solid var(--linha);
  }
  .bola {
    display: grid;
    place-items: center;
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: var(--atencao-suave);
    color: var(--atencao);
    font-weight: 600;
  }
  .bola.ok {
    background: var(--feito-suave);
    color: var(--feito);
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .dois section {
    padding: 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .dois li {
    padding-top: 8px;
  }
  @media (max-width: 1180px) {
    .meio {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
    }
  }
  @media (max-width: 620px) {
    .favs {
      grid-template-columns: minmax(0, 1fr);
    }
    .busca {
      flex-wrap: wrap;
    }
    .busca :global(.acha) {
      flex-basis: 100%;
    }
    .busca .bt {
      width: 100%;
    }
    .mesa {
      padding: 12px;
    }
    /* No celular a folha é comprida e Assinar ficava duas telas abaixo: com remédio na receita, ele anda junto. */
    .pagina .meio {
      display: flex;
      flex-direction: column;
      align-items: stretch;
      gap: 14px;
    }
    .pagina aside {
      display: contents;
    }
    .pagina .assina:has(.tinta:enabled) {
      position: sticky;
      bottom: var(--menu);
      z-index: 4;
      margin: 0 -16px;
      padding: 10px 16px;
      border-top: 1px solid var(--linha);
      background: var(--papel);
    }
    /* Com o teclado aberto a linha come a tela de quem escreve. */
    .pagina:has(:global(input:focus), :global(textarea:focus)) .assina:has(.tinta:enabled) {
      position: static;
    }
  }
</style>
