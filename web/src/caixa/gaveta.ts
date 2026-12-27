/** O dinheiro que passou pela gaveta hoje, em centavos. As saídas vêm somadas: quem conta não precisa saber de quê. */
export interface Passou {
  seu: number;
  de_outros: number;
  devolvido: number;
  pago: number;
}

/** De onde vem o que deve haver na gaveta. Quando só esta pessoa mexeu nela, o total já diz tudo. */
export function deOnde(p: Passou): [string, number][] {
  if (!p.de_outros && !p.devolvido && !p.pago) return [];
  const partes: [string, number][] = [
    ['Você recebeu', p.seu],
    ['Outras pessoas receberam', p.de_outros],
    ['Devolvido a quem pagou', -p.devolvido],
    ['Pago em dinheiro', -p.pago],
  ];
  return partes.filter(([, valor]) => valor !== 0);
}
