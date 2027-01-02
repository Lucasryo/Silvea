<script lang="ts">
  import { onMount } from 'svelte';
  import { estaEscrita, naoConheco, naoTem, semAlergia } from '../atendimento/alergia';
  import AlergiaDita from '../atendimento/AlergiaDita.svelte';
  import { registraAlergia } from '../atendimento/alergia';
  import { alergiaContada, alergiasDe } from '../atendimento/linha';
  import { busca, le } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { Leitura } from '../nucleo/leitura.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, duracao, hora, horaDe, idadeDe, instante, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Infusao, ItemInfusao, Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import PopAssina from '../pecas/PopAssina.svelte';
  import AchaRemedio from '../receita/AchaRemedio.svelte';
  import Bolsa from './Bolsa.svelte';
  import { faltaNoItem, horarios, limpo, poltrona, preparo } from './conta';
  import type { Folha } from './estado.svelte';
  import Item from './Item.svelte';
  import Papel from './Papel.svelte';
  import Varal from './Varal.svelte';

  const { p }: { p: Folha } = $props();
  const clinica = $derived(sessao.clinica!);
  const d = $derived(p.dados);
  const nome = $derived(d.paciente.nome_social ?? d.paciente.nome);
  const itens = $derived(p.f.itens);
  const h = $derived(horarios(p.f.inicio, itens));
  const total = $derived(poltrona(itens));
  const comeco = $derived(p.f.inicio ? partes(p.f.inicio, sessao.fuso) : null);
  const fim = $derived(h.reduce((m, x) => Math.max(m, x?.ate ?? 0), 0));
  const passou = $derived(Boolean(p.f.inicio) && Date.parse(p.f.inicio!) < sessao.agora - 10 * 60_000);
  let aberto = $state<string | null>(null);
  const ficha = new Leitura(() => alergiasDe(d.paciente.id));
  const alergias = $derived(ficha.valor?.itens ?? null);
  const perguntada = $derived(ficha.valor?.perguntada ?? null);
  const contada = $derived(alergiaContada(ficha.valor?.contadas ?? [], alergias ?? []));
  const escritas = $derived(ficha.valor?.escritas ?? []);
  const negada = $derived(ficha.valor?.negada_no_texto);
  const releFicha = async (): Promise<void> => { await ficha.le(); await p.recarrega(); };
  const semLer = $derived(ficha.estado === 'pronto' ? undefined : ficha.estado);
  let antes = $state.raw<ItemInfusao[]>([]);
  let pop = $state.raw<{ q: 'alergia' | 'assina'; de: Origem } | { q: 'troca'; k: string; de: Origem } | null>(null);
  const fecha = (): void => void (pop = null);
  const primeira = $derived(itens.find((i) => !i.se_necessario)?.id);

  onMount(() => {
    aberto = p.faltando[0]?.id ?? null;
    void ficha.le();
    // O que já correu antes nesta pessoa fica à mão. Copiar traz tudo, e quem assina confere.
    le<Lista<{ id: string; assinada_em: string | null }>>(`/infusoes${busca({ paciente_id: d.paciente.id })}`)
      .then((l) => l.itens.find((x) => x.assinada_em && x.id !== d.id))
      .then((u) => (u ? le<Infusao>(`/infusoes/${u.id}`) : null))
      .then((u) => void (antes = u?.itens.map(limpo).slice(0, 6) ?? []), () => {});
    return () => ficha.larga();
  });
  /** O pop-out devolve o foco a quem o abriu. Aqui quem segue é a dose: vai para lá depois. */
  function completa(k: string): void {
    aberto = k;
    const i = itens.find((x) => x.id === k);
    const alvo = i && { 'a dose': 'dose', 'o volume': 'vol', 'o tempo': 'min', 'dizer por onde': 'obs' }[faltaNoItem(i)];
    setTimeout(() => document.getElementById(`${alvo ?? 'dose'}-${k}`)?.focus(), 170);
  }
  function comecaEm(min: number): void {
    const passo = Math.max(0, Math.min(1435, min));
    p.poe({ inicio: instante(comeco && !passou ? comeco.dia : sessao.hoje, passo, sessao.fuso) });
  }
  const tem = (i: ItemInfusao): boolean => itens.some((x) => x.medicamento === i.medicamento);
  const estado = $derived({ salvo: 'Rascunho salvo. A sala só vê depois de assinada.', salvando: 'Salvando', sem_conexao: 'Sem conexão. Guardado neste computador', conflito: 'Conferindo com o servidor', recusado: p.recusa || 'Não foi salva' }[p.estado]);
  const fora = $derived(itens.filter((i) => !i.medicamento_id).map((i) => i.medicamento));
</script>

<div class="pagina sem-papel">
  <header class="linha larga quebra">
    <div>
      <h1>Infusão de <Pessoa id={d.paciente.id} {nome} /></h1>
      <p class="linha quebra apoio">{[idadeDe(d.paciente, sessao.hoje), `com ${d.profissional.nome}`].filter(Boolean).join(', ')}<span class="etiqueta">Rascunho</span></p>
    </div>
    {#if semLer === 'falhou' && !alergias}<button class="cartao carta alergia sobe" onclick={() => void ficha.le()}><Icone nome="alerta" /><span><b>Não deu para ler as alergias</b><small>Toque para tentar de novo</small></span></button>
    {:else if alergias}<button class={['cartao carta alergia sobe', { tem: alergias.length || contada || escritas.length }]} onclick={(e) => (pop = { q: 'alergia', de: origemDe(e) })}><Icone nome={alergias.length || contada || escritas.length ? 'alerta' : perguntada ? 'certo' : 'duvida'} /><span><b>{alergias.length ? `Alergia a ${alergias.map((a) => a.substancia.toLowerCase()).join(', ')}` : semAlergia(perguntada, Boolean(contada || escritas.length), negada)}</b><small>{escritas[0] ? `${estaEscrita(escritas[0])}. Toque para conferir` : contada ? `Contou alergia a ${contada}. Toque para conferir` : alergias.length ? naoConheco(alergias) || 'Confiro cada bolsa com ela, e o diluente também' : perguntada ? naoTem(perguntada) : 'Pergunte, e toque para guardar'}</small></span></button>{/if}
  </header>
  <div class="meio">
    <div class="esq">
      {#if escritas.length}<AlergiaDita paciente={d.paciente.id} {nome} {escritas} onmuda={releFicha} />{/if}
      {#if itens.length}
        <section aria-label="Tempo de poltrona">
          <div class="linha larga quebra">
            <h2>{plural(itens.length, 'item', 'itens')}, na ordem</h2>
            <p class="tempo"><strong>{duracao(total)}</strong> de poltrona{#if comeco && fim}, {comeco.dia === sessao.hoje ? '' : `${diaFalado(comeco.dia, sessao.hoje)}, `}das {hora(comeco.min)} às {horaDe(fim, sessao.fuso)}{/if}</p>
          </div>
          <Varal {itens} inicio={p.f.inicio} {aberto} onabre={(k) => (aberto = aberto === k ? null : k)} />
        </section>
      {:else}
        <div class="vazio sobe"><Bolsa nivel={0} cor="#D9D7D1" w={64} /><div><h2>A folha está em branco</h2><p class="apoio">Busque o primeiro medicamento. A ordem daqui é a ordem da poltrona.</p></div></div>
      {/if}
      <AchaRemedio injetavel ja={itens.flatMap((i) => (i.medicamento_id ? [i.medicamento_id] : []))} foco={!itens.length} onescolhe={(m) => completa(p.inclui(m))} />
      {#if antes.length}
        <section aria-label="Da última folha desta pessoa"><h3>Da última folha desta pessoa</h3><div class="favs">{#each antes as i, n (i.id)}{const ja = $derived(tem(i))}<button class="cartao carta linha sobe" style:--i={n} disabled={ja} onclick={() => (aberto = p.inclui({ id: i.medicamento_id, nome: i.medicamento }, i))}><span class="cresce"><b class="corta">{i.medicamento} {i.dose}</b><small class="corta">{ja ? 'Já na folha' : preparo(i)}</small></span></button>{/each}</div></section>
      {/if}
      {#if itens.length}
        <ol>{#each itens as i, n (i.id)}<Item {i} {n} total={itens.length} hora={h[n] ?? null} aberto={aberto === i.id} primeira={i.id === primeira} avisos={p.avisos.filter((a) => a.chave === i.id)}
          onabre={() => (aberto = aberto === i.id ? null : i.id)} onmuda={(x) => p.muda(i.id, x)} onanda={(x) => p.anda(i.id, x)} ontira={() => avisos.mostra(`${i.medicamento} saiu da folha`, p.tira(i.id))} ontroca={(de) => (pop = { q: 'troca', k: i.id, de })} />{/each}</ol>
      {/if}
      <div class="textos">
        <label class="campo"><span>Indicação</span><input class="entrada" maxlength="500" value={p.f.indicacao} oninput={(e) => p.poe({ indicacao: e.currentTarget.value })} /></label>
        <label class="campo"><span>Orientações para a sala</span><input class="entrada" maxlength="1000" value={p.f.orientacao} oninput={(e) => p.poe({ orientacao: e.currentTarget.value })} /></label>
      </div>
    </div>
    <aside class="pilha">
      <section class={['cartao comeca', { passou }]}>
        <h3>{passou ? 'A hora de começar já passou' : 'Começa às'}</h3>
        <div class="linha"><button class="bt so" aria-label="Cinco minutos antes" onclick={() => comecaEm((comeco?.min ?? sessao.minuto) - 5)}><Icone nome="menos" /></button><strong class="cresce" aria-live="polite">{comeco ? hora(comeco.min) : 'sem hora'}</strong><button class="bt so" aria-label="Cinco minutos depois" onclick={() => comecaEm((comeco?.min ?? sessao.minuto) + 5)}><Icone nome="mais" /></button></div>
        <button class={['bt todo', { solto: !passou }]} onclick={() => comecaEm(Math.ceil((sessao.minuto + 5) / 5) * 5)}>Daqui a pouco, {hora(Math.min(1435, Math.ceil((sessao.minuto + 5) / 5) * 5))}</button>
      </section>
      <div class="previa"><p class="miudo">Prévia da folha, ao vivo</p><Papel {d} {itens} inicio={p.f.inicio} indicacao={p.f.indicacao} orientacao={p.f.orientacao} alergias={(alergias ?? []).map((a) => a.substancia.toLowerCase())} {perguntada} {clinica} /></div>
      {#if p.faltando[0]}<button class="falta linha" onclick={() => completa(p.faltando[0]!.id)}><span class="cresce">{p.faltando[0].medicamento}: falta {faltaNoItem(p.faltando[0])}</span><b>Completar</b></button>{/if}
      <button class="bt tinta todo" disabled={!itens.length} onclick={(e) => (pop = { q: 'assina', de: origemDe(e) })}>Assinar e enviar para a sala</button>
      <button class="bt solto todo" onclick={() => rota.vai('/infusao')}>Voltar para a sala</button>
      <p class={['miudo meio-texto', { erro: p.estado === 'recusado' }]} role="status">{estado}</p>
    </aside>
  </div>
</div>

{#if pop?.q === 'alergia'}
  <!-- A janela da alergia só chega quando se abre: a folha de veia não a carrega à toa. -->
  {#await import('../atendimento/PopAlergia.svelte') then { default: PopAlergia }}<PopAlergia paciente={d.paciente.id} {nome} {escritas} {negada} alergias={alergias ?? []} {perguntada} substancia={contada ?? ''} de={pop.de} leitura={!registraAlergia()} onfecha={fecha} onmuda={releFicha} />{/await}
{:else if pop?.q === 'troca'}
  {const k = $derived(pop.k)}
  <Pop titulo="Trocar {itens.find((i) => i.id === k)?.medicamento ?? 'o medicamento'}" sub="A dose e o preparo começam em branco: são de outro remédio." de={pop.de} largura={420} onfecha={fecha}>
    {#snippet children(f)}<AchaRemedio injetavel foco solta onescolhe={(m) => { const q = k; p.troca(q, m); f(); completa(q); }} />{/snippet}
  </Pop>
{:else if pop?.q === 'assina'}
  {const de = $derived(pop.de)}
  {#snippet daFicha()}<AlergiaDita paciente={d.paciente.id} {nome} {escritas} onmuda={releFicha} />{/snippet}
  <PopAssina titulo="Assinar e enviar para a sala" sub="{plural(itens.length, 'item', 'itens')} para {nome}, {duracao(total)} de poltrona" {de} {contada} {semLer} onler={() => void ficha.le()} oncontada={() => (pop = { q: 'alergia', de })} ficha={daFicha} espera={escritas.length > 0} vazia={!itens.length} {fora} faltas={p.faltando.map((i) => ({ chave: i.id, texto: `${i.medicamento}: falta ${faltaNoItem(i)}` }))}
    itens={itens.map((i) => ({ chave: i.id, nome: `${i.medicamento} ${i.dose}`.trim(), frase: [preparo(i), i.via === 'ev' && i.minutos ? `em ${i.minutos} min` : '', i.se_necessario ? 'só se precisar' : ''].filter(Boolean).join(', '), nota: i.observacao, total: '', trecho: '' }))}
    avisos={p.avisos.map((a) => ({ ...a, nome: itens.find((i) => i.id === a.chave)?.medicamento ?? '' }))} ok="Nenhum aviso para esta folha" nota="Depois de assinada, a folha não muda. Para mudar, suspenda e faça outra. A via impressa leva a sua assinatura à mão."
    acao="Assinar e enviar" onfecha={fecha} onabre={completa} ontroca={(k) => (pop = { q: 'troca', k, de })} onassina={(pin, c) => p.assina(pin, c)} onpronto={() => festa.mostra('Folha assinada', 'A sala já recebeu.')} />
{/if}

<style>
  .meio {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 36px;
    align-items: start;
    margin-top: 22px;
  }
  .esq {
    display: grid;
    gap: 22px;
  }
  .esq > :global(*) {
    min-width: 0;
  }
  h1 {
    margin-bottom: 4px;
  }
  h3 {
    margin-bottom: 8px;
  }
  .alergia {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 50px;
    padding: 8px 18px;
  }
  .alergia.tem {
    border-color: transparent;
    background: var(--critico-suave);
    color: var(--critico);
  }
  .tem small {
    color: inherit;
  }
  b,
  strong {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  section > .linha.larga {
    margin-bottom: 12px;
  }
  .tempo {
    color: var(--tinta-2);
  }
  .tempo strong {
    font-size: 16px;
    color: var(--tinta);
  }
  .vazio {
    display: flex;
    align-items: center;
    gap: 22px;
    padding: 22px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .favs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 10px;
  }
  .favs button {
    min-height: 50px;
    padding: 8px 14px;
  }
  .favs b {
    display: block;
  }
  .textos {
    display: grid;
    grid-template-columns: 0.7fr 1fr;
    gap: 12px;
  }
  .comeca {
    padding: 14px 16px 8px;
  }
  .comeca.passou {
    border-color: var(--ambar);
    padding-bottom: 14px;
  }
  .comeca strong {
    font-size: 22px;
    text-align: center;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.03em;
  }
  .comeca .bt.todo {
    margin-top: 8px;
  }
  .previa {
    display: grid;
    gap: 8px;
    padding: 14px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .falta {
    width: 100%;
    min-height: var(--alvo-g);
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .meio-texto {
    text-align: center;
  }
  @media (max-width: 1180px) {
    .meio {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 760px) {
    .textos {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
