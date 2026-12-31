import { agenda } from '../agenda/estado.svelte';
import { le } from '../nucleo/api';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import { partes, segunda, somaDias } from '../nucleo/tempo';
import type { Compromisso, Dia, Id } from '../nucleo/tipos';
import { especie } from './dados';
import { legenda } from './legenda.svelte';
import type { Especie, TutorCurto } from './tipos';

type Contado = { compromisso_id: Id; nome: string | null; n: number; total: number };
type Curto = { paciente_id: Id; especie: Especie; raca: string | null; tutor: TutorCurto };
/** O que cada semana já pedida trouxe por último, e em que vez. Fica entre uma sessão relida e outra, como a legenda. */
const postas = new Map<Dia, { vez: number; itens: Contado[] }>();
let vez = 0;
/** Enche a legenda do que está na agenda: o dono de cada bicho e a sessão de cada horário, em lotes. */
export function segue(): () => void {
  const vistos = new Set<Id>(), semanas = new Set<Dia>();
  let t: ReturnType<typeof setTimeout> | undefined;
  const bicho = sessao.tem('veterinaria') && sessao.pode('VerFichaPaciente'), sessoes = sessao.tem('sessoes_fisio') && sessao.pode('VerAgenda');
  async function donos(): Promise<void> {
    const ids = [...new Set([...agenda.comps.values()].map((c) => c.paciente.id))].filter((i) => !vistos.has(i));
    for (let i = 0; i < ids.length; i += 60) {
      const lote = ids.slice(i, i + 60);
      lote.forEach((x) => vistos.add(x));
      const r = await le<{ itens: Curto[] }>(`/animais?ids=${lote.join(',')}`).catch(() => (lote.forEach((x) => vistos.delete(x)), null));
      for (const a of r?.itens ?? []) legenda.dono.set(a.paciente_id, `${especie(a.especie).toLowerCase()}, de ${a.tutor.nome}`);
    }
  }
  const semanaDe = (c: Compromisso): Dia => segunda(partes(c.inicio, sessao.fuso).dia);
  /** A semana da grade, a de hoje e a de cada horário aberto. */
  const aVista = (): Set<Dia> => new Set([agenda.vista, segunda(sessao.hoje), ...[...legenda.abertos.values()].flatMap((id) => agenda.comps.get(id) ?? []).map(semanaDe)]);
  /** Tira o número que ninguém trocou por outro. O horário que mudou de semana fica com o da semana nova. */
  const tira = (l: Contado[]): void => l.forEach((x) => void (legenda.sessao.get(x.compromisso_id) === x && legenda.sessao.delete(x.compromisso_id)));
  async function contas(): Promise<void> {
    const comGente = new Set([...agenda.comps.values()].map(semanaDe));
    for (const s of [...aVista()].filter((x) => comGente.has(x) && !semanas.has(x))) {
      const minha = ++vez;
      semanas.add(s);
      if (!postas.has(s)) postas.set(s, { vez: 0, itens: [] });
      const r = await le<{ itens: Contado[] }>(`/tratamentos/na-agenda?de=${s}&ate=${somaDias(s, 6)}`).catch(() => (semanas.delete(s), null));
      const antes = postas.get(s)!;
      // A resposta velha pode chegar depois da nova, ou depois de a semana perder o número: não vale mais.
      if (!r || minha < antes.vez) continue;
      for (const x of r.itens) legenda.sessao.set(x.compromisso_id, x);
      tira(antes.itens);
      postas.set(s, { vez: minha, itens: r.itens });
    }
  }
  function logo(): void {
    clearTimeout(t);
    t = setTimeout(() => {
      if (bicho) void donos();
      if (sessoes) void contas();
    }, 250);
  }
  /** A semana à vista se conta de novo. As outras perdem o número, que pode ter mudado, e se contam quando alguém abrir. */
  function reconta(): void {
    const olha = aVista();
    for (const [s, x] of postas) if (!olha.has(s)) {
      tira(x.itens);
      postas.set(s, { vez: ++vez, itens: [] });
    }
    semanas.clear();
  }
  const de_novo = (): void => {
    reconta();
    vistos.clear();
    logo();
  };
  // Com a sessão relida, um aviso pode ter passado sem ninguém ouvir.
  reconta();
  const para = [
    $effect.root(() => {
      $effect(() => {
        void [agenda.comps.size, agenda.vista, sessao.hoje, legenda.abertos.size];
        logo();
      });
    }),
    // Uma sessão contada ou um horário que andou mudam o número de todos os seguintes.
    aoVivo.ouve('mudou', (d) => void (['tratamento', 'sessao'].includes((d as { tipo: string }).tipo) && de_novo())),
    aoVivo.ouve('compromisso', () => {
      if (!sessoes) return;
      reconta();
      logo();
    }),
    aoVivo.ouve('recarregue', de_novo),
  ];
  return () => {
    clearTimeout(t);
    para.forEach((f) => f());
  };
}
