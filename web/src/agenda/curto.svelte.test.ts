// @vitest-environment happy-dom
import { pal } from '../areas/palavras.svelte';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

/** O Marcar curto, com toque de verdade: o que a pessoa já disse vira uma linha, e o que avisa nunca se esconde. */
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le: async () => ({ itens: [], tipos: [], salas: [], equipamentos: [], proximos: [] }) }));
vi.mock('./quanto.svelte', () => ({ quanto: { busca: () => {}, de: () => null } }));

import { ErroApi } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { instante } from '../nucleo/tempo';
import type { Eu, Profissional } from '../nucleo/tipos';
import { recente } from '../pecas/recente.svelte';
import { agenda } from './estado.svelte';
import PopMarcar, { type Rascunho } from './PopMarcar.svelte';

const tipos = [{ id: 'consulta', nome: 'Consulta', duracao_min: 45 }, { id: 'retorno', nome: 'Retorno', duracao_min: 30 }];
let janela: Record<string, unknown> | undefined;
let marca: ReturnType<typeof vi.spyOn>;
const texto = (): string => document.body.textContent.replace(/\s+/g, ' ');
const botao = (diz: string): HTMLButtonElement => {
  const b = [...document.querySelectorAll('button')].find((x) => x.textContent.trim().startsWith(diz));
  if (!b) throw new Error(`Sem botão ${diz} em: ${texto()}`);
  return b;
};
const campo = (): HTMLInputElement => document.querySelector('input[role="combobox"]')!;
const tem = (nome: string): boolean => Boolean(document.querySelector(`[aria-label="${nome}"]`));
async function abre(r: Partial<Rascunho> = {}): Promise<void> {
  janela = mount(PopMarcar, { target: document.body, props: { r: { paciente: null, profissional_id: 'marina', dia: '2027-01-06', min: 480, ...r }, de: undefined, onfecha: () => {}, onsombra: () => {} } });
  await vi.waitFor(() => { flushSync(); expect(document.querySelector('#marcar')).toBeTruthy(); });
}

beforeEach(() => {
  // Dois dias antes do dia que estes testes marcam. Só a data para: as esperas seguem na hora real.
  vi.useFakeTimers({ toFake: ['Date'], now: new Date('2027-01-04T13:00:00Z') });
  sessao.agora = Date.now();
  sessao.eu = { usuario: { id: 'ana' }, modulos: [], permissoes: ['EditarPaciente'] } as unknown as Eu;
  agenda.profissionais = [{ id: 'marina', nome: 'Marina', curto: 'Marina', tipos, sala_id: 's1' }] as unknown as Profissional[];
  agenda.tipos = tipos as unknown as typeof agenda.tipos;
  agenda.salas = [{ id: 's1', nome: 'Consultório 1' }] as unknown as typeof agenda.salas;
  vi.spyOn(agenda, 'traz').mockResolvedValue(undefined);
  marca = vi.spyOn(agenda, 'marca').mockResolvedValue(null as never);
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  recente.esquece('joao');
  pal.sozinho = false;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe('Marcar numa hora já tocada', () => {
  it('resume o dia, a sala e o fim, sem perguntar de novo', async () => {
    await abre();
    expect(texto()).toContain('Termina às 08:45');
    expect(texto()).toContain('Consultório 1, uma vez só, sem recado');
    for (const c of ['Dia', 'Sala', 'Duração', 'Horas livres', 'Recado para a equipe, sem dado de saúde']) expect(tem(c), c).toBe(false);
  });
  it('quem trabalha sozinho num lugar só não vê sala nem recado de equipe', async () => {
    pal.sozinho = true;
    await abre();
    expect(texto()).not.toMatch(/Consultório 1|recado/);
    document.querySelector<HTMLButtonElement>('button[aria-label^="Mudar dia"]')!.click();
    await vi.waitFor(() => { flushSync(); expect(tem('Dia')).toBe(true); });
    for (const c of ['Sala', 'Recado para a equipe, sem dado de saúde']) expect(tem(c), c).toBe(false);
  });
  it('dia fechado se diz antes do toque, e o botão não marca', async () => {
    const b = { id: 'b1', profissional_id: null, sala_id: null, inicio: instante('2027-01-06', 0, sessao.fuso), fim: instante('2027-01-07', 0, sessao.fuso), motivo: 'Feriado' };
    agenda.bloqueios.set('b1', b);
    await abre();
    expect(texto()).toContain('Fechado: Feriado.');
    expect(botao('Horário fechado').disabled).toBe(true);
    agenda.bloqueios.set('b1', { ...b, profissional_id: 'davi' });
    flushSync();
    expect(texto()).not.toContain('Fechado');
    agenda.bloqueios.clear();
  });
  it('trocar o serviço muda o fim na linha', async () => {
    await abre();
    botao('Retorno').click();
    flushSync();
    expect(texto()).toContain('Termina às 08:30');
  });
  it('Mudar abre o resto e leva o foco para ele', async () => {
    await abre();
    botao('Mudar').click();
    await vi.waitFor(() => { flushSync(); expect(document.activeElement?.getAttribute('aria-label')).toBe('Dia, hora e sala'); });
    for (const c of ['Dia', 'Sala', 'Duração', 'Recado para a equipe, sem dado de saúde']) expect(tem(c), c).toBe(true);
    expect(texto()).not.toContain('uma vez só, sem recado');
  });
  it('com mais de uma pessoa, a linha diz com quem', async () => {
    agenda.profissionais = [...agenda.profissionais, { id: 'davi', nome: 'Davi', curto: 'Davi', tipos }] as unknown as Profissional[];
    await abre();
    expect(texto()).toContain('Com Marina, consultório 1');
  });
  it('o serviço que esta pessoa não faz abre tudo, para trocar de pessoa', async () => {
    agenda.profissionais = [{ ...agenda.profissionais[0]!, tipos: [tipos[1]!] }, { id: 'davi', nome: 'Davi', curto: 'Davi', tipos }] as unknown as Profissional[];
    await abre({ tipo_id: 'consulta' });
    expect(texto()).toContain('Marina não faz Consulta');
    expect(texto()).toContain('Com quem');
  });
  it('horário que já passou continua avisado, mesmo curto', async () => {
    await abre({ dia: '2020-01-06' });
    expect(tem('Dia')).toBe(false);
    expect(texto()).toContain('Este dia já passou.');
    expect(botao('Marcar mesmo assim')).toBeTruthy();
  });
});

describe('Marcar sem a hora dita', () => {
  it('pelo botão, ou para repetir, tudo vem à vista', async () => {
    await abre({ min: undefined as never });
    expect(tem('Dia')).toBe(true);
    await unmount(janela!);
    await abre({ repete: true });
    expect(tem('Dia')).toBe(true);
  });
  it('outra pessoa marcou a mesma hora primeiro: a janela fica nela, e não encaixa numa hora livre', async () => {
    const dia = '2027-01-06';
    vi.spyOn(agenda, 'leu').mockReturnValue(true);
    vi.spyOn(agenda, 'abertas').mockReturnValue([{ de: 480, ate: 720 }]);
    marca.mockImplementation((async () => {
      agenda.comps.set('dela', { id: 'dela', paciente: { id: 'rui', nome: 'Rui' }, profissional_id: 'marina', sala_id: 's1', tipo_id: 'consulta', inicio: instante(dia, 480, sessao.fuso), fim: instante(dia, 525, sessao.fuso), situacao: 'marcado', versao: 1 } as never);
      return new ErroApi(409, 'horario_ocupado', 'Este horário já tem alguém.');
    }) as never);
    await abre({ min: undefined as never, dia, paciente: { id: 'joao', nome: 'João Pereira' }, tipo_id: 'consulta' });
    await vi.waitFor(() => { flushSync(); expect(botao('Marcar às 08:00')).toBeTruthy(); });
    document.querySelector<HTMLFormElement>('#marcar')!.dispatchEvent(new SubmitEvent('submit', { cancelable: true, bubbles: true }));
    await vi.waitFor(() => { flushSync(); expect(texto()).toContain('Rui está neste horário'); });
    expect(texto()).toContain('Encaixar às 08:00');
    agenda.comps.delete('dela');
  });
});

describe('a hora que outra pessoa pegou com a janela aberta', () => {
  const dia = '2027-01-06';
  const pega = (min: number, dura = 45): void => {
    agenda.comps.set('dela', { id: 'dela', paciente: { id: 'rui', nome: 'Rui' }, profissional_id: 'marina', sala_id: 's1', tipo_id: 'consulta', inicio: instante(dia, min, sessao.fuso), fim: instante(dia, min + dura, sessao.fuso), situacao: 'marcado', versao: 1 } as never);
    flushSync();
  };
  const manda = (): boolean => document.querySelector<HTMLFormElement>('#marcar')!.dispatchEvent(new SubmitEvent('submit', { cancelable: true, bubbles: true }));
  beforeEach(() => {
    vi.spyOn(agenda, 'leu').mockReturnValue(true);
    vi.spyOn(agenda, 'abertas').mockReturnValue([{ de: 480, ate: 720 }]);
  });
  afterEach(() => void agenda.comps.delete('dela'));
  for (const [como, min] of [['proposta pela janela', undefined], ['tocada na agenda', 480]] as const)
    it(`${como}: a hora não muda calada, a janela avisa e a próxima está a um toque`, async () => {
      await abre({ min: min as never, dia, paciente: { id: 'joao', nome: 'João Pereira' }, tipo_id: 'consulta' });
      await vi.waitFor(() => { flushSync(); expect(botao('Marcar às 08:00')).toBeTruthy(); });
      pega(480);
      expect(texto()).toContain('08:00 acabou de ser ocupada');
      expect(texto()).not.toContain('Marcar às 08:45');
      manda();
      expect(marca).not.toHaveBeenCalled();
      botao('Usar 08:45').click();
      flushSync();
      expect(texto()).not.toContain('acabou de ser ocupada');
      manda();
      await vi.waitFor(() => expect(marca).toHaveBeenCalledOnce());
      expect(marca.mock.calls[0]![0]).toMatchObject({ inicio: instante(dia, 525, sessao.fuso), encaixe: false });
    });
  it('ficar nela é escolha: vira encaixe só depois do toque', async () => {
    await abre({ min: undefined as never, dia, paciente: { id: 'joao', nome: 'João Pereira' }, tipo_id: 'consulta' });
    await vi.waitFor(() => { flushSync(); expect(botao('Marcar às 08:00')).toBeTruthy(); });
    pega(480);
    botao('Ficar às 08:00').click();
    flushSync();
    expect(botao('Encaixar às 08:00')).toBeTruthy();
  });
  it('o dia encheu: não pula para outro dia sozinha', async () => {
    await abre({ min: undefined as never, dia, paciente: { id: 'joao', nome: 'João Pereira' }, tipo_id: 'consulta' });
    await vi.waitFor(() => { flushSync(); expect(botao('Marcar às 08:00')).toBeTruthy(); });
    pega(480, 240);
    await new Promise((r) => setTimeout(r, 20));
    flushSync();
    expect(document.querySelector<HTMLInputElement>('input[type="date"]')!.value).toBe(dia);
    expect(texto()).toContain('08:00 acabou de ser ocupada');
  });
  it('trocar o serviço propõe de novo', async () => {
    await abre({ min: undefined as never, dia, paciente: { id: 'joao', nome: 'João Pereira' }, tipo_id: 'consulta' });
    await vi.waitFor(() => { flushSync(); expect(botao('Marcar às 08:00')).toBeTruthy(); });
    pega(480);
    botao('Retorno').click();
    flushSync();
    expect(botao('Marcar às 08:45')).toBeTruthy();
  });
});

describe('quem acabou de entrar', () => {
  it('é sugerido, entra num toque, e deixa de ser sugerido depois de marcado', async () => {
    recente.poe({ id: 'joao', nome: 'João Pereira' });
    await abre();
    expect(campo().value).toBe('');
    botao('João Pereira').click();
    await vi.waitFor(() => { flushSync(); expect(campo().value).toBe('João Pereira'); });
    expect(texto()).toContain('Acabou de entrar. Toque para trocar.');
    document.querySelector<HTMLFormElement>('#marcar')!.dispatchEvent(new SubmitEvent('submit', { cancelable: true, bubbles: true }));
    await vi.waitFor(() => expect(marca).toHaveBeenCalledOnce());
    expect(marca.mock.calls[0]![0]).toMatchObject({ paciente: { id: 'joao' }, profissional_id: 'marina', sala_id: 's1', tipo_id: 'consulta', duracao_min: 45 });
    await vi.waitFor(() => expect(recente.quem).toBe(null));
  });
  it('trocar o nome não perde a primeira letra', async () => {
    await abre({ paciente: { id: 'joao', nome: 'João Pereira' } });
    campo().value = 'R';
    campo().dispatchEvent(new InputEvent('input', { bubbles: true }));
    flushSync();
    expect(campo().value).toBe('R');
  });
  it('a sugestão é só de quem criou a ficha, e por pouco tempo', () => {
    vi.useFakeTimers();
    recente.poe({ id: 'joao', nome: 'João Pereira' });
    expect(recente.quem?.id).toBe('joao');
    sessao.eu = { usuario: { id: 'outra' }, modulos: [], permissoes: [] } as unknown as Eu;
    expect(recente.quem).toBe(null);
    sessao.eu = { usuario: { id: 'ana' }, modulos: [], permissoes: [] } as unknown as Eu;
    vi.advanceTimersByTime(16 * 60_000);
    expect(recente.quem).toBe(null);
    vi.useRealTimers();
  });
});
