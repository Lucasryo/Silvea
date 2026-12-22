<script lang="ts">
  import { onMount } from 'svelte';
  import { traz } from '../agenda/mao';
  import Chips from '../dinheiro/Chips.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, horaDe, partes, somaDias } from '../nucleo/tempo';
  import type { Dia, Id } from '../nucleo/tipos';
  import Mensagem from '../orcamentos/Mensagem.svelte';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem as Ponto } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { mensagem, MOTIVOS, mostraFone, nomePasso, porque, zap } from './regra';
  import type { Andou, Contato } from './tipos';

  /** Tudo de um contato: falar, anotar, marcar, desistir e voltar atrás. */
  interface Props { id: Id; de: Ponto; comeca?: Parte; onfecha: () => void; onmudou: () => void; onedita: (c: Contato, de: Ponto) => void }
  type Parte = '' | 'falar' | 'anotar' | 'desistiu' | 'ficha' | 'apagar';
  const { id, de, comeca = '', onfecha, onmudou, onedita }: Props = $props();
  const f = new Fonte(() => le<{ contato: Contato; passos: Andou[] }>(`/contatos/${id}`));
  const c = $derived(f.dado?.contato);
  onMount(() => {
    void f.busca();
    return vigia(['contato', 'compromisso'], f.busca);
  });
  // svelte-ignore state_referenced_locally
  let parte = $state<Parte>(comeca);
  let como = $state<'ligacao' | 'anotacao' | 'mensagem'>('ligacao');
  let texto = $state('');
  let chamar = $state<Dia | ''>('');
  let motivo = $state<string | null>(null);
  let livre = $state('');
  let erro = $state('');
  let indo = $state(false);
  const quando = $derived(c && porque(c, sessao.hoje, sessao.agora, sessao.fuso));
  const TIPO = { anotacao: 'Anotou', ligacao: 'Ligou', mensagem: 'Mandou mensagem', etapa: 'Mudou', ligou_paciente: 'Virou paciente', soltou_paciente: 'Soltou da ficha' };
  const ETAPA: Record<string, string> = { novo: 'sem resposta', conversa: 'conversando', perdido: 'desistiu' };
  const conta = (p: Andou): string => (p.tipo === 'etapa' && p.texto ? p.texto.replace(/^(\w+) para (\w+)$/, (_, a: string, b: string) => `de ${ETAPA[a] ?? a} para ${ETAPA[b] ?? b}`).replace(/^perdido: /, 'desistiu. ') : (p.texto ?? ''));

  async function faz(rota: string, corpo: Record<string, unknown>, depois?: (n: Contato) => void): Promise<void> {
    if (!c || indo) return;
    indo = true;
    erro = '';
    try {
      const n = await pede<Contato>('POST', `/contatos/${c.id}/${rota}`, { versao: c.versao, ...corpo });
      parte = '';
      texto = livre = '';
      motivo = null;
      depois?.(n);
      onmudou();
      await f.busca();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga')) void f.busca();
    } finally {
      indo = false;
    }
  }
  /** Volta a etapa de antes com a versão nova, mesmo com o pop-out já fechado. */
  const volta = (n: Contato, etapa: string, m: string | null) => (): void =>
    void pede('POST', `/contatos/${n.id}/etapa`, { versao: n.versao, etapa, motivo: m }).then(() => { onmudou(); void f.busca(); }, (e) => avisos.ruim(recado(e)));
  function desistiu(): void {
    const antes = c!;
    void faz('etapa', { etapa: 'perdido', motivo: motivo === 'outro' ? livre.trim() : motivo }, (n) => avisos.mostra(`${antes.nome} saiu da fila`, volta(n, antes.etapa, null)));
  }
  async function marcar(fecha: () => void): Promise<void> {
    if (!c) return;
    const vai = (p: { id: Id; nome: string }): void => {
      traz(p);
      fecha();
      rota.vai('/agenda');
    };
    if (c.paciente) return vai(c.paciente);
    await faz('paciente', {}, (n) => { if (n.paciente) vai(n.paciente); });
  }
</script>

<Pop titulo={c?.nome ?? 'Contato'} sub={c ? `${mostraFone(c.telefone)}${c.origem ? `, veio por ${c.origem.nome}` : ''}` : ''} tipo="gaveta" largura={460} {de} {onfecha}>
  {#snippet children(fecha)}
    {#if c && quando}
      <div class="pilha">
        <div class="linha quebra"><span class={['etiqueta', { cor: c.passo === 'marcou', feito: c.passo === 'veio' }]}>{nomePasso(c.passo)}</span><span class={{ tarde: quando.tarde }}>{quando.t}{c.passo === 'marcou' && c.marcado_para ? ` às ${horaDe(c.marcado_para, sessao.fuso)}` : ''}</span></div>
        {#if c.interesse || c.valor}<p class="quer">{c.interesse ?? 'Sem dizer o que procura'}{#if c.valor}<b>{reais(c.valor)}</b>{/if}</p>{/if}
        {#if c.passo === 'marcou' || c.passo === 'veio'}<p class="apoio">Este passo vem da agenda. Se a recepção desfizer lá, volta sozinho aqui.</p>{/if}

        {#if parte === ''}
          <div class="acoes">
            <button class="bt" onclick={() => (parte = 'falar')}><Icone nome="conversa" t={18} />Mensagem pronta</button>
            <button class="bt" onclick={() => (parte = 'anotar')}><Icone nome="lapis" t={18} />Anotar conversa</button>
            {#if c.passo === 'perdido'}<button class="bt" disabled={indo} onclick={() => faz('etapa', { etapa: 'conversa' })}><Icone nome="historia" t={18} />Voltou a falar</button>
            {:else if c.passo !== 'veio'}<button class="bt" onclick={() => (parte = 'desistiu')}><Icone nome="x" t={18} />Desistiu</button>{/if}
            <button class="bt" onclick={(e) => { const d = origemDe(e); const x = c; fecha(); setTimeout(() => onedita(x, d), 160); }}><Icone nome="pessoa" t={18} />Mudar dados</button>
          </div>
        {:else if parte === 'falar'}
          <div class="caixa sobe">
            <Mensagem texto={mensagem(c, sessao.clinica?.nome ?? 'clínica')} oncopia={() => { como = 'mensagem'; }} />
            {#if c.telefone}<a class="bt todo" href={zap(c.telefone, mensagem(c, sessao.clinica?.nome ?? 'clínica'))} target="_blank" rel="noreferrer" onclick={() => (como = 'mensagem')}><Icone nome="mandar" t={18} />Abrir no WhatsApp</a>{/if}
            <button class="bt todo" disabled={indo} onclick={() => faz('passos', { tipo: 'mensagem', chamar_em: somaDias(sessao.hoje, 2) }, () => avisos.mostra('Anotado. Lembro de chamar em 2 dias'))}><Icone nome="certo" t={18} />Já mandei, lembrar em 2 dias</button>
          </div>
        {:else if parte === 'anotar'}
          <form class="caixa pilha sobe" onsubmit={(e) => { e.preventDefault(); void faz('passos', { tipo: como, texto: texto.trim() || null, chamar_em: chamar || null }); }}>
            <Chips nome="O que aconteceu" opcoes={[{ v: 'ligacao', t: 'Liguei' }, { v: 'mensagem', t: 'Mandei mensagem' }, { v: 'anotacao', t: 'Só anotar' }]} valor={como} onmuda={(v) => (como = v)} />
            <label class="campo"><span>O que foi falado</span><textarea class="entrada" rows="3" maxlength="1000" bind:value={texto}></textarea></label>
            <Quando nome="Chamar de novo" opcoes={[{ v: '', t: 'Não precisa' }, { v: somaDias(sessao.hoje, 1), t: 'Amanhã' }, { v: somaDias(sessao.hoje, 7), t: 'Em uma semana' }]} valor={chamar} min={sessao.hoje} onmuda={(d) => (chamar = d)} />
            <button class="bt tinta todo" disabled={indo || (como === 'anotacao' && texto.trim().length < 2)}>Guardar</button>
          </form>
        {:else if parte === 'desistiu'}
          <div class="caixa pilha sobe">
            <Chips nome="Por quê?" opcoes={[...MOTIVOS.map((m) => ({ v: m, t: m })), { v: 'outro', t: 'Outro motivo' }]} valor={motivo} onmuda={(v) => (motivo = v)} />
            {#if motivo === 'outro'}<label class="campo sobe"><span>Qual?</span><input class="entrada" maxlength="200" bind:value={livre} /></label>{/if}
            <button class="bt tinta todo" disabled={indo || !motivo || (motivo === 'outro' && livre.trim().length < 2)} onclick={desistiu}>Tirar da fila</button>
          </div>
        {:else if parte === 'ficha'}
          <div class="caixa pilha sobe"><AchaPaciente rotulo="Qual ficha é desta pessoa?" foco onescolhe={(p) => p && void faz('paciente', { paciente_id: p.id })} /></div>
        {:else}
          <div class="caixa pilha sobe">
            <p>O nome, o telefone e as anotações somem de vez. Isto não se desfaz. Use quando a pessoa pedir para sair.</p>
            <label class="campo"><span>Motivo</span><input class="entrada" maxlength="200" bind:value={livre} /></label>
            <Pin acao="Apagar de vez" pronto={livre.trim().length > 1} onassina={async (pin) => { await pede('POST', `/contatos/${c.id}/apagar`, { versao: c.versao, pin, motivo: livre.trim() }); fecha(); onmudou(); avisos.mostra('Contato apagado'); }} />
          </div>
        {/if}
        {#if parte}<button class="bt solto todo" onclick={() => { parte = ''; erro = ''; }}>Voltar</button>{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}

        {#if f.dado?.passos.length}
          <h3>O caminho até aqui</h3>
          <ol>{#each f.dado.passos as p, i (p.id)}<li class="sobe" style:--i={Math.min(i, 8)}><b>{TIPO[p.tipo]}</b><small>{p.por}, {diaCurto(partes(p.quando, sessao.fuso).dia)} às {horaDe(p.quando, sessao.fuso)}</small>{#if p.texto}<p>{conta(p)}</p>{/if}</li>{/each}</ol>
        {/if}
        {#if sessao.pode('EditarPaciente') && parte === ''}
          <div class="linha quebra fim">
            {#if c.paciente}<a class="bt solto" href="/pacientes/{c.paciente.id}" onclick={(e) => { e.preventDefault(); const p = c.paciente!.id; fecha(); rota.vai(`/pacientes/${p}`); }}>Abrir ficha</a>
              <button class="bt solto" disabled={indo} onclick={() => { const p = c.paciente!.id; void faz('soltar', {}, (n) => avisos.mostra('Solto da ficha', () => void pede('POST', `/contatos/${n.id}/paciente`, { versao: n.versao, paciente_id: p }).then(() => { onmudou(); void f.busca(); }, (e) => avisos.ruim(recado(e))))); }}>Soltar da ficha</button>
            {:else}<button class="bt solto" onclick={() => (parte = 'ficha')}>Já é paciente</button>{/if}
            <button class="bt solto critico" onclick={() => { livre = ''; parte = 'apagar'; }}>Apagar contato</button>
          </div>
        {/if}
      </div>
    {:else if f.erro}<p class="erro" role="alert">{f.erro}</p><button class="bt" onclick={f.busca}>Tentar de novo</button>
    {:else}<p class="apoio" role="status">Buscando a conversa</p>{/if}
  {/snippet}
  {#snippet pe(fecha)}
    {#if c && c.passo !== 'marcou' && c.passo !== 'veio' && sessao.pode('EditarAgenda') && (c.paciente || sessao.pode('EditarPaciente'))}
      <button class="bt tinta todo" disabled={indo} onclick={() => marcar(fecha)}><Icone nome="agenda" t={18} />Marcar horário</button>
    {:else if c}<button class="bt todo" onclick={fecha}>Fechar</button>{/if}
  {/snippet}
</Pop>

<style>
  .quer {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: 15px;
  }
  b {
    font-weight: 600;
  }
  .tarde {
    color: var(--atencao);
    font-weight: 500;
  }
  .acoes {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .acoes .bt {
    justify-content: flex-start;
    padding-inline: 12px;
    font-size: 13px;
  }
  .caixa {
    display: grid;
    gap: 12px;
    padding: 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  ol {
    display: grid;
    gap: 14px;
  }
  li {
    padding-left: 14px;
    border-left: 2px solid var(--linha);
    font-size: 13px;
  }
  li small {
    margin-left: 8px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .fim {
    border-top: 1px solid var(--linha);
    padding-top: 10px;
    gap: 2px;
  }
  .fim .bt {
    padding-inline: 10px;
    font-size: 13px;
  }
</style>
