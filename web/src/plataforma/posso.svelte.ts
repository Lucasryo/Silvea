import { pode, type Area, type Papel } from './papel';

/** O papel de quem entrou no painel. O servidor recusa o que não pode; aqui, o botão nem aparece. */
let papel = $state<Papel>('leitura');
export const soude = (p: Papel): void => void (papel = p);
export const posso = (...areas: Area[]): boolean => areas.some((a) => pode({ papel }, a));
