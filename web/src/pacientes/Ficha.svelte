<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { NOME } from '../agenda/grade';
  import DoPaciente from '../cadastro/DoPaciente.svelte';
  import type { OrcamentoCurto } from '../dinheiro/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import type { Mudou } from '../nucleo/aovivo';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, anos, diaCheio, diaFalado, horaDe, idade, partes } from '../nucleo/tempo';
  import { lista, primeiro } from '../nucleo/texto';
  import type { Atendimento, Compromisso, DocumentoCurto, Id, Lista, Paciente } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';
  import Autoriza from './Autoriza.svelte';
  import Campo from './Campo.svelte';
  import { cpf, telefone } from './diz';
  import Solta from './Solta.svelte';
  import PopQuemViu from './PopQuemViu.svelte';
  import Arquivos from './Arquivos.svelte';
  import Prontuario from './Prontuario.svelte';

  const { paciente, onmudou, onhorario }: { paciente: Paciente; onmudou: (p: Paciente) => void; onhorario: (c: Compromisso, de: Origem) => void } = $props();
  const p = $derived(paciente);
  const nome = $derived(p.nome_social ?? p.nome);
  const edita = $derived(sessao.pode('EditarPaciente'));
  const vencido = $derived(Boolean(p.convenio_validade && p.convenio_validade < sessao.hoje));
  type Chave = 'nome' | 'nome_social' | 'nascimento' | 'telefone' | 'email' | 'cpf' | 'convenio' | 'convenio_validade';
  const campos = $state<Partial<Record<Chave, ReturnType<typeof Campo>>>>({});
  const FALTA: Partial<Record<Chave, string>> = { telefone: 'telefone', nascimento: 'nascimento', cpf: 'CPF', email: 'e-mail' };
  const faltam = $derived((Object.keys(FALTA) as Chave[]).filter((k) => !p[k]));

  async function manda(k: Chave, v: string | null, de: Paciente): Promise<Paciente> {
    try {
      return await pede<Paciente>('PATCH', `/pacientes/${de.id}`, { versao: de.versao, [k]: v });
    } catch (e) {
      // Outra pessoa mexeu em outro campo: com a ficha nova, este ainda vale.
      if (!ehErro(e, 'versao_antiga')) throw e;
      const nova = await le<Paciente>(`/pacientes/${de.id}`);
      if (nova[k] !== de[k]) {
        onmudou(nova);
        throw new Error('Outra pessoa mudou isto agora. Confira e tente de novo.');
      }
      return pede<Paciente>('PATCH', `/pacientes/${de.id}`, { versao: nova.versao, [k]: v });
    }
  }
  const DIZ: Record<Chave, string> = { nome: 'Nome', nome_social: 'Nome social', nascimento: 'Nascimento', telefone: 'Telefone', email: 'E-mail', cpf: 'CPF', convenio: 'Convênio', convenio_validade: 'Validade' };
  const guarda = (k: Chave) => async (v: string | null): Promise<string> => {
    const antes = p[k];
    try {
      const n = await manda(k, v, p);
      onmudou(n);
      avisos.mostra(`${DIZ[k]} guardado.`, () => void manda(k, antes, n).then(onmudou, (e: unknown) => avisos.ruim(recado(e))));
      return '';
    } catch (e) {
      return e instanceof Error && !('codigo' in e) ? e.message : recado(e);
    }
  };

  // Os horários desta pessoa que já estão na memória da agenda, e o próximo, que a ficha traz.
  const horarios = $derived.by(() => {
    const m = new Map<Id, Compromisso>();
    if (p.proximo) m.set(p.proximo.id, p.proximo);
    for (const c of agenda.comps.values()) if (c.paciente.id === p.id && c.situacao !== 'cancelado') m.set(c.id, c);
    return [...m.values()].sort((a, b) => a.inicio.localeCompare(b.inicio));
  });
  let papeis = $state.raw<DocumentoCurto[] | null>(null);
  let orcamentos = $state.raw<OrcamentoCurto[] | null>(null);
  let quem = $state<Origem | null>(null);
  let indo = $state(false);
  /** Sobe a cada arquivo ou exame que chega, daqui ou de outra tela. */
  let chegou = $state(0);
  const lePront = $derived(sessao.pode('VerProntuario'));
  onMount(() => aoVivo.ouve('mudou', (d) => {
    const m = d as Mudou;
    if ((m.tipo === 'anexo' || m.tipo === 'exame') && m.id === p.id) chegou++;
  }));
  onMount(() => {
    if (sessao.pode('VerDocumentos') && !lePront) void le<Lista<DocumentoCurto>>(`/documentos?paciente_id=${p.id}`).then((r) => (papeis = r.itens), () => {});
    if (sessao.pode('VenderPacote')) void le<Lista<OrcamentoCurto>>(`/orcamentos?paciente_id=${p.id}`).then((r) => (orcamentos = r.itens), () => {});
  });
  const SITU: Record<OrcamentoCurto['situacao'], string> = { rascunho: 'rascunho', enviado: 'sem resposta', fechado: 'fechou', recusado: 'não quis' };
  const eu = $derived({ id: p.id, nome });
  async function atende(): Promise<void> {
    indo = true;
    try {
      const a = await pede<Atendimento>('POST', '/atendimentos', { id: uuid7(), paciente_id: p.id }, { repete: true });
      rota.vai(`/atendimento/${a.id}`);
    } catch (e) {
      avisos.ruim(recado(e));
      indo = false;
    }
  }
</script>

<article>
  <header class="sobe">
    <Rosto {nome} t={76} />
    <div class="cresce">
      <h1>{nome}</h1>
      <p class="apoio">{[p.nome_social && `registro: ${p.nome}`, anos(idade(p.nascimento, sessao.hoje)), p.convenio ?? 'particular'].filter(Boolean).join(', ')}</p>
      {#if vencido}<p class="etiqueta critico"><Icone nome="alerta" t={15} />Convênio venceu em {diaCheio(p.convenio_validade!)}</p>{/if}
    </div>
  </header>
  <div class="acoes sobe" style:--i={1}>
    {#if sessao.pode('EditarProntuario') && sessao.eu?.usuario.profissional_id}<button class="bt tinta" disabled={indo} onclick={atende}><Icone nome="corpo" t={18} />Atender</button>{/if}
    {#if sessao.pode('EditarAgenda')}<button class="bt tinta" onclick={() => { pedidos.marcar = { paciente: eu }; rota.vai('/agenda'); }}><Icone nome="agenda" t={18} />Marcar horário</button>{/if}
    {#if p.telefone}<a class="bt" href="tel:{p.telefone.replace(/\D/g, '')}"><Icone nome="telefone" t={18} />{telefone(p.telefone)}</a>{/if}
    {#if sessao.pode('Prescrever')}<button class="bt" onclick={() => { pedidos.receita = { paciente: eu, atendimento_id: null, frases: [] }; rota.vai('/receita'); }}><Icone nome="receita" t={18} />Receita</button>{/if}
    {#if sessao.tem('recados')}<button class="bt" onclick={() => { pedidos.recado = eu; rota.vai('/interno'); }}><Icone nome="conversa" t={18} />Recado</button>{/if}
    {#if edita || lePront}<Solta id={p.id} {nome} onpronto={() => chegou++} />{/if}
  </div>

  {#if edita && faltam.length}
    <p class="falta sobe" style:--i={2}><Icone nome="lapis" t={18} /><span>Falta {lista(faltam.map((k) => FALTA[k]!))}. Aproveite que {primeiro(nome)} está por perto.</span><button class="bt link" onclick={() => campos[faltam[0]!]?.abre()}>Completar</button></p>
  {/if}

  {#if lePront}{#key p.id}<Prontuario id={p.id} {nome} vez={chegou} onmudou={() => chegou++} />{/key}{/if}

  <div class="grade">
    <section class="cartao sobe" style:--i={3}>
      <h2>Horários</h2>
      {#if horarios.length}
        <ul class="linhas">{#each horarios as c (c.id)}
          <li><button onclick={(e) => onhorario(c, origemDe(e))}><span class="cresce"><b>{alta(diaFalado(partes(c.inicio, sessao.fuso).dia, sessao.hoje))}, {horaDe(c.inicio, sessao.fuso)}</b><small>{agenda.nomeTipo(c.tipo_id) || 'Horário'} com {agenda.prof(c.profissional_id)?.curto ?? 'a equipe'}</small></span><span class={['etiqueta', { feito: c.situacao === 'chegou', cor: c.situacao === 'atendimento' || c.situacao === 'confirmado', atencao: c.situacao === 'faltou' }]}>{NOME[c.situacao]}</span></button></li>
        {/each}</ul>
      {:else}<p class="apoio">Nada marcado daqui para a frente.</p>{/if}
    </section>

    {#if orcamentos}
      <section class="cartao sobe" style:--i={4}>
        <h2>Orçamentos</h2>
        {#if orcamentos.length}
          <ul class="linhas">{#each orcamentos.slice(0, 5) as o (o.id)}<li><button onclick={() => rota.vai('/orcamentos')}><span class="cresce"><b class="corta">{o.titulo}</b><small>{reais(o.a_pagar)}{o.parcelas > 1 ? ` em ${o.parcelas} vezes` : ''}</small></span><span class={['etiqueta', { feito: o.situacao === 'fechado', atencao: o.situacao === 'enviado' }]}>{SITU[o.situacao]}</span></button></li>{/each}</ul>
        {:else}<p class="apoio">Nenhum orçamento para {primeiro(nome)}.</p>{/if}
      </section>
    {/if}

    <section class="cartao sobe" style:--i={4}>
      <h2>Cadastro</h2>
      {#each Object.keys(DIZ) as Chave[] as k (k)}
        {#if edita ? k !== 'convenio_validade' || p.convenio : p[k]}
          <Campo
            bind:this={campos[k]}
            nome={DIZ[k]}
            valor={p[k]}
            pode={edita}
            tipo={k === 'nascimento' || k === 'convenio_validade' ? 'date' : k === 'telefone' || k === 'cpf' ? 'tel' : k === 'email' ? 'email' : 'text'}
            mostra={k === 'nascimento' || k === 'convenio_validade' ? (p[k] ? diaCheio(p[k]!) : '') : k === 'telefone' && p.telefone ? telefone(p.telefone) : k === 'cpf' && p.cpf ? cpf(p.cpf) : undefined}
            vazio={k === 'nome_social' ? 'Usar outro nome' : k === 'convenio' ? 'Particular' : 'Completar'}
            maximo={k === 'telefone' ? 16 : k === 'cpf' ? 14 : k === 'convenio' ? 80 : 160}
            arruma={k === 'telefone' ? telefone : k === 'cpf' ? cpf : undefined}
            ruim={k === 'convenio_validade' && vencido}
            onguarda={guarda(k)}
          />
        {/if}
      {/each}
      {#key p.id}<DoPaciente id={p.id} {nome} />{/key}
    </section>

    {#if sessao.tem('consentimentos')}<section class="cartao sobe" style:--i={5}><h2>O que {primeiro(nome)} autorizou</h2>{#key p.id}<Autoriza paciente={p.id} {nome} />{/key}</section>{/if}

    {#if !lePront}<div class="cartao"><Arquivos id={p.id} {nome} vez={chegou} onmudou={() => chegou++} /></div>{/if}
    {#if papeis}
      <section class="cartao sobe" style:--i={6}>
        <h2>Documentos</h2>
        {#if papeis.length}<ul class="linhas">{#each papeis.slice(0, 6) as d (d.id)}<li><button onclick={() => rota.vai(`/documentos/${d.id}`)}><span class="cresce"><b class="corta">{d.titulo}</b><small>{diaCheio(partes(d.quando, sessao.fuso).dia)}{d.por ? `, ${d.por}` : ''}</small></span><Icone nome="dir" t={18} /></button></li>{/each}</ul>
        {:else}<p class="apoio">Nenhum papel ainda. <button class="trecho" onclick={() => rota.vai('/documentos')}>Fazer uma declaração</button></p>{/if}
      </section>
    {/if}
  </div>
  {#if sessao.pode('VerAuditoria')}<button class="bt solto quem" onclick={(e) => (quem = origemDe(e))}><Icone nome="olho" t={18} />Quem abriu o prontuário de {primeiro(nome)}</button>{/if}
</article>
{#if quem}<PopQuemViu id={p.id} {nome} de={quem} onfecha={() => (quem = null)} />{/if}

<style>
  article {
    display: grid;
    gap: 18px;
    align-content: start;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  h1 {
    overflow-wrap: anywhere;
  }
  header .apoio {
    font-size: 14px;
  }
  header .etiqueta {
    margin-top: 8px;
  }
  .acoes {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .falta {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 4px 8px 4px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .falta span {
    flex: 1;
  }
  .grade {
    columns: 2;
    column-gap: 16px;
  }
  .grade > section {
    break-inside: avoid;
    margin-bottom: 16px;
    padding: 18px 20px;
  }
  h2 {
    margin-bottom: 8px;
    font-size: 15px;
  }
  .linhas button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: calc(100% + 20px);
    min-height: 46px;
    margin: 0 -10px;
    padding: 4px 10px;
    border-radius: var(--r);
    text-align: left;
  }
  .linhas button:hover {
    background: var(--nevoa);
  }
  .linhas .cresce {
    min-width: 0;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .quem {
    justify-self: start;
    margin-top: -10px;
    color: var(--tinta-2);
  }
  @media (max-width: 1240px) {
    .grade {
      columns: 1;
    }
  }
  @media (max-width: 760px) {
    header {
      gap: 14px;
    }
    header :global(.rosto) {
      width: 56px !important;
      height: 56px !important;
      font-size: 16px !important;
    }
    .acoes .bt {
      flex: 1 1 auto;
    }
  }
</style>
