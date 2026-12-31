/** A profissão que a pessoa já escolheu: a da página em que está, ou a que veio no link de uma página para a outra. */
export const escolhida = (daPagina: string | undefined, busca: string): string | undefined => daPagina || /[?&]area=([a-z_]+)(?:&|$)/.exec(busca)?.[1];
