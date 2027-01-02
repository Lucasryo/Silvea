<script lang="ts">
  import { onMount } from 'svelte';
  import { cep, cnpj, DA_CLINICA, naFolha, nomeDoCampo, numaLinha, type DaClinica, type FichaBase } from '../cadastro/campos';
  import { gravaComVolta } from '../cadastro/grava';
  import DesdeQuando from '../cadastro/DesdeQuando.svelte';
  import PopCampos from '../cadastro/PopCampos.svelte';
  import PopDesde from '../cadastro/PopDesde.svelte';
  import Grupo from '../config/Grupo.svelte';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista } from '../nucleo/texto';
  import type { Clinica } from '../nucleo/tipos';
  import Logo from '../pecas/Logo.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Trecho from '../pecas/Trecho.svelte';
  import Chave from '../pix/Chave.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { cpf, telefone } from '../pacientes/diz';
  import { diaCheio, horaDe } from '../nucleo/tempo';
  import PopHora from '../config/PopHora.svelte';

  /** Os dados da empresa em linhas, e ao lado o papel onde eles saem. Os dois se tocam para mudar. */
  let f = $state.raw<FichaBase | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: DaClinica; foca?: string | undefined; de: Origem } | null>(null);
  const clinica = $derived(sessao.clinica as Clinica);
  const busca = (): Promise<void> => le<FichaBase>('/clinica/dados').then((x) => { f = x; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const s = (k: string): string => (typeof f?.[k] === 'string' ? (f[k] as string) : '');
  const abre = (q: DaClinica, foca?: string) => (e: Event): void => void ((desde = ''), (pop = { q, foca, de: origemDe(e) }));
  let hora = $state.raw<Origem | null>(null);
  /** Trocar o CNPJ com dinheiro já recebido pergunta o dia: o que entrou antes não muda de documento. */
  let desde = $state('');
  let dia = $state.raw<Origem | null>(null);
  const limpo = (t: unknown): string => String(t ?? '').toUpperCase().replace(/[^0-9A-Z]/g, '');
  const trocouCnpj = (m: Record<string, string | null>): boolean => Boolean(f?.ja_recebeu) && 'cnpj' in m && limpo(m.cnpj) !== s('cnpj');
  const comDia = (m: Record<string, string | null>): Record<string, string | null> => (trocouCnpj(m) && desde ? { ...m, cnpj_desde: desde } : m);
  const valeDesde = $derived(f?.cnpj_desde === 'sempre' || !s('cnpj_desde') ? '' : `Desde ${diaCheio(s('cnpj_desde'))}`);
  /** O endereço diz uma hora e a clínica anda em outra: só se fala disso quando a pessoa acabou de mudar o endereço. */
  let outra = $state(false);
  function guardou(n: FichaBase, oQue: DaClinica): void {
    f = n;
    const k = n as unknown as { nome?: string; fuso_acertado?: boolean; outro_fuso?: string };
    if (k.nome) sessao.veste({ ...clinica, nome: k.nome });
    if (k.fuso_acertado) void le<{ fuso: string }>('/clinica/fuso').then((x) => sessao.veste({ ...clinica, fuso: x.fuso }), () => {});
    if (oQue === 'lugar') outra = Boolean(k.outro_fuso);
  }
  let papel = $state<'documento' | 'nota'>('documento');
  const faltam = $derived(f?.faltam[papel] ?? []);
  // O endereço pode existir numa linha só, de antes da ficha em partes.
  const lugar = $derived(f ? numaLinha(f) || s('endereco') : '');
  /** Onde o campo faz falta, dito na própria linha. */
  const onde = (...k: string[]): string => {
    const em = (['documento', 'nota'] as const).filter((x) => k.some((c) => f?.faltam[x]?.includes(c)));
    return em.length === 2 ? 'Falta na folha e na nota' : em[0] === 'documento' ? 'Falta na folha' : em[0] ? 'Falta na nota' : '';
  };
  const grupos = $derived<{ t: string; v: { nome: string; q: DaClinica; foca?: string; valor: string; falta: string }[] }[]>([
    { t: 'Como a clínica aparece', v: [{ nome: 'Nome', q: 'nome', foca: 'nome', valor: s('nome') || clinica.nome, falta: '' }, { nome: 'Embaixo do nome', q: 'nome', foca: 'subtitulo', valor: s('subtitulo'), falta: '' }, { nome: 'Telefone', q: 'contato', foca: 'telefone', valor: s('telefone') && telefone(s('telefone')), falta: onde('telefone') }, { nome: 'E-mail', q: 'contato', foca: 'email', valor: s('email'), falta: onde('email') }, { nome: 'Endereço', q: 'lugar', valor: lugar, falta: onde('rua', 'numero', 'bairro', 'cidade', 'uf', 'cep', 'ibge', 'endereco') }] },
    { t: 'Empresa', v: [{ nome: 'Razão social', q: 'fiscal', foca: 'razao_social', valor: s('razao_social'), falta: onde('razao_social') }, { nome: 'CNPJ', q: 'fiscal', foca: 'cnpj', valor: s('cnpj') && cnpj(s('cnpj')), falta: onde('cnpj') }, ...(pal.sozinho || s('cpf') || !s('cnpj') ? [{ nome: 'CPF', q: 'fiscal' as const, foca: 'cpf', valor: s('cpf') && cpf(s('cpf')), falta: '' }] : []), { nome: 'Inscrição municipal', q: 'fiscal', foca: 'inscricao_municipal', valor: s('inscricao_municipal'), falta: onde('inscricao_municipal') }, { nome: 'CNES', q: 'fiscal', foca: 'cnes', valor: s('cnes'), falta: onde('cnes') }] },
    { t: 'Responsável técnico', v: [{ nome: 'Nome', q: 'tecnico', foca: 'responsavel_nome', valor: s('responsavel_nome'), falta: onde('responsavel_nome') }, { nome: 'Registro', q: 'tecnico', foca: 'responsavel_registro', valor: s('responsavel_registro'), falta: onde('responsavel_registro') }] },
  ]);
</script>

{#snippet toca(q: DaClinica, texto: string, vazio: string, foca?: string)}<Trecho fraco={!texto} onabre={abre(q, foca)}>{texto || vazio}</Trecho>{/snippet}

<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if !f}{#if !erro}<Osso n={9} />{/if}
  {:else}
    <div class="duas">
      <div class="pilha">
        {#each grupos as g (g.t)}
          <Grupo titulo={g.t}>
            {#each g.v as x (x.nome)}
              <button class="dado" onclick={abre(x.q, x.foca)}><span class="nome">{x.nome}</span><span class={['cresce', { vazio: !x.valor }]}>{x.valor || 'Não informado'}</span>{#if x.falta}<span class="etiqueta atencao">{x.falta}</span>{/if}</button>
            {/each}
            {#if g.t === 'Empresa' && s('cnpj') && (valeDesde || f.cnpj_sem_dia)}<button class="dado" onclick={(e) => (dia = origemDe(e))}><span class="nome">Recebe no CNPJ</span><span class={['cresce', { vazio: !valeDesde }]}>{valeDesde || 'Desde quando?'}</span>{#if f.cnpj_sem_dia}<span class="etiqueta atencao">O recibo do ano precisa</span>{/if}</button>{/if}
            {#if g.t === 'Como a clínica aparece'}<button class="dado" onclick={(e) => (hora = origemDe(e))}><span class="nome">Hora</span><span class="cresce">Agora são {horaDe(new Date(sessao.agora).toISOString(), clinica.fuso)} na clínica</span>{#if outra}<span class="etiqueta atencao">O endereço é de outra hora</span>{/if}</button>{/if}
          </Grupo>
        {/each}
        <Chave nome={s('nome') || clinica.nome} cidade={s('cidade')} />
      </div>
      <aside>
        <Abas nome="Como sai no papel" opcoes={[{ v: 'documento', t: 'Folha' }, { v: 'nota', t: 'Nota fiscal' }]} valor={papel} onmuda={(x) => (papel = x)} />
        <div class="mesa">
          <div class="papel">
            {#if papel === 'documento'}
              <div class="timbre"><Logo t={18} /><p>{@render toca('nome', s('nome') || clinica.nome, '', 'nome')}{#if s('subtitulo')}<br />{@render toca('nome', s('subtitulo'), '', 'subtitulo')}{/if}</p></div>
              <i></i><i></i><i></i><i class="curta"></i>
              <footer>
                <p>{@render toca('lugar', lugar, 'Endereço da clínica')}</p>
                <p>{@render toca('contato', s('telefone') && telefone(s('telefone')), 'Telefone', 'telefone')}{#if s('email')}, {@render toca('contato', s('email'), '', 'email')}{/if}</p>
                <p>{@render toca('fiscal', s('cnpj') && `CNPJ ${cnpj(s('cnpj'))}`, 'CNPJ', 'cnpj')}{#if s('cnes')}, {@render toca('fiscal', `CNES ${s('cnes')}`, '', 'cnes')}{/if}</p>
                <p>Responsável técnico: {@render toca('tecnico', [s('responsavel_nome'), s('responsavel_registro')].filter(Boolean).join(', '), 'nome e registro')}</p>
              </footer>
            {:else}
              <h3>Quem presta o serviço</h3>
              <dl>
                <div class="larga"><dt>Razão social</dt><dd>{@render toca('fiscal', s('razao_social'), 'completar', 'razao_social')}</dd></div>
                <div><dt>CNPJ</dt><dd>{@render toca('fiscal', s('cnpj') && cnpj(s('cnpj')), 'completar', 'cnpj')}</dd></div>
                <div><dt>Inscrição municipal</dt><dd>{@render toca('fiscal', s('inscricao_municipal'), 'completar', 'inscricao_municipal')}</dd></div>
                <div class="larga"><dt>Endereço</dt><dd>{@render toca('lugar', [s('rua'), s('numero'), s('complemento'), s('bairro')].filter(Boolean).join(', '), 'completar')}</dd></div>
                <div><dt>Cidade</dt><dd>{@render toca('lugar', [s('cidade'), s('uf')].filter(Boolean).join(' '), 'completar')}</dd></div>
                <div><dt>CEP</dt><dd>{@render toca('lugar', s('cep') && cep(s('cep')), 'completar', 'cep')}</dd></div>
              </dl>
              <p class="miudo">É assim que os dados vão para a nota. A nota em si sai pela prefeitura.</p>
            {/if}
          </div>
        </div>
        <p class={['diz', { falta: faltam.length }]}>{faltam.length ? `Falta ${lista(faltam.map((x) => (papel === 'documento' ? naFolha(x) : nomeDoCampo(x))))}.` : papel === 'documento' ? 'Completa: toda folha sai com estes dados.' : 'Completa: a nota tem tudo de que precisa.'}</p>
      </aside>
    </div>
  {/if}
</div>
{#if pop && f}{const b = $derived(DA_CLINICA[pop.q])}<PopCampos capa="empresa" titulo={b.nome} campos={b.campos} foca={pop.foca} ficha={f} faltam={[...f.faltam.documento!, ...f.faltam.nota!]} de={pop.de} onfecha={() => (pop = null)} onguarda={(m) => gravaComVolta('/clinica/dados', f!, comDia(m), `${b.nome}: guardado.`, (n) => guardou(n, pop!.q))}>{#snippet junto(m)}{#if trocouCnpj(m)}<DesdeQuando bind:v={desde} era={s('cnpj')} fica={limpo(m.cnpj)} />{/if}{/snippet}</PopCampos>{/if}
{#if dia && f}<PopDesde ficha={f} de={dia} onfecha={() => (dia = null)} onguarda={(m) => gravaComVolta('/clinica/dados', f!, m, 'Guardado.', (n) => guardou(n, 'fiscal'))} />{/if}
{#if hora}<PopHora de={hora} onfecha={() => (hora = null)} onpronto={() => (outra = false)} />{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 372px;
    gap: 24px;
    align-items: start;
  }
  aside {
    position: sticky;
    top: 78px;
  }
  .dado {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 46px;
    padding: 8px 14px;
  }
  .dado + .dado {
    border-top: 1px solid var(--linha);
  }
  .dado:hover {
    background: var(--nevoa);
  }
  .dado:focus-visible {
    outline-offset: -2px;
  }
  .dado > :global(svg) {
    color: var(--tinta-3);
  }
  .nome {
    flex: 0 1 150px;
    min-width: 92px;
    color: var(--tinta-2);
  }
  .dado .cresce {
    font-weight: 550;
    overflow-wrap: anywhere;
  }
  .dado .vazio {
    flex-shrink: 0;
    color: var(--tinta-3);
    font-weight: 400;
  }
  .dado .etiqueta {
    white-space: normal;
  }
  .mesa {
    margin-top: 12px;
    padding: 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  .papel {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 430px;
    padding: 24px 22px 18px;
    border-radius: 3px;
    background: var(--papel);
    box-shadow: var(--sombra);
    font-size: 12.5px;
    line-height: 1.75;
  }
  .timbre {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 16px;
    text-align: right;
    line-height: 1.6;
  }
  i {
    flex: none;
    height: 5px;
    border-radius: 3px;
    background: var(--linha);
  }
  .curta {
    width: 55%;
  }
  footer {
    margin-top: auto;
    padding-top: 12px;
    border-top: 1px solid var(--tinta);
    text-align: center;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr 1fr;
    border: 1px solid var(--linha-forte);
  }
  dl div {
    min-width: 0;
    padding: 6px 10px;
    border-bottom: 1px solid var(--linha-forte);
  }
  dl .larga {
    grid-column: 1 / -1;
  }
  dl div:nth-last-child(-n + 2) {
    border-bottom: 0;
  }
  dt {
    color: var(--tinta-2);
    font-size: 11.5px;
    line-height: 1.3;
  }
  dd {
    overflow-wrap: anywhere;
  }
  .papel .miudo {
    margin-top: auto;
    line-height: 1.4;
  }
  .diz {
    margin-top: 10px;
    color: var(--feito);
    font-size: 13px;
  }
  .diz.falta {
    color: var(--atencao);
  }
  @media (max-width: 1240px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
      max-width: 460px;
    }
  }
  @media (max-width: 560px) {
    .dado {
      flex-wrap: wrap;
      gap: 0 12px;
    }
    .nome {
      flex: 1 1 100%;
      font-size: 13px;
    }
  }
</style>
