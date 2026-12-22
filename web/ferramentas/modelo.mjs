// Divide o modelo do corpo (BodyParts3D, CC BY-SA 2.1 JP) em quatro arquivos: a tela baixa a pele primeiro
// e o resto só quando alguém abre. O original continua em ferramentas/modelo, na raiz.
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { inflateRawSync } from 'node:zlib';

const de = fileURLToPath(new URL('../../ferramentas/modelo/corpo.bin', import.meta.url));
const para = fileURLToPath(new URL('../src/corpo/modelo/', import.meta.url));
const GRUPOS = {
  pele: ['pele'],
  ossos: ['ossos'],
  vasos: ['arterias', 'veias'],
  orgaos: null, // todo o resto
};

if (!existsSync(de)) {
  console.error(`Falta ${de}. A montagem das telas precisa da pasta ferramentas/modelo da raiz do repositório.`);
  process.exit(1);
}
const pronto = Object.keys(GRUPOS).every(
  (g) => existsSync(`${para}${g}.bin`) && statSync(`${para}${g}.bin`).mtimeMs > statSync(de).mtimeMs,
);
if (!pronto) {
  const b = inflateRawSync(readFileSync(de));
  const n = b[0] | (b[1] << 8) | (b[2] << 16);
  let p = 4 + n;
  const pecas = JSON.parse(b.subarray(4, 4 + n).toString('utf8')).map((c) => {
    const tam = c[1] * 7 + c[2] * 9;
    const dados = b.subarray(p, p + tam);
    p += tam;
    return { cab: c.slice(0, 5), dados };
  });
  const nomeados = Object.values(GRUPOS).flat().filter(Boolean);
  mkdirSync(para, { recursive: true });
  for (const [nome, quais] of Object.entries(GRUPOS)) {
    const usa = pecas.filter((x) => (quais ? quais.includes(x.cab[0]) : !nomeados.includes(x.cab[0])));
    const cab = Buffer.from(JSON.stringify(usa.map((x) => x.cab)));
    const tam = Buffer.alloc(4);
    tam.writeUInt32LE(cab.length);
    writeFileSync(`${para}${nome}.bin`, Buffer.concat([tam, cab, ...usa.map((x) => x.dados)]));
  }
}
