<script lang="ts">
  import { onMount } from 'svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { noCampo, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { motivo } from './regra';
  import type { Ficha, ServicoDele } from './tipos';

  /** O que a clínica combinou com o convênio: prazos, o que cada serviço pede e quanto paga. */
  const { id, nome, de, onfecha, onmudou }: { id: Id; nome: string; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  type Aba = 'combinado' | 'pede' | 'precos';
  let aba = $state<Aba>('combinado');
  let f = $state.raw<Ficha | null>(null);
  let erro = $state('');
  let indo = $state(false);
  const PRAZOS = [['enviar_em', 'Para enviar', 'depois do atendimento'], ['paga_em', 'Para eles pagarem', 'depois da entrega'], ['contestar_em', 'Para contestar', 'depois de saber da recusa'], ['responde_em', 'Para responderem', 'depois de contestar']] as const;
  type Prazo = (typeof PRAZOS)[number][0];
  let prazos = $state<Record<Prazo, string>>({ enviar_em: '', paga_em: '', contestar_em: '', responde_em: '' });
  let entrega = $state('');
  let uteis = $state(false);
  let passa = $state(true);
  let contato = $state('');
  let tambem = $state('');
  let contrato = $state<Dia | ''>('');
  let nota = $state('');
  let pede_ = $state<Record<Id, { pede_senha: boolean; papel: string; codigo: string }>>({});
  let precos = $state<Record<Id, number | null>>({});
  let desde = $state<Dia | ''>(sessao.hoje);
  function poe(x: Ficha): void {
    f = x;
    prazos = Object.fromEntries(PRAZOS.map(([k]) => [k, x[k] === null ? '' : String(x[k])])) as Record<Prazo, string>;
    [entrega, uteis, passa, contato, tambem, contrato, nota] = [x.dia_entrega === null ? '' : String(x.dia_entrega), x.dias_uteis, x.cai_no_util, x.contato ?? '', x.tambem.join(', '), x.contrato_em ?? '', x.observacao ?? ''];
    pede_ = Object.fromEntries(x.servicos.map((s) => [s.procedimento_id, { pede_senha: s.pede_senha, papel: s.papel ?? '', codigo: s.codigo ?? '' }]));
    precos = Object.fromEntries(x.servicos.map((s) => [s.procedimento_id, s.preco]));
  }
  const busca = (): Promise<void> => le<Ficha>(`/convenios/${id}`).then(poe, (e) => void (erro = recado(e)));
  onMount(() => void busca());
  const numero = (t: string): number | null => (/^\d{1,3}$/.test(t.trim()) ? Number(t) : null);
  const ruim = $derived(PRAZOS.some(([k]) => prazos[k].trim() && !(numero(prazos[k]) && numero(prazos[k])! <= 730)) || Boolean(entrega.trim() && !(numero(entrega) && numero(entrega)! <= 31)));
  const mudouPede = $derived((f?.servicos ?? []).filter((s) => { const x = pede_[s.procedimento_id]!; return x.pede_senha !== s.pede_senha || x.papel.trim() !== (s.papel ?? '') || x.codigo.trim() !== (s.codigo ?? ''); }));
  const mudouPreco = $derived((f?.servicos ?? []).filter((s) => precos[s.procedimento_id] !== s.preco));
  async function manda(metodo: 'PUT' | 'POST', fim: string, corpo: unknown, diz: (x: Ficha) => string): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      const x = await pede<Ficha>(metodo, `/convenios/${id}/${fim}`, corpo);
      poe(x);
      avisos.mostra(diz(x));
      onmudou();
    } catch (e) {
      erro = ehErro(e, 'versao_antiga') ? 'Alguém mexeu nesta ficha agora. Confira o que mudou.' : recado(e);
      if (ehErro(e, 'versao_antiga')) void busca();
    } finally {
      indo = false;
    }
  }
  const combina = (): Promise<void> => manda('PUT', 'ficha', { versao: f!.versao, ...Object.fromEntries(PRAZOS.map(([k]) => [k, numero(prazos[k])])), dia_entrega: numero(entrega), dias_uteis: uteis, cai_no_util: passa, contato: contato.trim() || null, tambem: tambem.split(',').map((t) => t.trim()).filter(Boolean), contrato_em: contrato || null, observacao: nota.trim() || null }, () => 'Combinado guardado. Os prazos já valem');
  const pedeIsso = (): Promise<void> => manda('PUT', 'servicos', { itens: mudouPede.map((s) => { const x = pede_[s.procedimento_id]!; return { procedimento_id: s.procedimento_id, pede_senha: x.pede_senha, papel: x.papel.trim() || null, codigo: x.codigo.trim() || null }; }) }, () => 'Guardado. A recepção já é avisada ao marcar');
  const paga = (): Promise<void> => manda('POST', 'precos', { de: desde, itens: mudouPreco.map((s) => ({ procedimento_id: s.procedimento_id, preco: precos[s.procedimento_id] })) }, (x) => (x.mudaram ? `Preço novo, e ${plural(x.mudaram, 'atendimento acertado', 'atendimentos acertados')}` : desde > sessao.hoje ? `Vale a partir de ${diaCurto(desde)}` : 'Preço novo guardado'));
  const valeHoje = (s: ServicoDele): string => (s.preco === null ? `tabela ${reais(s.tabela)}` : `desde ${diaCheio(s.desde!)}, tabela ${reais(s.tabela)}`) + (s.depois_em ? `. Em ${diaCurto(s.depois_em)} passa a ${s.depois === null ? 'tabela' : reais(s.depois)}` : '');
</script>

<Pop titulo={nome} sub={f?.aniversario ? `O contrato faz aniversário em ${diaCheio(f.aniversario)}` : 'O que está no contrato manda nos prazos e nos avisos.'} tipo="gaveta" largura={560} {de} {onfecha}>
  {#snippet children()}
    {#if f}
      <div class="pilha">
        <Abas nome="Partes da ficha" opcoes={[{ v: 'combinado', t: 'Combinado' }, { v: 'pede', t: 'O que pede' }, { v: 'precos', t: 'Quanto paga' }]} valor={aba} onmuda={(v) => { aba = v; erro = ''; }} />
        {#if aba === 'combinado'}
          <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); if (pode && !ruim) void combina(); }}>
            <fieldset disabled={!pode}>
              <legend class="so-leitor">Prazos em dias</legend>
              <div class="prazos">{#each PRAZOS as [k, t, d] (k)}<label class="campo"><span>{t}</span><span class="dias"><input class="entrada" inputmode="numeric" maxlength="3" autocomplete="off" placeholder="sem prazo" aria-describedby="{k}d" bind:value={prazos[k]} />{#if prazos[k].trim()}<i>dias</i>{/if}</span><small id="{k}d">{d}</small></label>{/each}</div>
              <label class="sim"><input type="checkbox" bind:checked={uteis} /><span>O contrato conta só dias úteis</span></label>
              {#if !uteis}<label class="sim"><input type="checkbox" bind:checked={passa} /><span>Prazo que cai em feriado ou fim de semana passa ao próximo dia útil</span></label>{/if}
              <div class="dois">
                <label class="campo"><span>Dia do mês da entrega</span><input class="entrada" inputmode="numeric" maxlength="2" autocomplete="off" placeholder="Qualquer dia" bind:value={entrega} /></label>
                <label class="campo"><span>Contrato desde</span><input class="entrada" type="date" bind:value={contrato} /></label>
              </div>
              <label class="campo"><span>Com quem falar</span><input class="entrada" maxlength="300" autocomplete="off" placeholder="Nome, telefone ou portal" bind:value={contato} /></label>
              <label class="campo"><span>Outros nomes que aparecem nas fichas</span><input class="entrada" maxlength="400" autocomplete="off" placeholder="Separe com vírgula" bind:value={tambem} /></label>
              <label class="campo"><span>Observação</span><textarea class="entrada" rows="2" maxlength="1000" bind:value={nota}></textarea></label>
            </fieldset>
            {#if ruim}<p class="erro" role="alert">Os prazos vão de 1 a 730 dias, e o dia da entrega de 1 a 31.</p>{/if}
            {#if pode}<button class="bt tinta todo" disabled={indo || ruim}>Guardar o combinado</button>{/if}
          </form>
          {#if f.motivos.length}<section class="motivos"><h3>O que mais negam, em um ano</h3><ul>{#each f.motivos as m (m.motivo)}<li><span class="cresce">{motivo(m.motivo)}</span><span class="apoio">{plural(m.vezes, 'vez', 'vezes')}{m.voltou ? `, voltaram ${reais(m.voltou)}` : ''}</span><b>{reais(m.valor)}</b></li>{/each}</ul></section>{/if}
        {:else if aba === 'pede'}
          <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); if (mudouPede.length) void pedeIsso(); }}>
            <p class="apoio">A recepção vê isto ao marcar, e quem atende vê antes de encerrar.</p>
            <ul class="servicos">{#each f.servicos as s (s.procedimento_id)}{const x = $derived(pede_[s.procedimento_id]!)}
              <li><label class="sim"><input type="checkbox" disabled={!pode} bind:checked={x.pede_senha} /><b class="cresce">{s.nome}</b><span class="apoio">{x.pede_senha ? 'pede senha' : 'sem senha'}</span></label>
                <div class="dois"><input class="entrada" maxlength="200" disabled={!pode} placeholder="Papel que vai junto" aria-label="Papel que vai junto com {s.nome}" bind:value={x.papel} /><input class="entrada" maxlength="40" disabled={!pode} placeholder="Código no convênio" aria-label="Código de {s.nome} neste convênio" bind:value={x.codigo} /></div></li>{/each}</ul>
            {#if pode}<button class="bt tinta todo" disabled={indo || !mudouPede.length}>{mudouPede.length ? `Guardar em ${plural(mudouPede.length, 'serviço', 'serviços')}` : 'Guardar'}</button>{/if}
          </form>
        {:else}
          <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); if (mudouPreco.length && desde) void paga(); }}>
            <p class="apoio">Vazio vale o preço da tabela da clínica. O que foi feito antes do dia escolhido continua com o preço de antes.</p>
            <ul class="servicos">{#each f.servicos as s (s.procedimento_id)}<li class="preco"><span class="cresce"><b>{s.nome}</b><small>{valeHoje(s)}</small></span>{#if pode}<span class="quanto"><CampoReais escondido vazio={noCampo(s.tabela)} rotulo="Quanto {nome} paga por {s.nome}" valor={precos[s.procedimento_id] ?? null} onmuda={(v) => (precos[s.procedimento_id] = v)} /></span>{:else}<b>{reais(s.preco ?? s.tabela)}</b>{/if}</li>{/each}</ul>
            {#if pode && mudouPreco.length}<div class="sobe pilha"><Quando nome="Vale a partir de" opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: `${sessao.hoje.slice(0, 7)}-01`, t: 'Começo do mês' }]} valor={desde} onmuda={(d) => (desde = d)} />
              <button class="bt tinta todo" disabled={indo || !desde}>Guardar {plural(mudouPreco.length, 'preço', 'preços')}</button></div>{/if}
          </form>
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <Aconteceu alvo={id} vazio="Nada mudou nesta ficha ainda." />
      </div>
    {:else if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
    {:else}<Osso n={6} />{/if}
  {/snippet}
</Pop>

<style>
  fieldset {
    display: grid;
    gap: 14px;
    min-width: 0;
  }
  .prazos,
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .prazos > *,
  .dois > * {
    min-width: 0;
  }
  .dias {
    position: relative;
    display: block;
  }
  .dias i {
    position: absolute;
    right: 12px;
    top: 50%;
    translate: 0 -50%;
    color: var(--tinta-3);
    font-size: 13px;
    font-style: normal;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .sim {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
  }
  .sim input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .servicos {
    max-height: max(280px, calc(100dvh - 340px));
    margin-inline: -18px;
    padding-inline: 18px;
    overflow: auto;
    border-block: 1px solid var(--linha);
  }
  .servicos li {
    display: grid;
    gap: 6px;
    padding: 8px 0 12px;
  }
  .servicos li + li {
    border-top: 1px solid var(--linha);
  }
  .servicos .entrada {
    min-height: var(--alvo);
  }
  .servicos .preco {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 0;
  }
  .preco small {
    display: block;
  }
  .quanto {
    flex: 0 0 136px;
  }
  .motivos {
    display: grid;
    gap: 4px;
  }
  h3 {
    font-size: 13px;
    font-weight: 600;
  }
  .motivos li {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 7px 0;
    border-top: 1px solid var(--linha);
  }
  @media (max-width: 360px) {
    li .dois {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 420px) {
    .quanto {
      flex-basis: 116px;
    }
  }
</style>
