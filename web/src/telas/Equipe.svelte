<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { conta, type Acesso } from '../acesso/permissoes';
  import PopAcesso from '../acesso/PopAcesso.svelte';
  import PopPessoa from '../acesso/PopPessoa.svelte';
  import type { Acessos, PessoaDaEquipe } from '../gestao/tipos';
  import { CARGOS } from '../modulos/regra';
  import { le, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { primeiro, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** A equipe em lista: o cargo de cada um, o que foge dele e quando usou por último. O acesso abre na gaveta. */
  let v = $state.raw<PessoaDaEquipe[] | null>(null);
  let visto = $state.raw(new Map<Id, string>());
  let erro = $state('');
  let texto = $state('');
  let aba = $state<'dentro' | 'fora'>('dentro');
  let nova = $state.raw<Origem | null>(null);
  /** Quem acabou de ganhar acesso e atende: falta a coluna na agenda e o registro. */
  let atende = $state.raw<{ p: PessoaDaEquipe; de: Origem } | null>(null);
  let veio: PessoaDaEquipe | null = null;
  let jaAtende = false;
  let de = $state.raw<Origem | undefined>(undefined);
  /** O que ficou sem guardar quando a gaveta fechou, para dar para voltar. */
  let rascunho = $state.raw<{ id: Id; a: Acesso } | null>(null);
  const eu = $derived(sessao.eu!.usuario.id);
  const id = $derived(rota.pedacos[0] === 'equipe' ? (rota.pedacos[1] ?? null) : null);
  const p = $derived(v?.find((x) => x.id === id) ?? null);
  async function carrega(): Promise<void> {
    try {
      v = (await le<{ itens: PessoaDaEquipe[] }>('/equipe')).itens;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void carrega();
    void le<Acessos>('/acessos').then((r) => {
      const m = new Map<Id, string>();
      for (const s of r.sessoes) if ((m.get(s.pessoa.id) ?? '') < s.visto_em) m.set(s.pessoa.id, s.visto_em);
      visto = m;
    }, () => {});
  });
  // A busca pede a janela direto, com a lista já por baixo.
  $effect(() => {
    if (v && rota.parametros.has('nova')) untrack(() => { rota.colhe('nova'); nova = origemDe(null); });
  });
  const dentro = $derived((v ?? []).filter((x) => x.ativo).length);
  const vista = $derived((v ?? []).filter((x) => x.ativo === (aba === 'dentro') && semAcento(`${x.nome} ${x.email} ${CARGOS.find((c) => c.v === x.cargo)?.t}`).includes(semAcento(texto.trim()))).sort((x, y) => x.nome.localeCompare(y.nome, 'pt-BR')));
  const usou = (x: Id): string => {
    const q = visto.get(x);
    if (!q) return '';
    return (sessao.agora - Date.parse(q)) / 60_000 < 6 ? 'Agora' : `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, ${horaDe(q, sessao.fuso)}`;
  };
  const abre = (x: Id) => (e: MouseEvent): void => {
    de = origemDe(e);
    rota.vai(`/equipe/${x}`);
  };
  function fechou(x: PessoaDaEquipe, sobrou: Acesso | null): void {
    if (id === x.id) rota.vai('/equipe', true);
    rascunho = null;
    if (sobrou) avisos.mostra(`O acesso de ${primeiro(x.nome)} não foi guardado.`, () => { rascunho = { id: x.id, a: sobrou }; rota.vai(`/equipe/${x.id}`); }, 'Voltar a ele');
  }
</script>

<Faixa>
  <Abas nome="Quem mostrar" opcoes={[{ v: 'dentro', t: 'Na equipe', n: v ? dentro : undefined }, { v: 'fora', t: 'Saíram', n: v ? v.length - dentro : undefined }]} valor={aba} onmuda={(x) => (aba = x)} naFaixa />
  <span class="cresce"></span>
  <Acha bind:valor={texto} nome="Procurar na equipe" dica="Nome ou cargo" />
  <button class="bt tinta" onclick={(e) => (nova = origemDe(e))}>Pessoa nova</button>
</Faixa>
<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>
  {:else if !v}<Osso n={7} />
  {:else if !vista.length}<Vazio titulo={texto.trim() ? `Ninguém com "${texto.trim()}"` : 'Ninguém saiu'} texto={texto.trim() ? 'Procure pelo nome, pelo e-mail ou pelo cargo.' : 'Quem sai da clínica perde a entrada na hora e aparece aqui, com tudo que fez guardado.'} />
  {:else}
    <Tabela nome="Equipe" vez={aba}>
      {#snippet alto()}<th>Pessoa</th><th>Cargo</th><th>Diferente do cargo</th><th class="larga">PIN</th><th class="larga">Segunda chave</th><th>Usou por último</th>{/snippet}
      {#snippet linhas()}
        {#each vista as x (x.id)}
          <tr data-id={x.id} class="toca" onclick={naLinha(abre(x.id))}>
            <td class="um"><Quem nome="{x.nome}{x.id === eu ? ', você' : ''}" sub={x.email} rosto={x.nome} href="/equipe/{x.id}" onabre={(e) => (de = origemDe(e))} /></td>
            <td class="tres">{CARGOS.find((c) => c.v === x.cargo)?.t ?? x.cargo}{#if x.falta_registro}{' '}<span class="etiqueta atencao">Falta o registro</span>{/if}</td>
            <td class="dois">{#if conta(x.mais)}<span class="etiqueta atencao">{conta(x.mais)} a mais</span>{/if} {#if conta(x.menos)}<span class="etiqueta">{conta(x.menos)} a menos</span>{/if}</td>
            <td class={['larga', { apagado: x.tem_pin }]}>{x.tem_pin ? 'Criado' : 'Falta criar'}</td>
            <td class="larga apagado">{x.fator ? 'Ligada' : 'Só senha'}</td>
            <td class="quatro apagado">{usou(x.id)}</td>
          </tr>
        {/each}
      {/snippet}
    </Tabela>
  {/if}
</div>

{#if p}{#key p.id}<PopAcesso {p} {de} comeca={rascunho?.id === p.id ? rascunho.a : null} onfecha={(x) => fechou(p!, x)} ontroca={(n) => (v = v!.map((x) => (x.id === n.id ? n : x)))} onvelha={carrega} />{/key}{/if}
{#if nova}<PopPessoa de={nova} onfecha={() => { const de = nova!; nova = null; if (veio?.cargo === 'Profissional' && !jaAtende) atende = { p: veio, de }; veio = null; }} onpronto={(n, a, depois) => { jaAtende = Boolean(a) || Boolean(depois); if (a) void carrega(); v = [...v!, n]; aba = 'dentro'; veio = n; if (sessao.jeito === 'sozinho') void sessao.abre().catch(() => {}); }} />{/if}
{#if atende}{#await import('../cadastro/PopAtende.svelte') then { default: PopAtende }}<PopAtende livres={[]} comeca={atende!.p} de={atende!.de} onfecha={() => (atende = null)} onpronto={(a) => { void carrega(); festa.mostra(`${primeiro(a.nome)} já está na agenda`, 'No horário da clínica. Para mudar, toque no nome em Equipe.'); }} />{/await}{/if}
