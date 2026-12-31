<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { busca, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { cria } from '../interno/tarefas';
  import { uuid7 } from '../nucleo/id';
  import { alta, diaCurto, diaLongo, horaDe, partes, semDomingo, somaDias } from '../nucleo/tempo';
  import type { Atendimento, Compromisso, Dia, Vaga } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { quemSao } from '../agenda/quem.svelte';
  import { daVolta, escolheVagas, PRAZOS, prazoProvavel, servicoDaVolta } from './retorno';

  /** Horários livres perto da data pedida. Com recepção, quem atende deixa o horário pedido. Sozinho, marca daqui. */
  interface Props { a: Atendimento; /** O prazo que está escrito no texto. */ dias: number | null; de: Origem; onfecha: () => void; onescreve: (t: string, dia: Dia) => void }
  const este = uuid7();
  const volta = daVolta(sessao.sistema.id);
  const { a, dias: pedido, de, onfecha, onescreve }: Props = $props();
  /** A visita de hoje: o serviço e a hora dela são o melhor palpite para a volta. */
  // svelte-ignore state_referenced_locally
  const hoje = a.compromisso_id ? agenda.comps.get(a.compromisso_id) : undefined;
  // svelte-ignore state_referenced_locally
  const faz = $derived((agenda.prof(a.profissional.id)?.tipos ?? []).flatMap((t) => agenda.tipos.find((x) => x.id === t.id) ?? []));
  const tipo = $derived(servicoDaVolta(faz, hoje?.tipo_id));
  void agenda.buscaCatalogo();
  /** Enquanto ninguém mexe, vale o prazo provável, que pode chegar um instante depois com o catálogo. */
  let quer = $state<number | null>(null);
  const dias = $derived(quer ?? prazoProvavel(pedido, agenda.catalogo?.tipos.find((t) => t.id === hoje?.tipo_id)?.retorno_dias, sessao.sistema.id));
  /** A volta pode já estar na agenda, como na série de sessões: aí é só escrever, sem marcar outra. */
  // svelte-ignore state_referenced_locally
  const ficha = a.paciente.id;
  let leu = $state(false);
  // A série pode ter mudado há pouco: lê de novo, sem esperar o minuto.
  void quemSao.busca(ficha, true).then(() => (leu = true));
  const ja = $derived(leu ? quemSao.de(ficha)?.proximos.find((x) => x.profissional_id === a.profissional.id && partes(x.inicio, sessao.fuso).dia > sessao.hoje) : undefined);
  let vagas = $state.raw<Vaga[] | null>(null);
  let erro = $state('');
  let qual = $state.raw<Vaga | null>(null);
  let indo = $state(false);
  /** Quem cuida da própria agenda marca daqui mesmo, sem sair da consulta. */
  const marca = $derived(sessao.pode('EditarAgenda'));
  const alvo = $derived(semDomingo(somaDias(sessao.hoje, dias)));
  $effect(() => {
    if (!tipo || !leu) return;
    const nova = marca && !ja;
    const base = { profissional_id: a.profissional.id, tipo_id: tipo.id };
    const [d, hora] = [alvo, hoje && partes(hoje.inicio, sessao.fuso).min];
    const desde = somaDias(d, -2) > sessao.hoje ? somaDias(d, -2) : sessao.hoje;
    const c = new AbortController();
    const livres = (q: object): Promise<Vaga[]> => le<{ itens: Vaga[] }>(`/agenda/vagas${busca({ ...base, ...q })}`, { sinal: c.signal }).then((r) => r.itens);
    const t = setTimeout(() => {
      vagas = null;
      qual = null;
      erro = '';
      // Do dia pedido em diante, e um pouco antes. A resposta vai até sessenta horários, e um pedido só parava antes do dia.
      Promise.all([hora === undefined ? [] : livres({ de: desde, dias: 7, minuto: hora }), livres({ de: d, dias: 5 }), desde < d ? livres({ de: desde, dias: 2 }) : []]).then(
        ([iguais, depois, antes]) => {
          const r = escolheVagas(iguais, [...antes, ...depois], d, sessao.fuso);
          vagas = r.vagas;
          if (nova) qual = r.melhor;
        },
        (e) => c.signal.aborted || (erro = recado(e)),
      );
    }, 250);
    return () => {
      clearTimeout(t);
      c.abort();
    };
  });
  /** O horário entra na agenda e a frase entra no texto. A consulta continua onde estava. */
  async function marcaAqui(fecha: () => void): Promise<void> {
    if (!qual || !tipo || indo) return;
    indo = true;
    erro = '';
    const v = qual, sala = agenda.salas.some((s) => s.id === v.sala_id) ? v.sala_id : null;
    const x = await agenda.marca({ id: este, paciente: { id: a.paciente.id, nome: a.paciente.nome }, profissional_id: v.profissional_id, sala_id: sala, tipo_id: tipo.id, inicio: v.inicio, duracao_min: Math.round((Date.parse(v.fim) - Date.parse(v.inicio)) / 60_000), encaixe: false, nota: null, espera_id: null });
    indo = false;
    if (x) return void (erro = x.message);
    // Se a resposta de um toque anterior se perdeu, o horário que vale é o que o servidor guardou, e não o desta vez.
    const feito = agenda.comps.get(este);
    if (feito && Date.parse(feito.inicio) !== Date.parse(v.inicio)) {
      // O recado do pé da tela diria o mesmo, por cima dos botões.
      avisos.fecha();
      return void (ficou = v);
    }
    fecha();
    setTimeout(() => conta(feito?.inicio ?? v.inicio), 150);
  }
  /** O texto diz o horário que está na agenda. */
  const conta = (inicio: string): void => onescreve(`${volta.marcado}: ${fala({ inicio })}.`, partes(inicio, sessao.fuso).dia);
  /** O que a pessoa escolheu por último, quando na agenda ficou outro. */
  let ficou = $state.raw<Vaga | null>(null);
  const guardado = $derived(ficou ? agenda.comps.get(este) : undefined);
  /** O mesmo horário anda para a hora escolhida. Se não der, a tela diz e o de antes continua valendo. */
  async function muda(v: Vaga, fecha: () => void): Promise<void> {
    if (indo) return;
    indo = true;
    const ok = await agenda.move(este, { inicio: v.inicio, profissional_id: v.profissional_id, sala_id: agenda.salas.some((s) => s.id === v.sala_id) ? v.sala_id : null });
    indo = false;
    if (ok) fecha();
  }
  /** Fechar de qualquer jeito escreve o que ficou: o horário já está na agenda. */
  function sai(): void {
    if (guardado) conta(guardado.inicio);
    onfecha();
  }
  /** Já tem horário: a frase entra no texto, e a agenda fica como está. */
  function escreveJa(fecha: () => void): void {
    const i = ja!.inicio;
    fecha();
    setTimeout(() => conta(i), 150);
  }
  // svelte-ignore state_referenced_locally
  const naLista = Boolean(a.compromisso_id) && sessao.tem('retorno_no_prazo');
  /** O mesmo pedido que o Assistente faz: o prazo mora na visita, e a recepção vê em Hoje. Sem visita na agenda, vira tarefa dela. */
  async function pedeRetorno(dia: Dia): Promise<void> {
    if (naLista) {
      const agora = await le<Compromisso>(`/agenda/compromissos/${a.compromisso_id}`);
      agenda.aplica(await pede<Compromisso>('POST', `/agenda/compromissos/${a.compromisso_id}/retorno`, { versao: agora.versao, em: dia }));
    } else if (sessao.tem('recados')) await cria({ texto: `Marcar o retorno de ${a.paciente.nome} até ${diaCurto(dia)}${qual ? `, de preferência às ${horaDe(qual.inicio, sessao.fuso)}` : ''}`, prazo: null, paciente_id: a.paciente.id, para_cargo: 'Recepcao' });
  }
  const temPedido = naLista || sessao.tem('recados');
  async function manda(fecha: () => void): Promise<void> {
    indo = true;
    const dia = qual ? partes(qual.inicio, sessao.fuso).dia : alvo;
    const t = qual ? `${volta.pedido}: ${fala(qual)}.` : `${volta.perto} ${diaLongo(alvo)}.`;
    try {
      await pedeRetorno(dia);
      fecha();
      setTimeout(() => onescreve(t, dia), 150);
      if (temPedido) avisos.mostra('O pedido está com a recepção');
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const fala = (v: { inicio: string }): string => `${diaLongo(partes(v.inicio, sessao.fuso).dia)}, ${horaDe(v.inicio, sessao.fuso)}`;
</script>

<Pop capa="agenda" titulo={volta.nome} sub="Perto de {diaLongo(alvo)}" {de} onfecha={sai}>
  {#snippet children(fecha)}
    {#if ficou && guardado}
      {const v = $derived(ficou)}
      <div class="pilha">
        <p class="erro" role="alert">Ficou marcado para {fala(guardado)}. O primeiro toque já tinha valido quando a resposta se perdeu.</p>
        <button class="bt tinta todo" disabled={indo} {@attach (n) => n.focus()} onclick={() => muda(v, fecha)}>Mudar para {diaCurto(partes(v.inicio, sessao.fuso).dia)} às {horaDe(v.inicio, sessao.fuso)}</button>
        <button class="bt todo" disabled={indo} onclick={fecha}>Ficar com {diaCurto(partes(guardado.inicio, sessao.fuso).dia)} às {horaDe(guardado.inicio, sessao.fuso)}</button>
      </div>
    {:else}
    <div class="pilha">
      {#if ja}<button class="ja sobe" data-foco onclick={() => escreveJa(fecha)}><span class="cresce"><b>{volta.nome === 'Retorno' ? 'Já está marcado' : 'Já está marcada'}: {diaLongo(partes(ja.inicio, sessao.fuso).dia)}, {horaDe(ja.inicio, sessao.fuso)}</b><small>Toque para escrever isto no texto, ou escolha outro horário</small></span></button>{/if}
      <div class="prazos" role="group" aria-label="Daqui a quanto tempo">{#each PRAZOS as x (x.d)}<button class="pilula" data-foco={!ja && x.d === dias ? true : undefined} aria-pressed={x.d === dias} onclick={() => (quer = x.d)}>{x.t}</button>{/each}</div>
      <Passo nome="Daqui a quantos dias" texto="{dias} {dias === 1 ? 'dia' : 'dias'}" menos={dias > 1} mais={dias < 365} onmenos={() => (quer = dias - (dias > 14 ? 5 : 1))} onmais={() => (quer = dias + (dias >= 14 ? 5 : 1))} />
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !vagas}{#if !erro}<p class="apoio" role="status">Procurando horário livre</p>{/if}
      {:else}
        <div class="vagas" role="radiogroup" aria-label="Horários livres">
          {#each vagas as v, i (v.inicio)}
            {const p = $derived(partes(v.inicio, sessao.fuso))}
            <button class="carta sobe" style:--i={i} role="radio" aria-checked={qual === v} onclick={() => (qual = qual === v ? null : v)}><b>{horaDe(v.inicio, sessao.fuso)}</b><span>{alta(diaLongo(p.dia))}</span></button>
          {:else}<p class="apoio">Nada livre nessa semana. Mude os dias.</p>{/each}
        </div>
      {/if}
      {#if marca}
        <button class={['bt todo', { tinta: !ja || qual }]} disabled={indo || !qual} onclick={() => marcaAqui(fecha)}>{qual ? `Marcar ${diaCurto(partes(qual.inicio, sessao.fuso).dia)} às ${horaDe(qual.inicio, sessao.fuso)}` : 'Escolha um horário'}</button>
        <button class="bt solto todo" onclick={() => { pedidos.marcar = { paciente: { id: a.paciente.id, nome: a.paciente.nome }, ...(tipo && { tipo_id: tipo.id }), desde: qual ? partes(qual.inicio, sessao.fuso).dia : alvo, ...(qual && { vaga: { profissional_id: a.profissional.id, inicio: qual.inicio } }) }; fecha(); rota.vai('/agenda'); }}>Escolher na agenda</button>
      {:else}
        <button class={['bt todo', { tinta: !ja || qual }]} disabled={indo} onclick={() => manda(fecha)}>{temPedido ? 'Pedir à recepção e escrever' : 'Escrever nas orientações'}</button>
        <p class="miudo">Isto não reserva o horário. {temPedido ? `A recepção vê o pedido ${naLista ? 'em Hoje, na lista de retornos' : 'nas tarefas'}, e marca.` : 'Quem cuida da agenda marca na saída.'}</p>
      {/if}
    </div>
    {/if}
  {/snippet}
</Pop>

<style>
  .ja {
    display: flex;
    min-height: 52px;
    padding: 9px 14px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--suave);
    text-align: left;
  }
  .ja b {
    display: block;
    font-weight: 600;
  }
  .ja small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .prazos {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }
  .prazos .pilula {
    padding: 0;
    text-align: center;
  }
  .vagas {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .carta {
    display: grid;
    gap: 1px;
    min-height: 50px;
    padding: 9px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .carta b {
    font-size: 15px;
    font-weight: 600;
    color: var(--tinta);
  }
  .carta[aria-checked='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
</style>
