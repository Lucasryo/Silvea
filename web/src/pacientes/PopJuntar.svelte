<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import NoPlano from '../clube/NoPlano.svelte';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import PorQue from '../dinheiro/PorQue.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { telefone } from './diz';
  import { comoFica, type Previa } from './repetidos';

  /** Duas fichas da mesma pessoa viram uma. Antes de assinar, a pessoa vê as duas lado a lado, o que passa e o que vale. */
  interface Props { sai?: Id | undefined; fica: Id; nome?: string; de: Origem; onfecha: () => void; onjuntou: (fica: Id) => void }
  const { sai, fica, nome = '', de, onfecha, onjuntou }: Props = $props();
  // svelte-ignore state_referenced_locally
  let lados = $state<{ sai: Id | null; fica: Id }>({ sai: sai ?? null, fica });
  let p = $state.raw<Previa | null>(null);
  let erro = $state('');
  let motivo = $state(pal.bicho ? 'Mesmo animal cadastrado duas vezes' : 'Mesma pessoa cadastrada duas vezes');
  const id = uuid7();
  async function olha(): Promise<void> {
    const l = lados;
    if (!l.sai) return;
    erro = '';
    try {
      const r = await le<Previa>(`/pacientes/${l.sai}/juntar/${l.fica}`);
      if (l === lados) p = r;
    } catch (e) {
      if (l === lados) erro = recado(e);
    }
  }
  $effect(() => {
    void lados;
    void olha();
  });
  function escolhe(x: { id: Id } | null): void {
    p = null;
    erro = x?.id === lados.fica ? 'É a mesma ficha. Escolha a outra.' : '';
    lados = { sai: x && x.id !== lados.fica ? x.id : null, fica: lados.fica };
  }
  const troca = (): void => {
    if (lados.sai) lados = { sai: lados.fica, fica: lados.sai };
  };
  const DIZ = { nome: 'Nome', nascimento: 'Nascimento', telefone: 'Telefone', email: 'E-mail', convenio: 'Convênio', com_cpf: 'CPF' } as const;
  const mostra = (k: keyof typeof DIZ, v: string | boolean | null): string => (v === true ? 'Tem' : !v ? 'Vazio' : k === 'nascimento' ? diaCheio(v as string) : k === 'telefone' ? telefone(v as string) : (v as string));
  const campos = $derived(p ? comoFica(p).filter((c) => c.sai || c.fica) : []);
  async function junta(pin: string, fecha: () => void): Promise<void> {
    const x = p!;
    try {
      await pede('POST', `/pacientes/${x.sai.id}/juntar/${x.fica.id}`, { id, versao_sai: x.sai.versao, versao_fica: x.fica.versao, motivo: motivo.trim(), pin });
    } catch (e) {
      // Alguém mexeu numa das fichas enquanto se olhava: mostra como estão agora, sem juntar às cegas.
      if (ehErro(e, 'versao_antiga', 'dois_planos', 'ja_saiu_do_plano', 'alergia_diferente', 'atendimento_aberto', 'ja_juntado')) await olha();
      throw e;
    }
    fecha();
    festa.mostra('Agora é uma ficha só', `Tudo de ${x.sai.nome} está em ${x.fica.nome}. Se foi engano, separe em Repetidos.`);
    onjuntou(x.fica.id);
  }
</script>

<Pop capa="pacientes" titulo="Juntar duas fichas" sub="Nada se apaga. Dá para separar depois." tipo="gaveta" largura={560} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if !sai && !p}<AchaPaciente rotulo="Qual é a outra ficha de {nome}?" onescolhe={escolhe} foco />{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if p}
        <div class="lados">
          <div class="alto"><span>Sai</span><b>{p.sai.nome}</b><small>aberta em {diaCheio(partes(p.sai.criada_em, sessao.fuso).dia)}</small></div>
          <button class="bt so" aria-label="Trocar: a outra é que fica" title="Trocar de lado" onclick={troca}><Icone nome="troca" /></button>
          <div class="alto fica"><span>Fica</span><b>{p.fica.nome}</b><small>aberta em {diaCheio(partes(p.fica.criada_em, sessao.fuso).dia)}</small></div>
        </div>
        <table>
          <caption class="so-leitor">O que vale em cada campo</caption>
          <tbody>
            {#each campos as c (c.k)}
              <tr><td class={{ vale: c.vem, risca: c.diferente }}>{mostra(c.k, c.sai)}</td><th scope="row">{DIZ[c.k]}</th><td class={{ vale: !c.vem, vazio: c.vem }}>{c.vem ? 'Vem da outra' : mostra(c.k, c.fica)}</td></tr>
            {/each}
          </tbody>
        </table>
        <p class="apoio">{#if p.vai_junto.length}Passam junto: {#each p.vai_junto as v, i (v.tabela)}{i ? ', ' : ''}<b>{v.quantos}</b> em {v.nome.toLowerCase()}{/each}.{:else}A ficha que sai não tem nada além do cadastro.{/if}</p>
        {#each p.avisos as a (a)}<p class="aviso">{a}</p>{/each}
        {#if p.impede}<p class="aviso para" role="alert">{p.impede.mensagem}</p>
          {#if p.impede.codigo === 'ja_saiu_do_plano'}<button class="bt tinta todo" onclick={troca}>Juntar ao contrário</button>
          {:else if p.impede.codigo === 'dois_planos'}{#key p}{#each [p.sai, p.fica] as x (x.id)}<div class="plano"><h3>{x.id === p.fica.id ? 'Na ficha que fica' : 'Na ficha que sai'}</h3><NoPlano paciente={x.id} onmudou={() => void olha()} /></div>{/each}{/key}{/if}
        {:else}
          <PorQue motivos={['Cadastro feito duas vezes', 'O nome mudou']} bind:valor={motivo} />
          <Pin acao="Juntar as fichas" pronto={motivo.trim().length > 4} onassina={(pin) => junta(pin, fecha)} />
        {/if}
      {:else if lados.sai && !erro}<p class="apoio" role="status">Comparando as duas fichas</p>
      {:else if !sai && !erro}<p class="apoio">Procure pelo nome, telefone ou CPF. Você vê as duas lado a lado antes de juntar.</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .lados {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: 10px;
  }
  .alto {
    padding: 10px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  .fica {
    border-color: var(--cor);
    background: var(--suave);
  }
  .alto span {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 550;
  }
  .fica span {
    color: var(--tinta);
  }
  .alto b,
  .alto small {
    display: block;
    overflow-wrap: anywhere;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  table {
    width: 100%;
    border-spacing: 0;
    table-layout: fixed;
  }
  th {
    width: 92px;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 500;
    text-align: center;
  }
  td {
    height: 36px;
    padding: 4px 14px;
    border-bottom: 1px solid var(--linha);
    color: var(--tinta-2);
    overflow-wrap: anywhere;
  }
  th {
    border-bottom: 1px solid var(--linha);
  }
  .vale {
    color: var(--tinta);
    font-weight: 550;
  }
  .risca {
    text-decoration: line-through;
    text-decoration-color: var(--tinta-3);
  }
  .vazio {
    color: var(--link);
  }
  h3 {
    margin-bottom: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .aviso {
    display: flex;
    gap: 9px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .para {
    background: var(--critico-suave);
    color: var(--critico);
  }
  @media (max-width: 480px) {
    td {
      padding-inline: 6px;
      font-size: 13px;
    }
    th {
      width: 76px;
    }
  }
</style>
