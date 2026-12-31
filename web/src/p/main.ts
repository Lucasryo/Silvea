import '../app.css';
import './p.css';
import { gotaNoToque } from '../pecas/toque';
import { mount } from 'svelte';
import { cuidaDasPecas } from '../nucleo/pecaVelha';
import { daSala, pega } from './porta';
import P from './P.svelte';

cuidaDasPecas('/p/');
// Antes de qualquer pedido: o segredo sai da barra de endereço e do histórico.
const porta = daSala();
const tem = !porta && pega();
addEventListener('hashchange', () => location.hash && location.reload());
mount(P, { target: document.getElementById('app')!, props: { tem, porta } });
gotaNoToque();
