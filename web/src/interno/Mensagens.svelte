<script lang="ts">
  import { onMount } from 'svelte';
  import { tudo } from '../dinheiro/fonte.svelte';
  import type { Mensagem } from '../gestao/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { Adia } from '../pecas/novas/adia.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Lote from '../pecas/novas/Lote.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** O que a clínica tem para dizer aos pacientes. Sai pelo telefone da clínica: aqui se copia e se marca que foi. */
  const { onconta }: { onconta: (n: number) => void } = $props();
  type Como = 'enviada' | 'cancelar';
  let fila = $state.raw<Mensagem[] | null>(null);
  let erro = $state('');
  let vez = $state('');
  let copiada = $state('');
  let pop = $state.raw<Origem | null>(null);
  let larga = $state(innerWidth > 1000);
  const ASSUNTO = { confirmacao: 'Confirmar horário', aviso: 'Aviso', retorno: 'Chamar de volta' };
  async function busca(): Promise<void> {
    try {
      const [a, b] = await Promise.all([tudo<Mensagem>('/mensagens'), tudo<Mensagem>('/mensagens?situacao=aprovada')]);
      fila = [...a.itens, ...b.itens].sort((x, y) => x.criada_em.localeCompare(y.criada_em));
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
  // O servidor não desfaz: a escrita espera oito segundos, e voltar atrás é só não mandar.
  const espera = new Adia<{ m: Mensagem; como: Como }>(
    async ({ m, como }, saindo) => {
      let { versao } = m;
      try {
        if (como === 'enviada' && m.situacao === 'pronta') versao = (await pede<Mensagem>('POST', `/mensagens/${m.id}/aprovar`, { versao }, { segura: saindo })).versao;
        await pede('POST', `/mensagens/${m.id}/${como}`, { versao }, { segura: saindo });
      } catch (e) {
        if (!ehErro(e, 'passo_invalido')) throw e;
      }
      fila = (fila ?? []).filter((x) => x.id !== m.id);
    },
    async (falharam, e) => {
      if (falharam.length) {
        avisos.ruim(recado(e));
        await busca();
      } else if (fila && !fila.length) festa.mostra('Mensagens em dia', 'Ninguém mais espera recado da clínica.');
    },
  );
  const vista = $derived((fila ?? []).filter((m) => !espera.itens.some((x) => x.m.id === m.id)));
  const m = $derived(vista.find((x) => x.id === vez) ?? vista[0]);
  const nomeDe = (x: Mensagem): string => x.paciente?.nome ?? 'Paciente';
  $effect(() => onconta(vista.length));
  function abre(x: Mensagem, e: Event): void {
    vez = x.id;
    if (!larga) pop = origemDe(e.target as Element);
  }
  async function copia(x: Mensagem): Promise<void> {
    try {
      await navigator.clipboard.writeText(x.texto);
      copiada = x.id;
    } catch {
      avisos.ruim('O navegador não deixou copiar. Selecione o texto e copie pelo teclado.');
    }
  }
  function passa(x: Mensagem, como: Como): void {
    vez = vista[vista.indexOf(x) + 1]?.id ?? '';
    espera.poe([{ m: x, como }]);
  }
</script>

<svelte:window onresize={() => (larga = innerWidth > 1000)} />

{#snippet folha(x: Mensagem, depois: () => void)}
  <div class="pilha">
    <p class="linha larga quebra"><b>{#if x.paciente?.id}<Pessoa id={x.paciente.id} nome={nomeDe(x)} />{:else}{nomeDe(x)}{/if}</b>{#if x.telefone}<a class="tel" href="tel:{x.telefone.replace(/\D/g, '')}"><Icone nome="telefone" t={16} />{x.telefone}</a>{:else}<span class="etiqueta atencao">Sem telefone na ficha</span>{/if}</p>
    <p class="balao">{x.texto}</p>
    {#if x.paciente_aceita === null}<p class="miudo">Ninguém perguntou a {primeiro(nomeDe(x))} se aceita mensagens. Aproveite para perguntar.</p>{:else if !x.paciente_aceita}<p class="etiqueta critico">Pediu para não receber mensagens</p>{/if}
    <button class={['bt todo', { tinta: copiada !== x.id }]} onclick={() => copia(x)}><Icone nome={copiada === x.id ? 'certo' : 'copia'} t={17} />{copiada === x.id ? 'Copiada' : 'Copiar mensagem'}</button>
    <div class="linha"><button class={['bt cresce', { tinta: copiada === x.id }]} onclick={() => { depois(); passa(x, 'enviada'); }}>Já mandei</button><button class="bt cresce" onclick={() => { depois(); passa(x, 'cancelar'); }}>Não precisa</button></div>
  </div>
{/snippet}

{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
{#if fila && !vista.length && !espera.itens.length}<Vazio titulo="Nenhuma mensagem esperando" texto="Quando houver horário para confirmar ou alguém para chamar de volta, o texto já vem pronto para cá." />
{:else if fila}
  <div class="duas">
    <div>
      <p class="apoio diz">{plural(vista.length, 'pessoa espera', 'pessoas esperam')} recado da clínica. Nada sai sozinho: copie, mande pelo telefone da clínica e marque.</p>
      {#if vista.length}
        <Tabela nome="Mensagens a mandar" vez={vista}>
          {#snippet alto()}<th>Para quem</th><th>Assunto</th><th class="larga">Telefone</th><th>Espera desde</th><th class="acao"><span class="so-leitor">Ação</span></th>{/snippet}
          {#snippet linhas()}
            {#each vista as x (x.id)}
              <tr data-id={x.id} class={['toca', { sim: larga && x.id === m?.id }]} onclick={naLinha((e) => abre(x, e))}>
                <td class="um"><button class="nome" aria-current={larga && x.id === m?.id ? 'true' : undefined} onclick={(e) => abre(x, e)}>{nomeDe(x)}<span class="corta">{x.texto}</span></button></td>
                <td class="tres">{ASSUNTO[x.assunto]}</td>
                <td class="larga apagado">{x.telefone ?? 'sem telefone'}</td>
                <td class="dois apagado">{alta(diaFalado(partes(x.criada_em, sessao.fuso).dia, sessao.hoje))}</td>
                <td class="acao quatro"><button class="bt" aria-label="Copiar a mensagem de {nomeDe(x)}" onclick={() => { vez = x.id; void copia(x); }}>{copiada === x.id ? 'Copiada' : 'Copiar'}</button></td>
              </tr>
            {/each}
          {/snippet}
        </Tabela>
      {/if}
    </div>
    {#if larga && m}<section class="bandeja" aria-label="Mensagem para {nomeDe(m)}"><header>{ASSUNTO[m.assunto]}</header>{#key m.id}<div class="miolo surge">{@render folha(m, () => {})}</div>{/key}</section>{/if}
  </div>
{:else if !erro}<Osso n={4} />{/if}

{#if espera.itens[0]}
  {const x = $derived(espera.itens[0])}
  <Lote diz={x.como === 'enviada' ? `${primeiro(nomeDe(x.m))} recebeu` : `${primeiro(nomeDe(x.m))} não precisa`} sub="Vai para o histórico em instantes" {espera}><button class="bt" onclick={() => espera.desfaz()}><Icone nome="volta" t={17} />Desfazer</button></Lote>
{/if}
{#if pop && m && !larga}<Pop titulo={ASSUNTO[m.assunto]} tipo="gaveta" de={pop} largura={420} onfecha={() => (pop = null)}>{#snippet children(fecha)}{@render folha(m, fecha)}{/snippet}</Pop>{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 16px;
    align-items: start;
  }
  .diz {
    margin-bottom: 12px;
  }
  b {
    font-weight: 600;
  }
  .tel {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--link);
    font-weight: 600;
  }
  .balao {
    padding: 13px 15px;
    border-radius: var(--r-g) var(--r-g) var(--r-g) 4px;
    background: var(--suave);
    user-select: text;
  }
  .etiqueta {
    justify-self: start;
  }
  @media (max-width: 1000px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
