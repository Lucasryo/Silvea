import { responde } from './pergunta';
import { describe, expect, it } from 'vitest';
import { entende } from '../atendimento/evolucao';
import { leOfx } from '../caixa/extrato';
import { doTexto } from '../receita/leitura';
import { acha, choque, COM_AMOXICILINA, CONTAS, daFamilia, HORARIOS, lugarDe, minutoEm, OFX, TEXTO, vagas } from './regra';

const nair = HORARIOS.find((x) => x.id === 'nair')!;
describe('vitrine', () => {
  it('não marca duas pessoas no mesmo lugar', () => {
    for (const c of HORARIOS) expect(choque(HORARIOS, c, c.prof, c.de), c.nome).toBeNull();
    expect(choque(HORARIOS, nair, 'marina', 540)?.id).toBe('livia');
    const v = vagas(HORARIOS, nair, 'marina');
    expect(v).toContain(630);
    expect(v).not.toContain(615);
    expect(v.every((m) => !choque(HORARIOS, nair, 'marina', m))).toBe(true);
  });
  it('anda a hora com a rolagem, ida e volta', () => {
    const nos = [{ min: 460, topo: 0 }, { min: 480, topo: 1000 }, { min: 900, topo: 1500 }];
    expect(minutoEm(nos, -5)).toBe(460);
    expect(minutoEm(nos, 500)).toBe(470);
    expect(minutoEm(nos, 9999)).toBe(900);
    for (const m of [460, 475, 700, 900]) expect(minutoEm(nos, lugarDe(nos, m))).toBeCloseTo(m);
  });
  it('o texto da consulta vira receita, retorno e marca no corpo pelas regras do sistema', () => {
    expect(entende(TEXTO, [], ['Penicilina']).map((a) => `${a.tipo}:${a.texto}`)).toEqual(['corpo:Joelho, lado direito', 'receita:Losartana 50 mg', 'retorno:Em 30 dias']);
    expect(daFamilia(doTexto(COM_AMOXICILINA)!.nome)).toBe(true);
    expect(daFamilia('Losartana 50 mg')).toBe(false);
  });
  it('acha a conta de cada linha do extrato, e só escolhe quando é certo', () => {
    const l = leOfx(OFX);
    expect(l.map((x) => acha(x, CONTAS).jeito)).toEqual(['certo', 'certo', 'certo', 'duvida', 'sem']);
    expect(acha(l[1]!, CONTAS.map((x) => ({ ...x, paga: x.id === 'nair' }))).jeito).toBe('ja');
  });
});

describe('pergunte', () => {
  const d = { horarios: HORARIOS, minuto: 720, pago: null as string | null, confirmados: [] as string[] };
  it('soma o que está no caixa, com e sem a Nair', () => {
    expect(responde('Quanto entrou hoje?', d)?.frase).toMatch(/860/);
    expect(responde('quanto recebemos hoje', { ...d, pago: 'pix' })?.frase).toMatch(/1\.180/);
  });
  it('mudar a agenda de manhã muda o horário livre', () => {
    const antes = responde('Próximo horário livre da Marina', d)!;
    expect(antes.frase).toBe('13:00, com Dra. Marina.');
    expect(antes.linhas.map((l) => l.nome)).toEqual(['09:45 às 10:15', '10:45 às 11:15', '13:00 às 14:00', '14:45 às 15:15', '15:45 às 18:00']);
    const depois = responde('Próximo horário livre da Marina', { ...d, horarios: HORARIOS.map((x) => (x.id === 'nair' ? { ...x, prof: 'davi', de: 690 } : x)) })!;
    expect(depois.linhas[0]!.nome).toBe('09:45 às 11:15');
    expect(depois.sub).toContain('11:30, com Dr. Davi');
  });
  it('tira da lista quem confirmou, e não inventa o que não sabe', () => {
    expect(responde('Quem falta confirmar amanhã?', { ...d, confirmados: ['igor'] })?.frase).toBe('2 pessoas ainda não confirmaram amanhã.');
    expect(responde('Quanto entrou ontem?', d)).toBeNull();
    expect(responde('bom dia', d)).toBeNull();
  });
});
