import { diz } from './noapp';

/** O papel ou o arquivo vai inteiro para o aplicativo, que mostra, imprime, envia ou guarda. */
export function entrega(blob: Blob, nome: string): void {
  const r = new FileReader();
  r.onload = () => diz({ t: 'arquivo', nome, tipo: blob.type, dados: (r.result as string).split(',')[1] ?? '' });
  r.readAsDataURL(blob);
}
