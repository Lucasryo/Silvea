<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, duracao, hora, horaDe, instante, somaDias } from '../nucleo/tempo';
  import type { Dia, Id } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import NovoPaciente from '../pecas/NovoPaciente.svelte';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import type { Conta } from './Encaixe.svelte';
  import { agenda } from './estado.svelte';
  import Quem from './Quem.svelte';
  import Repete, { type Serie } from './Repete.svelte';
  import { visao } from './visao.svelte';

  export interface Rascunho { paciente: { id: Id; nome: string } | null; profissional_id: Id; dia: Dia; min: number; tipo_id?: Id | undefined; sala_id?: Id | null | undefined; espera_id?: Id | null; repete?: boolean | undefined }
  interface Props { r: Rascunho; de: Origem | undefined; onfecha: () => void; onsombra: (s: { chave: string; de: number; ate: number } | null) => void }
  const { r, de, onfecha, onsombra }: Props = $props();

  // O pop-out começa do que foi tocado e depois é da pessoa.
  // svelte-ignore state_referenced_locally
  const ini = r;
  let paciente = $state(ini.paciente);
  let prof = $state(ini.profissional_id);
  let dia = $state(ini.dia);
  let min = $state(ini.min);
  let nova = $state<string | null>(null);
  const tipos = $derived(agenda.prof(prof)?.tipos.map((t) => ({ ...t, nome: agenda.nomeTipo(t.id) })) ?? []);
  let tipoQuer = $state<Id | undefined>(ini.tipo_id);
  const tipo = $derived(tipos.some((t) => t.id === tipoQuer) ? tipoQuer! : (tipos[0]?.id ?? ''));
  let durQuer = $state<number | null>(null);
  const dur = $derived(durQuer ?? agenda.duracaoDe(prof, tipo));
  let sala = $state<Id | null | undefined>(ini.sala_id);
  let aparelho = $state<Id>('');
  let nota = $state('');
  /** Por vídeo ou na clínica. Sem escolher, vale o jeito do tipo. */
  let longe = $state<boolean | null>(null);
  let encaixe = $state(false);
  let erro = $state('');
  let ocupado = $state(false);
  let indo = $state(false);
  let serie = $state.raw<Serie | null>(null);
  let repete = $state<Repete>();
  /** Quem já está neste lugar: o encaixe se mostra antes de alguém tentar marcar por cima. */
  const choca = $derived(serie ? undefined : agenda.doDia(dia).find((c) => c.profissional_id === prof && c.situacao !== 'faltou' && c.versao > 0 && Date.parse(c.inicio) < Date.parse(instante(dia, min, sessao.fuso)) + dur * 60_000 && Date.parse(c.fim) > Date.parse(instante(dia, min, sessao.fuso))));
  const cheio = $derived(Boolean(ocupado || choca));
  const mostra = $derived(sessao.tem('encaixe_certo'));
  let conta = $state<Conta>({ pode: true, acima: false });

  /** O que a pessoa precisa ouvir ao telefone, antes de desligar. */
  void agenda.buscaCatalogo();
  const preparo = $derived(agenda.catalogo?.tipos.find((t) => t.id === tipo)?.preparo);

  const doTipo = $derived(agenda.tipos.find((t) => t.id === tipo)?.por_video ?? false);

  $effect(() => {
    onsombra(dia === visao.dia || visao.modo === 'semana' ? { chave: visao.modo === 'semana' ? dia : visao.por === 'prof' ? prof : (salaFinal ?? ''), de: min, ate: min + dur } : null);
    return () => onsombra(null);
  });
  /** A sala fixa de quem atende, enquanto estiver em uso. */
  const fixa = $derived(agenda.prof(prof)?.sala_id ?? null);
  const salaFinal = $derived(sala !== undefined ? sala : agenda.salas.some((s) => s.id === fixa) ? fixa : null);

  function mexe(): void {
    erro = '';
    ocupado = encaixe = false;
  }
  async function marca(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!paciente) return void (erro = 'Escolha quem vem.');
    if (serie) {
      indo = true;
      const x = await agenda.marcaSerie({ paciente, profissional_id: prof, sala_id: salaFinal, tipo_id: tipo, duracao_min: dur, nota: nota.trim() || null, espera_id: ini.espera_id ?? null, ...(aparelho && { equipamento_id: aparelho }), ...(longe !== null && longe !== doTipo && { por_video: longe }) }, serie.inicios, serie.fala);
      indo = false;
      if (!x) return fecha();
      erro = x.message;
      return repete?.confere();
    }
    indo = true;
    const x = await agenda.marca({ paciente, profissional_id: prof, sala_id: salaFinal, tipo_id: tipo, inicio: instante(dia, min, sessao.fuso), duracao_min: dur, encaixe: encaixe || Boolean(choca), nota: nota.trim() || null, espera_id: ini.espera_id ?? null, ...(aparelho && { equipamento_id: aparelho }), ...(longe !== null && longe !== doTipo && { por_video: longe }), ...(cheio && conta.acima && { acima_do_teto: true }) });
    indo = false;
    if (!x) return fecha();
    erro = x.message;
    ocupado = x.codigo === 'horario_ocupado' || x.codigo === 'sala_ocupada';
  }
</script>

<Pop capa="agenda" titulo={nova !== null ? 'Ficha nova' : `Marcar às ${hora(min)}`} sub={nova !== null ? 'O nome já basta para começar.' : `${alta(diaFalado(dia, sessao.hoje))}, ${agenda.prof(prof)?.curto ?? ''}, ${agenda.nomeSala(salaFinal).toLowerCase()}`} {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if nova !== null}
      <NovoPaciente nome={nova} onpronto={(p) => { paciente = { id: p.id, nome: p.nome_social ?? p.nome }; nova = null; }} />
    {:else}
      <form id="marcar" class="pilha" onsubmit={(e) => marca(e, fecha)}>
        {#key paciente?.id}<div data-mao>
          <AchaPaciente escolhido={paciente} foco={!paciente} onescolhe={(p) => { paciente = p && { id: p.id, nome: p.nome_social ?? p.nome }; erro = ''; }} onnovo={sessao.pode('EditarPaciente') ? (n) => (nova = n) : undefined} />
        </div>{/key}
        {#if paciente}{#key paciente.id}<Quem id={paciente.id} para={{ inicio: instante(dia, min, sessao.fuso), profissional_id: prof, sala_id: salaFinal }} onfoi={fecha} />{/key}{/if}
        {#if agenda.profissionais.length > 1}
          <label class="campo"><span>Com quem</span><select class="entrada" data-mao bind:value={prof} onchange={() => { sala = undefined; mexe(); }}>{#each agenda.profissionais as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>
        {/if}
        <fieldset>
          <legend class="rotulo">Tipo</legend>
          <div class="tipos" data-mao>{#each tipos as t (t.id)}<button type="button" class={{ sim: t.id === tipo }} aria-pressed={t.id === tipo} onclick={() => { tipoQuer = t.id; durQuer = null; mexe(); }}>{t.nome}</button>{/each}</div>
        </fieldset>
        {#if sessao.tem('telemedicina')}<fieldset><legend class="rotulo">Onde</legend><div class="tipos">{#each [false, true] as q (q)}<button type="button" class={{ sim: (longe ?? doTipo) === q }} aria-pressed={(longe ?? doTipo) === q} onclick={() => (longe = q)}>{q ? 'Por vídeo' : 'Na clínica'}</button>{/each}</div></fieldset>{/if}
        <div class="dois" data-mao>
          <div class="campo"><span>Dia</span><input class="entrada" type="date" aria-label="Dia" min={sessao.hoje} bind:value={() => dia, (v) => { if (v) { dia = v; mexe(); } }} /></div>
          <div class="campo"><span>Sala</span><select class="entrada" aria-label="Sala" value={salaFinal ?? ''} onchange={(e) => { sala = e.currentTarget.value || null; mexe(); }}><option value="">Sem sala</option>{#each agenda.salas as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></div>
          <div class="campo"><span>Início</span><Passo nome="Início" texto={hora(min)} onmenos={() => { min -= 15; mexe(); }} onmais={() => { min += 15; mexe(); }} menos={min >= 15} mais={min + dur < 1425} /></div>
          <div class="campo"><span>Duração</span><Passo nome="Duração" texto={duracao(dur)} onmenos={() => { durQuer = dur - 5; mexe(); }} onmais={() => { durQuer = dur + 5; mexe(); }} menos={dur > 5} mais={dur < 720} /></div>
          {#if agenda.equipamentos.length}<div class="campo tudo"><span>Aparelho</span><select class="entrada" aria-label="Aparelho" bind:value={aparelho} onchange={mexe}><option value="">Nenhum</option>{#each agenda.equipamentos as x (x.id)}<option value={x.id}>{x.nome}</option>{/each}</select></div>{/if}
        </div>
        {#if sessao.eu?.convenios}{#await import('../convenios/Aviso.svelte') then { default: AvisoConvenio }}<AvisoConvenio paciente={paciente?.id} {tipo} {dia} />{/await}{/if}
        {#if cheio}
          <p class="cheio"><b>{choca ? `${choca.paciente.nome} está neste horário` : 'Este horário já está ocupado'}</b>{choca ? `, até ${horaDe(choca.fim, sessao.fuso)}` : ''}.{mostra && !conta.pode ? '' : ' Dá para entrar como encaixe.'}</p>
          {#if mostra}{#await import('./Encaixe.svelte') then { default: Encaixe }}<Encaixe {prof} {tipo} {dur} {dia} {min} onmin={(m) => { min = m; mexe(); }} onconta={(c) => (conta = c)} />{/await}{/if}
        {/if}
        <Repete bind:this={repete} ja={ini.repete} {prof} {tipo} sala={salaFinal} {aparelho} {dur} {dia} {min} onmuda={(s) => (serie = s)} />
        {#if preparo}<p class="preparo"><b>Avise antes de desligar</b>{preparo}</p>{/if}
        <input class="entrada" aria-label="Recado para a equipe, sem dado de saúde" placeholder="Recado, sem dado de saúde" maxlength="500" bind:value={nota} />
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      </form>
    {/if}
  {/snippet}
  {#snippet pe()}
    {#if nova !== null}<button class="bt solto todo" onclick={() => (nova = null)}>Voltar</button>
    {:else}
      <div class="fim-marcar">
        {#if serie}
          <button class="bt tinta todo" form="marcar" data-mao-fim disabled={indo || serie.lendo || serie.presas > 0 || serie.inicios.length < 2}>{serie.presas ? (serie.presas === 1 ? 'Falta escolher uma data' : `Faltam ${serie.presas} datas`) : `Marcar ${serie.inicios.length} horários`}</button>
        {:else if cheio}
          <button type="submit" class="bt tinta todo" form="marcar" data-mao-fim disabled={indo || (mostra && !conta.pode)} onclick={() => (encaixe = true)}>Encaixar às {hora(min)}</button>
        {:else}
          <button class="bt tinta todo" form="marcar" data-mao-fim disabled={indo}>Marcar às {hora(min)}</button>
        {/if}
        <p class="miudo fim">Termina às {hora(min + dur)}{dia < sessao.hoje ? '. Este dia já passou' : dia === somaDias(sessao.hoje, 0) && min + 15 < sessao.minuto ? '. Este horário já passou' : ''}.</p>
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  .fim-marcar {
    display: grid;
    gap: 8px;
    width: 100%;
  }
  .tipos {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 6px;
  }
  .tipos button {
    flex: 1 1 auto;
    min-height: var(--alvo);
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 600;
    text-align: center;
  }
  .tipos .sim {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .dois > * {
    min-width: 0;
  }
  .tudo {
    grid-column: 1 / -1;
  }
  .cheio {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .cheio b {
    color: var(--tinta);
    font-weight: 600;
  }
  .preparo {
    padding-left: 11px;
    border-left: 2px solid var(--linha-forte);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .preparo b {
    display: block;
    color: var(--tinta);
    font-weight: 550;
  }
  .fim {
    text-align: center;
  }
</style>
