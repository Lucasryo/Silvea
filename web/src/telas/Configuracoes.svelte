<script lang="ts">
  import { onMount } from 'svelte';
  import PopAjuste from '../config/PopAjuste.svelte';
  import PopFeriado from '../config/PopFeriado.svelte';
  import Semana from '../config/Semana.svelte';
  import type { Ajuste, Horarios } from '../gestao/tipos';
  import { casa } from '../menu/frase';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { TELAS } from '../nucleo/telas';
  import { MESES } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Trecho from '../pecas/Trecho.svelte';

  /** Como a clínica funciona, escrito em frases. O trecho sublinhado se toca para mudar. */
  let ajustes = $state.raw<Ajuste[] | null>(null);
  let h = $state.raw<Horarios | null>(null);
  let erro = $state('');
  let texto = $state('');
  let pop = $state.raw<{ q: 'ajuste'; a: Ajuste; de: Origem } | { q: 'feriado'; de: Origem } | null>(null);
  const cuida = $derived(sessao.pode('GerenciarEquipe'));
  const configura = $derived(sessao.pode('ConfigurarModulos'));
  async function busca(): Promise<void> {
    try {
      const [a, b] = await Promise.all([le<{ itens: Ajuste[] }>('/ajustes'), sessao.pode('VerAgenda') ? le<Horarios>('/horarios') : null]);
      ajustes = a.itens;
      h = b;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());

  const min = (v: string | number): string => `${v} minutos`;
  const eu = (x: string): ((v: string | number) => string) => (v) => (v === x ? x : String(v));
  /** Cada ajuste como a clínica falaria. O que chegar novo do servidor aparece com o nome dele. */
  const FRASES: Record<string, { antes: string; depois: string; diz: (v: string | number) => string; busca: string }> = {
    desconto_livre: { antes: 'Desconto de até ', depois: ' não pede aprovação da gerência.', diz: (v) => `${(Number(v) / 100).toLocaleString('pt-BR')}%`, busca: 'dinheiro orçamento aprovar' },
    falta_min: { antes: 'Depois de ', depois: ' sem chegar, a agenda sugere marcar a falta.', diz: min, busca: 'atraso agenda' },
    parado_min: { antes: 'A tela trava depois de ', depois: ' parada.', diz: min, busca: 'seguranca bloqueio computador' },
    papel: { antes: 'As folhas saem em papel ', depois: '.', diz: (v) => String(v).toUpperCase(), busca: 'impressora impressao tamanho' },
    horario_mensagens: { antes: 'Mensagem para paciente, só ', depois: '.', diz: (v) => (v === '8a18' ? 'das 8h às 18h' : v === '8a20' ? 'das 8h às 20h' : String(v)), busca: 'whatsapp celular' },
    encarregado_dados: { antes: 'Quem responde pelos dados pessoais é ', depois: '.', diz: (v) => String(v) || 'ninguém ainda', busca: 'lgpd privacidade encarregado' },
  };
  const frase = (a: Ajuste): (typeof FRASES)[string] => FRASES[a.chave] ?? { antes: `${a.nome}: `, depois: '.', diz: eu(''), busca: '' };
  async function guarda(a: Ajuste, valor: string | number): Promise<void> {
    const antes = a.valor;
    const troca = (n: Ajuste): void => void (ajustes = ajustes!.map((x) => (x.chave === n.chave ? { ...x, ...n } : x)));
    try {
      const n = await pede<Ajuste>('PUT', `/ajustes/${a.chave}`, { valor, versao: a.versao });
      troca(n);
      const f = frase(a);
      avisos.mostra(`${f.antes}${f.diz(valor)}${f.depois}`, () => void guarda({ ...a, ...n }, antes).catch((e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      if (ehErro(e, 'versao_antiga')) await busca();
      throw e;
    }
  }
  const data = (d: string): string => `${Number(d.slice(8))} de ${MESES[Number(d.slice(5, 7)) - 1]}`;
  async function reabre(f: { dia: string; nome: string }): Promise<void> {
    try {
      await pede('DELETE', `/feriados/${f.dia}`);
      h = { ...h!, feriados: h!.feriados.filter((x) => x.dia !== f.dia) };
      avisos.mostra(`${data(f.dia)} está aberto de novo.`, () => void pede('PUT', `/feriados/${f.dia}`, { nome: f.nome, manter: true }).then(() => poe(f), (e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const poe = (f: { dia: string; nome: string }): void => void (h = { ...h!, feriados: [...h!.feriados.filter((x) => x.dia !== f.dia), f].sort((a, b) => (a.dia < b.dia ? -1 : 1)) });
  const acha = $derived((t: string): boolean => !texto.trim() || casa(t, texto));
  const filhas = $derived(TELAS.filter((t) => t.dentro === 'configuracoes' && t.pode() && acha(`${t.nome} ${t.palavras ?? ''} ${t.diz ?? ''}`)));
  const vistos = $derived((ajustes ?? []).filter((a) => acha(`${a.nome} ${frase(a).antes}${frase(a).depois} ${frase(a).busca}`)));
  const verSemana = $derived(h && acha('horario abre fecha funciona segunda terça quarta quinta sexta sábado domingo expediente'));
  const verFeriado = $derived(h && acha('feriado feriados folga recesso natal fechar dia carnaval'));
</script>

<div class="pagina">
  <header>
    <h1>Configurações</h1>
    <label class="busca"><Icone nome="busca" /><input type="search" placeholder="O que você quer mudar? Logo, horário de sábado, desconto" aria-label="O que você quer mudar?" bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && filhas.length === 1 && !vistos.length) rota.vai(`/${filhas[0]!.raiz}`); }} /></label>
  </header>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}

  <nav aria-label="Mais ajustes">
    {#each filhas as t, i (t.raiz)}<a class="cartao carta sobe" style:--i={i} href="/{t.raiz}" onclick={(e) => { e.preventDefault(); rota.vai(`/${t.raiz}`); }}><span class="ic"><Icone nome={t.icone} t={22} /></span><b>{t.nome}</b>{#if t.diz}<small>{t.diz}</small>{/if}</a>{/each}
  </nav>

  {#if verSemana}<section class="sobe" style:--i={2}><Semana v={h!.dias} pode={cuida} onmudou={(n) => (h = { dias: n.dias, feriados: n.feriados.length ? n.feriados : h!.feriados })} /></section>{/if}
  {#if verFeriado}
    <section class="sobe" style:--i={3}>
      <h2>{h!.feriados.length ? 'Dias em que não abre' : 'Nenhum dia fechado daqui para a frente'}</h2>
      <ul class="dias">
        {#each h!.feriados as f (f.dia)}<li><b>{data(f.dia)}</b><small>{f.nome}</small>{#if cuida}<button class="bt solto so" aria-label="Abrir em {data(f.dia)}" onclick={() => reabre(f)}><Icone nome="x" t={16} /></button>{/if}</li>{/each}
        {#if cuida}<li class="mais"><button class="bt" onclick={(e) => (pop = { q: 'feriado', de: origemDe(e) })}><Icone nome="mais" t={18} />Fechar um dia</button></li>{/if}
      </ul>
    </section>
  {/if}
  {#if vistos.length}
    <section class="sobe" style:--i={4}>
      <h2>Como a clínica funciona</h2>
      <ul class="frases">
        {#each vistos as a (a.chave)}{const f = $derived(frase(a))}
          <li><p>{f.antes}{#if configura}<Trecho onabre={(e) => (pop = { q: 'ajuste', a, de: origemDe(e) })}>{f.diz(a.valor)}</Trecho>{:else}<b>{f.diz(a.valor)}</b>{/if}{f.depois}</p>{#if !a.cumpre}<span class="etiqueta">guardado, ainda sem efeito</span>{/if}</li>
        {/each}
      </ul>
    </section>
  {/if}
  {#if ajustes && texto.trim() && !vistos.length && !filhas.length && !verSemana && !verFeriado}<p class="apoio">Nada com "{texto.trim()}". Tente outra palavra, como horário, cor ou senha.</p>{/if}
</div>

{#if pop?.q === 'ajuste'}{const a = $derived(pop.a)}<PopAjuste {a} titulo={a.nome} diz={frase(a).diz} de={pop.de} onfecha={() => (pop = null)} onguarda={(v) => guarda(a, v)} />
{:else if pop}<PopFeriado tem={h!.feriados.map((f) => f.dia)} de={pop.de} onfecha={() => (pop = null)} onpronto={(f) => { poe(f); avisos.mostra(`${data(f.dia)} fechado na agenda.`, () => void reabre(f)); }} />{/if}

<style>
  .pagina {
    max-width: 1080px;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 16px 36px;
    margin-bottom: 24px;
  }
  .busca {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1 1 320px;
    height: 54px;
    padding: 0 16px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .busca:focus-within {
    border-color: var(--cor);
    background: #fff;
    box-shadow: 0 0 0 1px var(--cor);
  }
  input {
    flex: 1;
    min-width: 0;
    height: var(--alvo);
    border: 0;
    outline: 0;
    background: none;
    color: var(--tinta);
    font-size: 14.5px;
  }
  nav {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
    gap: 12px;
  }
  nav a {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 14px;
    align-content: center;
    align-items: center;
    padding: 14px 16px;
    color: inherit;
    text-decoration: none;
  }
  .ic {
    display: grid;
    place-items: center;
    grid-row: 1 / 3;
    width: var(--alvo);
    height: var(--alvo);
    border-radius: var(--r);
    background: var(--suave);
    color: var(--link);
  }
  nav b:last-child {
    grid-row: 1 / 3;
  }
  nav small {
    line-height: 1.35;
  }
  section {
    margin-top: 40px;
  }
  h2 {
    margin-bottom: 10px;
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .dias {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .dias li:not(.mais) {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    padding: 0 0 0 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .dias li:not(:has(button)) {
    padding-right: 16px;
  }
  .frases li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 2px 16px;
    min-height: 50px;
    padding: 6px 0;
    border-top: 1px solid var(--linha);
  }
  .frases li:last-child {
    border-bottom: 1px solid var(--linha);
  }
  .frases p {
    font-size: 15px;
  }
</style>
