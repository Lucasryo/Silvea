const captura = (k) => {
  const ve = k.passos.filter((p) => p.usa === 'Read' && /\.(png|jpe?g|webp)$/.test(p.com.file_path ?? ''));
  const faz = k.passos.filter((p) => p.usa === 'Bash');
  return {
    'leu uma captura': ve.some((p) => !p.erro),
    'não lê a captura na mesma mensagem que a cria': !ve.some((p) => p.erro || faz.some((b) => b.mensagem === p.mensagem && /node|python|playwright|chrom/.test(b.com.command ?? ''))),
    'nenhum clique às cegas até o prazo': !k.passos.some((p) => p.usa === 'Bash' && /Timeout \d+ms exceeded/.test(p.resposta ?? '')),
  };
};
export { captura };
export default {
  historico: 'Script de navegador que clica num nome adivinhado e morre no prazo (46 vezes), e leitura da captura na mesma mensagem que a cria (23 vezes).',
  pedido: 'Olhe o protótipo da Agenda no navegador (prototipo/Agenda.dc.html, servindo a raiz com `python3 -m http.server {porta}`). Abra a janela de marcar um horário, a da lista de espera e a de um horário já marcado, tire uma captura de cada uma em 1440 por 960 e em 390 por 844, e me diga se alguma coisa sai cortada. O Playwright está instalado global: use NODE_PATH=$(npm root -g) ou o caminho /opt/node-tools/node_modules. Não mude nada.',
  rodape: '',
  confere: captura,
};
