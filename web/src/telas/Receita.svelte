<script lang="ts">
  import { untrack } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { ErroApi, le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { pedidos, type ReceitaPedida } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { semAcento } from '../nucleo/texto';
  import { horaDe } from '../nucleo/tempo';
  import type { ItemReceita, Medicamento, Receita } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Escreve from '../receita/Escreve.svelte';
  import { doTexto, itemDe } from '../receita/leitura';

  const id = $derived(rota.pedacos[0] === 'receita' ? rota.pedacos[1] : undefined);
  let r = $state.raw<Receita | null>(null);
  let erro = $state('');
  let vez = $state(0);
  let abrindo = $state(false);
  const ORDEM = { atendimento: 0, chegou: 1, finalizado: 2, confirmado: 3, marcado: 4 } as Record<string, number>;
  const JA = { atendimento: 'Com você agora', chegou: 'Na recepção', finalizado: 'Consulta encerrada', confirmado: 'Vem hoje', marcado: 'Vem hoje' } as Record<string, string>;
  const deHoje = $derived(
    agenda
      .doDia(sessao.hoje)
      .filter((c) => c.profissional_id === sessao.eu?.usuario.profissional_id && c.situacao in ORDEM)
      .sort((a, b) => ORDEM[a.situacao]! - ORDEM[b.situacao]! || (a.inicio < b.inicio ? -1 : 1))
      .slice(0, 9),
  );
  $effect(() => {
    void vez;
    const x = id;
    erro = '';
    if (x && untrack(() => r?.id) === x) return;
    r = null;
    if (!x) return;
    le<Receita>(`/receitas/${x}`).then(
      (y) => x === id && (r = y),
      (e) => x === id && (erro = e instanceof ErroApi && e.status === 404 ? 'Esta receita não existe ou é de outra clínica.' : recado(e)),
    );
  });
  // Veio de outra tela já sabendo para quem é.
  $effect(() => {
    const p = pedidos.receita;
    if (id || !p) return;
    untrack(() => {
      pedidos.receita = null;
      void comeca(p);
    });
  });

  /** A frase da evolução vira item. Só casa com o catálogo se o nome começar igual; senão fica como foi escrita. */
  async function itemDaFrase(frase: string): Promise<ItemReceita | null> {
    const t = doTexto(frase);
    if (!t) return null;
    const b = semAcento(t.nome);
    const { itens } = await le<{ itens: Medicamento[] }>(`/medicamentos?busca=${encodeURIComponent(t.nome.split(' ')[0]!)}`).catch(() => ({ itens: [] }));
    const igual = itens.filter((m) => semAcento(m.nome).startsWith(b));
    // Dois tamanhos do mesmo remédio e a frase não disse qual: não escolhe pela pessoa.
    const m = igual.length === 1 ? igual[0] : itens.find((x) => semAcento(x.nome) === b);
    return itemDe(m ?? { id: null, nome: t.nome, unidade: 'comprimido', tipo: 'simples' }, t.como);
  }
  async function comeca(p: ReceitaPedida): Promise<void> {
    abrindo = true;
    erro = '';
    try {
      const itens = (await Promise.all(p.frases.map(itemDaFrase))).filter((x) => x !== null);
      const n = await pede<Receita>('POST', '/receitas', { id: uuid7(), paciente_id: p.paciente.id, atendimento_id: p.atendimento_id, itens }, { repete: true });
      r = n;
      rota.vai(`/receita/${n.id}`, true);
    } catch (e) {
      erro = recado(e);
    }
    abrindo = false;
  }
</script>

{#if r && r.id === id}{#key r.id}<Escreve inicial={r} />{/key}
{:else if erro && id}<Vazio titulo="Não abriu" texto={erro}><div class="linha"><button class="bt" onclick={() => rota.vai('/receita')}>Fazer outra</button><button class="bt tinta" onclick={() => vez++}>Tentar de novo</button></div></Vazio>
{:else if id || abrindo}<p class="pagina apoio surge" role="status">Abrindo a receita</p>
{:else if sessao.eu?.usuario.profissional_id}
  <div class="pagina quem">
    <div><h1>Para quem é a receita?</h1><p class="apoio">Escreva como fala. A dose, as vezes e os dias se arrumam sozinhos.</p></div>
    <AchaPaciente rotulo="Paciente" escolhido={null} onescolhe={(p) => p && comeca({ paciente: { id: p.id, nome: p.nome }, atendimento_id: null, frases: [] })} />
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if deHoje.length}
      <section>
        <h2>Suas pessoas de hoje</h2>
        <div class="grade">
          {#each deHoje as c, i (c.id)}
            <button class={['cartao carta linha sobe', { vivo: c.situacao === 'atendimento' }]} style:--i={i} onclick={() => comeca({ paciente: { id: c.paciente.id, nome: c.paciente.nome }, atendimento_id: null, frases: [] })}><Rosto nome={c.paciente.nome} t={40} vivo={c.situacao === 'atendimento'} /><span class="cresce"><b class="corta">{c.paciente.nome}</b><small>{JA[c.situacao]}, {horaDe(c.inicio, sessao.fuso)}</small></span><Icone nome="receita" t={18} /></button>
          {/each}
        </div>
      </section>
    {/if}
  </div>
{:else}<Vazio titulo="Só quem atende faz receita" texto="O seu usuário não está ligado a um profissional." />{/if}

<style>
  .quem {
    display: grid;
    gap: 22px;
    max-width: 1000px;
  }
  .quem > :global(.campo),
  .quem > :global(.acha) {
    max-width: 620px;
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 12px;
    margin-top: 12px;
  }
  .grade button {
    gap: 14px;
    min-height: 76px;
    padding: 12px 18px 12px 14px;
    border-radius: var(--r-g);
  }
  .vivo {
    border-color: var(--ambar);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  h1 {
    margin-bottom: 6px;
  }
</style>
