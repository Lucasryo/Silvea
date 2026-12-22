<script lang="ts">
  import { untrack } from 'svelte';
  import Checa from '../infusao/Checa.svelte';
  import { Folha } from '../infusao/estado.svelte';
  import Prescreve from '../infusao/Prescreve.svelte';
  import Sala from '../infusao/Sala.svelte';
  import { busca, ErroApi, le, pede, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { instante } from '../nucleo/tempo';
  import type { Infusao, Lista } from '../nucleo/tipos';
  import Comeco from '../pecas/Comeco.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  const id = $derived(rota.pedacos[0] === 'infusao' ? rota.pedacos[1] : undefined);
  let p = $state.raw<Folha | null>(null);
  let erro = $state('');
  let naoCriou = $state('');
  let vez = $state(0);
  let criando = false;

  $effect(() => {
    void vez;
    const x = id;
    erro = '';
    if (untrack(() => p?.dados.id) === x) return;
    untrack(() => p?.larga());
    p = null;
    if (!x || x === 'nova') return;
    le<Infusao>(`/infusoes/${x}`).then((d) => x === id && (p = new Folha(d)), (e) => x === id && (erro = e instanceof ErroApi && e.status === 404 ? 'Esta folha não existe ou é de outra clínica.' : recado(e)));
  });
  $effect(() => {
    const f = p;
    if (!f) return;
    const a = aoVivo.ouve('mudou', (x) => {
      const m = x as Mudou;
      if (m.tipo === 'infusao' && m.id === f.dados.id) void f.recarrega().catch(() => {});
    });
    const b = aoVivo.ouve('recarregue', () => void f.recarrega().catch(() => {}));
    return () => {
      a();
      b();
    };
  });
  $effect(() => () => untrack(() => p?.larga()));

  /** Rascunho meu que ficou aberto volta, em vez de nascer outro igual. */
  async function comeca(pessoa: { id: string }, compromisso_id: string | null): Promise<void> {
    if (criando) return;
    criando = true;
    naoCriou = '';
    try {
      const l = await le<Lista<{ id: string; situacao: string; profissional: string }>>(`/infusoes${busca({ paciente_id: pessoa.id })}`);
      const meu = l.itens.find((x) => x.situacao === 'rascunho' && x.profissional === sessao.eu?.usuario.nome);
      if (meu) {
        avisos.mostra('Você já tinha começado esta folha.');
        rota.vai(`/infusao/${meu.id}`);
      } else {
        const inicio = instante(sessao.hoje, Math.min(1435, Math.ceil((sessao.minuto + 10) / 5) * 5), sessao.fuso);
        const d = await pede<Infusao>('POST', '/infusoes', { id: uuid7(), paciente_id: pessoa.id, compromisso_id, indicacao: '', orientacao: '', inicio, itens: [] }, { repete: true });
        p = new Folha(d);
        rota.vai(`/infusao/${d.id}`);
      }
    } catch (e) {
      naoCriou = recado(e);
    }
    criando = false;
  }
</script>

<svelte:window onpagehide={() => p?.despede()} ononline={() => p?.acorda()} onbeforeunload={(e) => p?.pendente && e.preventDefault()} />

{#if p && p.dados.id === id}
  {#key p}{#if p.escreve}<Prescreve {p} />{:else if p.dados.situacao === 'rascunho'}<Vazio titulo="Ainda é rascunho" texto="Só {p.dados.profissional.nome} vê e termina esta folha. Ela aparece na sala depois de assinada."><button class="bt tinta" onclick={() => rota.vai('/infusao')}>Ver a sala</button></Vazio>{:else}<Checa {p} />{/if}{/key}
{:else if id === 'nova'}
  <Comeco titulo="Para quem é a infusão?" texto="Escolha a pessoa. A folha começa em rascunho e só vai para a sala depois do seu PIN." erro={naoCriou} onescolhe={comeca} />
{:else if id && erro}
  <Vazio titulo="Não abriu" texto={erro}><div class="linha"><button class="bt" onclick={() => rota.vai('/infusao')}>Ver a sala</button><button class="bt tinta" onclick={() => vez++}>Tentar de novo</button></div></Vazio>
{:else if id}<p class="pagina apoio surge" role="status">Abrindo a folha</p>
{:else}<Sala />{/if}
