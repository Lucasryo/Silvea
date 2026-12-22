<script lang="ts">
  import { onMount } from 'svelte';
  import { cep, cnpj, DA_CLINICA, nomeDoCampo, numaLinha, type DaClinica, type FichaBase } from '../cadastro/campos';
  import { gravaComVolta } from '../cadastro/grava';
  import PopCampos from '../cadastro/PopCampos.svelte';
  import Topo from '../config/Topo.svelte';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista } from '../nucleo/texto';
  import type { Clinica } from '../nucleo/tipos';
  import Logo from '../pecas/Logo.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Trecho from '../pecas/Trecho.svelte';
  import { telefone } from '../pacientes/diz';

  /** Os dados da empresa não moram num formulário: moram nos dois papéis onde saem, e se tocam ali mesmo. */
  let f = $state.raw<FichaBase | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: DaClinica; de: Origem } | null>(null);
  const clinica = $derived(sessao.clinica as Clinica);
  const busca = (): Promise<void> => le<FichaBase>('/clinica/dados').then((x) => { f = x; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const s = (k: string): string => (typeof f?.[k] === 'string' ? (f[k] as string) : '');
  const abre = (q: DaClinica) => (e: Event): void => void (pop = { q, de: origemDe(e) });
  const papeis = $derived([{ v: 'documento', t: 'Folha da clínica', faltam: f?.faltam.documento ?? [] }, { v: 'nota', t: 'Nota fiscal', faltam: f?.faltam.nota ?? [] }]);
  // O endereço pode existir numa linha só, de antes da ficha em partes.
  const lugar = $derived(f ? numaLinha(f) || s('endereco') : '');
</script>

{#snippet toca(q: DaClinica, texto: string, vazio: string)}<Trecho fraco={!texto} onabre={abre(q)}>{texto || vazio}</Trecho>{/snippet}

<div class="pagina">
  <Topo titulo="Dados da clínica" sub="Toque em qualquer parte do papel para mudar. O que falta aparece no lugar onde vai sair." />
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if f}
    <div class="mesa">
      {#each papeis as p, i (p.v)}
        <section class="sobe" style:--i={i} aria-labelledby="t-{p.v}">
          <header><h2 id="t-{p.v}">{p.t}</h2>{#if p.faltam.length}<span class="etiqueta atencao">falta {p.faltam.length}</span>{:else}<span class="etiqueta feito"><Icone nome="certo" t={14} />completa</span>{/if}</header>
          <div class={['papel', p.v]}>
            {#if p.v === 'documento'}
              <div class="timbre"><Logo t={22} /></div>
              <p class="nome">{@render toca('nome', s('nome') || clinica.nome, '')}{#if s('subtitulo')}<br />{@render toca('nome', s('subtitulo'), '')}{/if}</p>
              <i></i><i></i><i></i><i class="curta"></i>
              <footer>
                <p>{@render toca('lugar', lugar, 'Endereço da clínica')}</p>
                <p>{@render toca('contato', s('telefone') && telefone(s('telefone')), 'Telefone')}{#if s('email')}, {@render toca('contato', s('email'), '')}{/if}</p>
                <p>{@render toca('fiscal', s('cnpj') && `CNPJ ${cnpj(s('cnpj'))}`, 'CNPJ')}{#if s('cnes')}, {@render toca('fiscal', `CNES ${s('cnes')}`, '')}{/if}</p>
                <p>Responsável técnico: {@render toca('tecnico', [s('responsavel_nome'), s('responsavel_registro')].filter(Boolean).join(', '), 'nome e registro')}</p>
              </footer>
            {:else}
              <h3>Quem presta o serviço</h3>
              <dl>
                <div class="larga"><dt>Razão social</dt><dd>{@render toca('fiscal', s('razao_social'), 'completar')}</dd></div>
                <div><dt>CNPJ</dt><dd>{@render toca('fiscal', s('cnpj') && cnpj(s('cnpj')), 'completar')}</dd></div>
                <div><dt>Inscrição municipal</dt><dd>{@render toca('fiscal', s('inscricao_municipal'), 'completar')}</dd></div>
                <div class="larga"><dt>Endereço</dt><dd>{@render toca('lugar', [s('rua'), s('numero'), s('complemento'), s('bairro')].filter(Boolean).join(', '), 'completar')}</dd></div>
                <div><dt>Cidade</dt><dd>{@render toca('lugar', [s('cidade'), s('uf')].filter(Boolean).join(' '), 'completar')}</dd></div>
                <div><dt>CEP</dt><dd>{@render toca('lugar', s('cep') && cep(s('cep')), 'completar')}</dd></div>
                <div class="larga"><dt>Código do município</dt><dd>{@render toca('lugar', s('ibge'), 'completar')}</dd></div>
              </dl>
              <p class="miudo">É assim que os dados vão para a nota. A nota em si sai pela prefeitura.</p>
            {/if}
          </div>
          {#if p.faltam.length}<p class="diz">Falta {lista(p.faltam.map(nomeDoCampo))}.</p>{/if}
        </section>
      {/each}
    </div>
  {/if}
</div>
{#if pop && f}{const b = $derived(DA_CLINICA[pop.q])}<PopCampos titulo={b.nome} campos={b.campos} ficha={f} faltam={[...f.faltam.documento!, ...f.faltam.nota!]} de={pop.de} onfecha={() => (pop = null)} onguarda={(m) => gravaComVolta('/clinica/dados', f!, m, `${b.nome}: guardado.`, (n) => { f = n; const k = n as unknown as { nome?: string }; if (k.nome) sessao.veste({ ...clinica, nome: k.nome }); })} />{/if}

<style>
  .mesa {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(420px, 100%), 1fr));
    gap: 28px 36px;
    padding: 28px;
    border-radius: var(--r-g);
    background: var(--suave);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 12px;
  }
  h2 {
    font-size: 15px;
  }
  .papel {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 540px;
    padding: 34px 32px 26px;
    border-radius: 4px;
    background: var(--folha, Canvas);
    box-shadow: var(--sombra);
    line-height: 1.7;
  }
  .timbre {
    align-items: center;
    display: flex;
    gap: 14px;
  }
  .nome {
    margin-bottom: 10px;
    font-weight: 600;
    line-height: 1.5;
  }
  i {
    height: 7px;
    border-radius: 4px;
    background: var(--linha);
  }
  .curta {
    width: 55%;
  }
  footer {
    margin-top: auto;
    padding-top: 14px;
    border-top: 2px solid var(--tinta);
    font-size: 13px;
    text-align: center;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr 1fr;
    border: 1px solid var(--linha-forte);
  }
  dl div {
    min-width: 0;
    padding: 8px 12px 10px;
    border: solid var(--linha-forte);
    border-width: 0 0 1px;
  }
  dl .larga {
    grid-column: 1 / -1;
  }
  dl div:last-child {
    border-bottom: 0;
  }
  dt {
    color: var(--tinta-2);
    font-size: 12px;
  }
  dd {
    overflow-wrap: anywhere;
  }
  .diz {
    margin-top: 12px;
    color: var(--atencao);
    font-size: 13px;
  }
  .papel .miudo {
    margin-top: auto;
  }
  @media (max-width: 760px) {
    .mesa {
      margin: 0 -16px;
      padding: 22px 16px;
      border-radius: 0;
    }
    .papel {
      min-height: 0;
      padding: 26px 20px;
    }
  }
</style>
