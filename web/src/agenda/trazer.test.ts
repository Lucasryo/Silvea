import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render } from 'svelte/server';

/** A janela de marcar desenhada inteira, com a pessoa que já tem horário na terça, dia 5, com a Marina. */
const { quem } = vi.hoisted(() => {
  const ouve = { addEventListener: () => {} };
  Object.assign(globalThis, ouve, { location: { pathname: '/', search: '' }, document: { ...ouve, hidden: false } });
  return { quem: { proximos: [{ id: 'c1', inicio: '2027-01-05T13:00:00Z', profissional_id: 'marina', tipo_id: 'consulta', situacao: 'marcado' }], faltas_ano: 0, desmarcou_ano: 0, veio_ano: 1, ultima_visita: null, ultima_com: null, aceita_mensagem: true, telefone: null } };
});
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le: async (c: string) => (c.startsWith('/agenda/quem/') ? quem : { itens: [], tipos: [], salas: [], equipamentos: [] }) }));

import type { Profissional } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import PopMarcar, { type Rascunho } from './PopMarcar.svelte';
import { quemSao } from './quem.svelte';

const tipos = [{ id: 'consulta', nome: 'Consulta', duracao_min: 30 }, { id: 'retorno', nome: 'Retorno', duracao_min: 30 }];
const tela = (r: Partial<Rascunho>): string =>
  render(PopMarcar, { props: { r: { paciente: { id: 'teresa', nome: 'Teresa Prado' }, profissional_id: 'davi', dia: '2027-01-06', min: 600, ...r }, de: undefined, onfecha: () => {}, onsombra: () => {} } }).body;

beforeEach(async () => {
  agenda.profissionais = [{ id: 'marina', nome: 'Marina', curto: 'Marina', tipos }, { id: 'davi', nome: 'Davi', curto: 'Davi', tipos }] as unknown as Profissional[];
  agenda.tipos = tipos as unknown as typeof agenda.tipos;
  await quemSao.busca('teresa', true);
});

describe('trazer para cá o horário que a pessoa já tem', () => {
  it('sem serviço nem quem atende, conta que ela já vem e não oferece levar para onde a tela não mostra', () => {
    const t = tela({ aberto: 'tudo' });
    expect(t).toContain('Já vem');
    expect(t).not.toContain('Trazer esse para cá');
  });
  it('escolhido o serviço, ou quem atende, oferece', () => {
    expect(tela({ aberto: 'tudo', tipo_id: 'consulta' })).toContain('Trazer esse para cá');
    expect(tela({ aberto: 'servico' })).toContain('Trazer esse para cá');
    expect(tela({})).toContain('Trazer esse para cá');
  });
});
