<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id, Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Conselhos from './Conselhos.svelte';
  import Esperas from './Esperas.svelte';
  import { ha, lugar, PAPEIS, quando, type Eu, type Papel } from './console';

  /** Quem está dentro, quem tentou entrar e o que segura a porta. O que falta vem primeiro. */
  interface Tudo {
    sessoes: { id: Id; quem: string; papel: Papel; criada_em: Instante; vista_em: Instante; origem: string | null; aparelho: string | null; esta: boolean }[];
    entradas: { i: number; pedidos: number; recusadas: number }[];
    redes: { origem: string; vezes: number; painel: boolean; ultima: Instante; clinica: string | null; clinicas: number }[];
    clinicas: { id: Id; nome: string; pessoas: number; com_fator: number; sessoes: number; presas: number }[];
    travas: { certo: boolean; titulo: string; texto: string }[];
  }
  const { eu }: { eu: Eu } = $props();
  let v = $state.raw<Tudo | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let pop = $state.raw<{ q: 'outras' | Tudo['sessoes'][number]; de: Origem } | null>(null);
  const olha = (): Promise<void> => le<Tudo>('/plataforma/seguranca').then((r) => void ((v = r), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void olha());
  const travas = $derived([...(v?.travas ?? [])].sort((a, b) => Number(a.certo) - Number(b.certo)));
  const faltam = $derived(travas.filter((t) => !t.certo).length);
  const casas = $derived([...(v?.clinicas ?? [])].filter((c) => c.pessoas).sort((a, b) => a.com_fator / a.pessoas - b.com_fator / b.pessoas || b.pessoas - a.pessoas));
  const gente = $derived(casas.reduce((t, c) => ({ p: t.p + c.pessoas, f: t.f + c.com_fator, s: t.s + c.sessoes }), { p: 0, f: 0, s: 0 }));
  const pico = $derived(Math.max(1, ...(v?.entradas ?? []).map((e) => e.pedidos)));
  const recusadas = $derived((v?.entradas ?? []).reduce((t, e) => t + e.recusadas, 0));
  async function fecha(caminho: string, disse: string, sai: () => void): Promise<void> {
    indo = true;
    try {
      await pede('DELETE', caminho, undefined, { repete: false });
      sai();
      avisos.mostra(disse);
      await olha();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
  }
</script>

<div class="pagina-p tudo">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
  {#if !v}{#if !erro}<Osso n={8} />{/if}
  {:else}
    <section><h2>{faltam ? `${plural(faltam, 'trava aberta', 'travas abertas')} de ${travas.length}` : `As ${travas.length} travas estão fechadas`}</h2>
      <ul class="travas">{#each travas as t (t.titulo)}<li class={{ falta: !t.certo }}><b>{t.titulo}<span class={['etiqueta', t.certo ? 'feito' : 'atencao']}>{t.certo ? 'Certo' : 'Falta'}</span></b><p>{t.texto}</p></li>{/each}</ul></section>

    <Esperas />
    <Conselhos />

    <section><h3 class="linha"><span class="cresce">Quem da Silvea está dentro</span>{#if v.sessoes.length > 1}<button class="bt solto" onclick={(e) => (pop = { q: 'outras', de: origemDe(e) })}>Sair de todos os outros lugares</button>{/if}</h3>
      <Tabela nome="Sessões abertas">
        {#snippet alto()}<th>Pessoa</th><th>Aparelho</th><th class="larga">Rede</th><th class="larga">Entrou</th><th>Vista</th><th><span class="so-leitor">Ação</span></th>{/snippet}
        {#snippet linhas()}{#each v!.sessoes as s (s.id)}<tr data-id={s.id}><td class="um"><b>{s.quem}</b> <small>{PAPEIS[s.papel].t}</small></td><td class="tres">{s.aparelho ?? 'Não disse'}</td><td class="larga">{s.origem ?? ''}</td><td class="larga">{quando(s.criada_em)}</td><td class="quatro apagado">{s.esta ? 'É esta' : ha(s.vista_em)}</td><td class="acao">{#if !s.esta && (eu.papel === 'dono' || s.quem === eu.nome)}<button class="bt solto" onclick={(e) => (pop = { q: s, de: origemDe(e) })}>Encerrar</button>{/if}</td></tr>{/each}{/snippet}
      </Tabela></section>

    <div class="dois-lados">
      <section class="bandeja"><header><h3 class="cresce">Entradas em 24 horas</h3><a class="bt solto" href={lugar('registros', { codigo: 'senha_errada' })}>Ver as recusadas</a></header><div class="miolo">
        <p><b>{recusadas ? plural(recusadas, 'recusada', 'recusadas') : 'Nenhuma recusada'}</b>, de {plural(v.entradas.reduce((t, e) => t + e.pedidos, 0), 'tentativa', 'tentativas')}</p>
        <div class="barras" role="img" aria-label="Tentativas de entrar, hora a hora">{#each v.entradas as e (e.i)}<i style:height="{Math.max(3, (e.pedidos / pico) * 100)}%" title="{plural(e.pedidos, 'tentativa', 'tentativas')}, {plural(e.recusadas, 'recusada', 'recusadas')}"><span style:height="{e.pedidos ? (e.recusadas / e.pedidos) * 100 : 0}%"></span></i>{/each}</div>
      </div></section>
      <section class="bandeja"><header><h3>De onde vieram as recusadas, em 7 dias</h3></header><div class="miolo solto">
        {#if v.redes.length}<ul class="redes">{#each v.redes as r (r.origem + r.painel)}<li><span class="cresce"><b>{r.origem}</b><small>{r.painel ? 'Tentou entrar neste painel' : r.clinicas > 1 ? `Em ${r.clinicas} clínicas` : (r.clinica ?? 'Endereço de clínica')}</small></span><span class="fim"><b>{r.vezes}</b><small>{ha(r.ultima)}</small></span></li>{/each}</ul>
        {:else}<p class="vazia">Ninguém errou a senha em sete dias.</p>{/if}
      </div></section>
    </div>

    <section><h3>Código no celular, por clínica</h3><p class="apoio">{gente.f} de {gente.p} pessoas entram com senha e código. {plural(gente.s, 'sessão aberta', 'sessões abertas')} agora. Quem exige é a gerência de cada clínica.</p>
      <Tabela nome="Segundo fator por clínica">
        {#snippet alto()}<th>Clínica</th><th>Com código</th><th class="num">Pessoas</th><th class="num larga">Sessões abertas</th><th class="larga">Presas por senha errada</th>{/snippet}
        {#snippet linhas()}{#each casas as c (c.id)}<tr><td class="um"><a class="nome dedo" href="#clinicas/{c.id}">{c.nome}</a></td><td class="tres"><span class="quanto"><i style:width="{(c.com_fator / c.pessoas) * 100}%"></i></span>{c.com_fator ? `${c.com_fator} de ${c.pessoas}` : 'Ninguém'}</td><td class="num dois">{c.pessoas}</td><td class="num larga">{c.sessoes}</td><td class="larga">{c.presas || ''}</td></tr>{/each}{/snippet}
      </Tabela></section>
  {/if}
</div>
{#if pop}{const q = $derived(pop!.q)}<Pop titulo={q === 'outras' ? 'Sair de todos os outros lugares' : `Encerrar a sessão de ${q.quem}`} sub={q === 'outras' ? 'Só esta tela continua aberta. Vale para as suas sessões.' : 'A tela dela fecha agora. Para entrar de novo, precisa da senha e do código.'} de={pop.de} largura={340} onfecha={() => (pop = null)}>{#snippet children(sai)}<button class="bt critico todo" data-foco disabled={indo} onclick={() => fecha(q === 'outras' ? '/plataforma/sessoes/outras' : `/plataforma/sessoes/${q.id}`, q === 'outras' ? 'Só esta tela continua aberta.' : 'Sessão encerrada.', sai)}>{q === 'outras' ? 'Sair dos outros' : 'Encerrar agora'}</button>{/snippet}</Pop>{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 28px;
  }
  h2 {
    margin-bottom: 12px;
    font-size: 21px;
    letter-spacing: -0.02em;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  .bandeja h3 {
    margin: 0;
    font-size: 13.5px;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .travas {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .travas li {
    padding: 14px 16px;
    box-shadow: 1px 1px var(--linha);
  }
  .travas .falta {
    background: var(--atencao-suave);
  }
  .travas b {
    display: flex;
    justify-content: space-between;
    gap: 10px;
  }
  .travas p {
    margin-top: 4px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .dois-lados {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }
  .barras {
    display: flex;
    align-items: flex-end;
    gap: 3px;
    height: 84px;
    margin-top: 14px;
    border-bottom: 1px solid var(--linha-forte);
  }
  .barras i {
    display: flex;
    align-items: flex-end;
    flex: 1;
    border-radius: 2px 2px 0 0;
    background: #c9cacb;
  }
  .barras span {
    width: 100%;
    background: var(--atencao);
  }
  .miolo.solto {
    padding: 0;
  }
  .redes li {
    display: flex;
    gap: 14px;
    padding: 9px 14px;
  }
  .redes li + li {
    border-top: 1px solid var(--linha);
  }
  .redes b,
  .redes small {
    display: block;
  }
  .fim {
    text-align: right;
  }
  .vazia {
    padding: 14px;
    color: var(--tinta-2);
  }
  .quanto {
    display: inline-block;
    width: 90px;
    height: 6px;
    margin-right: 12px;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
    vertical-align: 1px;
  }
  .quanto i {
    display: block;
    height: 100%;
    background: var(--cor);
  }
  section > .apoio {
    margin: -4px 0 10px;
  }
  @media (max-width: 900px) {
    .dois-lados {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
