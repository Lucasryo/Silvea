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
