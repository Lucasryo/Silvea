import '../app.css';
import { mount } from 'svelte';
import Tv from './Tv.svelte';

mount(Tv, { target: document.getElementById('app')! });
