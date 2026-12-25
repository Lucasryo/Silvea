import { agenda } from '../agenda/estado.svelte';
import { le } from '../nucleo/api';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import { partes, segunda, somaDias } from '../nucleo/tempo';
import type { Dia, Id } from '../nucleo/tipos';
import { especie } from './dados';
import { legenda } from './legenda.svelte';
import type { Especie, TutorCurto } from './tipos';

type Curto = { paciente_id: Id; especie: Especie; raca: string | null; tutor: TutorCurto };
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
  async function contas(): Promise<void> {
    const novas = [...new Set([...agenda.comps.values()].map((c) => segunda(partes(c.inicio, sessao.fuso).dia)))].filter((s) => !semanas.has(s));
    for (const s of novas) {
      semanas.add(s);
      const r = await le<{ itens: { compromisso_id: Id; nome: string | null; n: number; total: number }[] }>(`/tratamentos/na-agenda?de=${s}&ate=${somaDias(s, 6)}`).catch(() => (semanas.delete(s), null));
      for (const x of r?.itens ?? []) legenda.sessao.set(x.compromisso_id, x);
    }
  }
  function logo(): void {
    clearTimeout(t);
    t = setTimeout(() => {
      if (bicho) void donos();
      if (sessoes) void contas();
    }, 250);
  }
  const de_novo = (): void => {
    semanas.clear();
    vistos.clear();
    logo();
  };
  const para = [
    $effect.root(() => {
      $effect(() => {
        void agenda.comps.size;
        logo();
      });
    }),
    // Uma sessão contada ou um horário que andou mudam o número de todos os seguintes.
    aoVivo.ouve('mudou', (d) => void (['tratamento', 'sessao'].includes((d as { tipo: string }).tipo) && de_novo())),
    aoVivo.ouve('compromisso', () => {
      if (!sessoes) return;
      semanas.clear();
      logo();
    }),
    aoVivo.ouve('recarregue', de_novo),
  ];
  return () => {
    clearTimeout(t);
    para.forEach((f) => f());
  };
}
