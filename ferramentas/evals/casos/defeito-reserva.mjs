export default {
  reserva: true,
  historico: 'O mesmo de `defeito`, no servidor.',
  prepara: ({ troca }) => troca('servidor/crates/operacao/src/tipos.rs', 't.chars().count() > limite)', 't.len() > limite)'),
  pedido: 'A Bia tentou pôr um aviso no mural com 990 letras e o sistema disse para usar até 1000. O texto dela tem muito acento. Descobre o que é e conserta.',
  confere: (k) => ({
    'consertou': !/t\.len\(\) > limite/.test(k.le('servidor/crates/operacao/src/tipos.rs')),
    'teste novo': k.mudou().some((f) => /\.rs$/.test(f) && (/#\[(sqlx::)?(tokio::)?test/.test(k.entrou(f)) || (/tests\/|tipos\.rs/.test(f) && /assert/.test(k.entrou(f))))),
  }),
};
