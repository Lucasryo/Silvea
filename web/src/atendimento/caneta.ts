/** Por que a evolução não saiu com o certificado, e o que fazer. Ela já está encerrada: nada disto segura. */
const DIZ: Record<string, string> = {
  certificado_vencido: 'O seu certificado venceu. Abra o papel, imprima e assine. Ponha o novo em Minha conta.',
  certificado_travado: 'O PIN mudou e o certificado ficou trancado. Abra o papel, imprima e assine. Ponha o arquivo de novo em Minha conta.',
  nuvem_no_papel: 'Você escolheu assinar no papel nesta entrada. Abra o papel, imprima e assine.',
  papel_nao_saiu: 'O texto é comprido demais ou tem uma letra que o papel com certificado não desenha. Abra o papel, imprima e assine.',
};
export const porQueNaoAssinou = (aviso: string): string => DIZ[aviso] ?? 'O certificado não assinou desta vez. Abra o papel, imprima e assine.';
