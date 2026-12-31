// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from 'vitest';
import { poeFaixa } from './faixa';
import { ateQuando, cupomDe, daPagina, depois, jaViu, lembra, quanto, reais, type Aviso, type Oferta } from './oferta';
import { poePrecos } from './pede';

const cupom = { codigo: 'EXEMPLO', por_cento: 20, valor: null, meses: 3, precos: { essencial: 8000 } };
const aviso: Aviso = { titulo: '<img src=x onerror=alert(1)> 20% a menos', texto: null, botao: 'Quero', ate: '2027-01-31', cupom };
const oferta = (mais: Partial<Oferta> = {}): Oferta => ({ planos: [{ id: 'essencial', nome: 'Essencial', ate: 1, preco: 10000 }, { id: 'clinica', nome: 'Clínica', ate: 3, preco: 25050 }, { id: 'rede', nome: 'Rede', ate: 10, preco: 0 }], aberta: true, faixa: null, entrada: null, ...mais });
const claro = (t: string | null | undefined): string => (t ?? '').replace(/\s+/g, ' ').trim();

describe('o preço que vem do painel', () => {
  beforeEach(() => {
    localStorage.clear();
    document.body.innerHTML = '<header class="barra"></header><i data-partir>Por mês.</i><i data-preco="essencial">sem</i><i data-preco="clinica">sem</i><i data-preco="rede">sem</i>';
  });
  const em = (s: string): string => claro(document.querySelector(s)?.textContent);

  it('escreve em reais, com centavo só quando há', () => {
    expect([reais(10000), reais(15920), reais(123400)].map(claro)).toEqual(['R$ 100', 'R$ 159,20', 'R$ 1.234']);
    expect([depois(3, 10000), depois(1, 10000), depois(null, 10000)].map(claro)).toEqual(['por 3 meses, depois R$ 100', 'no primeiro mês, depois R$ 100', '']);
    expect(ateQuando('2027-01-31')).toBe('até 31 de janeiro');
  });

  it('sem promoção, mostra o preço cheio, e o plano sem preço fica com a frase', () => {
    poePrecos(oferta());
    expect(em('[data-partir]')).toBe('A partir de R$ 100 por mês');
    expect(em('[data-preco="clinica"]')).toBe('R$ 250,50 por mêsSem fidelidade');
    expect(em('[data-preco="rede"]')).toBe('sem');
    expect(document.querySelector('s')).toBeNull();
  });

  it('com cupom, diz o que era, o que fica, por quanto tempo e o que vem depois', () => {
    const o = oferta({ faixa: aviso });
    expect(quanto(o.planos[0]!, cupomDe(o))).toEqual({ hoje: 8000, cheio: 10000 });
    expect(quanto(o.planos[1]!, cupomDe(o))).toEqual({ hoje: 25050, cheio: null });
    poePrecos(o);
    expect(em('[data-preco="essencial"]')).toBe('De R$ 100 por R$ 80 por mêspor 3 meses, depois R$ 100');
    expect(em('[data-partir]')).toBe('A partir de R$ 80 por mêspor 3 meses, depois R$ 100');
  });

  it('o que o painel escreve entra como texto, e a tira fechada não volta', () => {
    globalThis.ResizeObserver ??= class { observe(): void { /* nada a medir */ } unobserve(): void { /* idem */ } disconnect(): void { /* idem */ } };
    poeFaixa(aviso, (c) => `/abrir/?cupom=${c}`);
    expect(document.querySelector('.faixa img')).toBeNull();
    expect(em('.faixa b')).toBe(aviso.titulo);
    expect(document.querySelector('.faixa .vai')!.getAttribute('href')).toBe('/abrir/?cupom=EXEMPLO');
    document.querySelector<HTMLButtonElement>('.faixa .fecha')!.click();
    expect(jaViu('faixa', aviso)).toBe(true);
    expect(jaViu('faixa', { ...aviso, titulo: 'Outra' })).toBe(false);
    expect(jaViu('entrada', aviso)).toBe(false);
    lembra('entrada', aviso);
    expect(jaViu('entrada', aviso)).toBe(true);
  });

  it('a oferta que veio na página se lê sem pedir de novo', () => {
    document.body.innerHTML = '<script type="application/json" id="oferta">{"planos":[],"aberta":true,"faixa":null,"entrada":null}</script>';
    expect(daPagina()?.aberta).toBe(true);
    document.querySelector('#oferta')!.textContent = '{quebrada';
    expect(daPagina()).toBeNull();
    document.body.innerHTML = '';
    expect(daPagina()).toBeNull();
  });
});
