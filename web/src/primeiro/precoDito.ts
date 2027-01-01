import { avisos } from '../nucleo/avisos.svelte';
import { naAba } from '../nucleo/caixa';
import { leReais } from '../nucleo/dinheiro';
import type { Catalogo } from '../salas/catalogo.svelte';
import { mudaPreco } from '../salas/guarda';
import { PRECO } from './espera';

/**
 * O preço da consulta dito enquanto o pagamento se confirmava já vale: o passo dos preços aparece pronto, com o valor à
 * vista. O que não se lê ou não se guarda continua na aba, e o passo o mostra no campo.
 */
export async function guardaDito(c: Catalogo): Promise<void> {
  const valor = leReais(naAba.le(PRECO) ?? '');
  const t = c.em('tipos').find((x) => x.preco === null);
  if (valor === null || !t) return;
  if ((await avisos.quieto(() => mudaPreco(c, t, valor))).r) naAba.tira(PRECO);
}
