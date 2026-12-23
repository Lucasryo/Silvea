# O aplicativo do Android

Para quem atende. Mora em `aplicativo/android`, em Kotlin com Jetpack Compose. O paciente continua no link do celular e a recepção continua no computador: ninguém mais precisa instalar.

## A divisão
| Nativo, porque o celular faz melhor | A tela de sempre, por dentro |
|---|---|
| O dia de quem atende, com Atender em cada pessoa | Consulta, ficha, documentos, agenda, todo o resto |
| Abrir com a digital, o rosto ou a senha do celular | Entrar com senha e segundo fator, PIN para assinar |
| Papel: ver, imprimir, enviar, guardar | Tudo que gera o papel |
| Ditado com a voz do Android | A evolução, que escreve o que foi ditado |
| Câmera e arquivo do aparelho | O lugar onde a foto entra |

A conta é uma só: entrar na tela abre o dia nativo, sair dela fecha os dois. Tela nova do produto não precisa de aplicativo novo.

O dia nativo aparece por cima quando a pessoa atende, está em Hoje, sem janela aberta e sem a trava da clínica. "Ver tudo de hoje" mostra a tela inteira. Em tablet deitado (900 de largura para cima) a tela de sempre já mostra o dia, e o nativo não entra.

## Segurança
- A pessoa digita só o nome da clínica. O domínio vem dentro do aplicativo (`-Psilvea.dominio=`), e sem ele a versão de loja não monta: é para lá que a senha vai.
- Por dentro só navega o endereço da própria clínica. O resto abre no navegador do aparelho, e só com o toque de uma pessoa. A ponte também só responde a esse endereço.
- No celular ficam o nome da clínica, a escolha da digital e o cookie da sessão. Paciente nenhum: o dia mora na memória, e o papel fica numa pasta que é apagada ao abrir e ao sair.
- Nada vai para a cópia do Google. Na lista de aplicativos abertos a Silvea aparece sem conteúdo.
- A digital pede de novo depois de um minuto fora. Ela não substitui a senha nem o PIN: é mais uma porta. A trava da clínica por tempo parado continua valendo.

## A ponte
`web/src/nucleo/noapp.ts` de um lado, `dentro/Ponte.kt` e `dentro/Janela.kt` do outro. Mensagens em JSON, com o nome em `t`. Mensagem que o outro lado não conhece é ignorada, porque a tela muda sem o aplicativo mudar.

| Da tela | Para quê |
|---|---|
| `onde {caminho, aberto, travada}` | Decide se o dia aparece |
| `menu {abas, mais, busca}` | A barra de baixo, igual à da profissão |
| `mudou` | A agenda mudou ao vivo: o dia pergunta de novo |
| `arquivo {nome, tipo, dados}` | Papel ou planilha para mostrar, imprimir, enviar ou guardar |
| `temVoz`, `ouve {aqui}`, `cala` | Ditado |
| `trava`, `outraClinica` | Escolher a digital, trocar de clínica |

| Do aplicativo | Para quê |
|---|---|
| `vai {caminho}` | Abre um lugar da Silvea |
| `abre {q}` | `mais`, `busca`, `criar` ou `perfil` |
| `volta` | O voltar do aparelho fecha a janela de cima |
| `mexeu` | Quem mexe no dia nativo não deixa a trava contar |
| `voz {aqui}`, `fala {q, texto}` | O português está no aparelho, e o que foi ouvido |

## Montar e testar
Precisa de Java 21 e do SDK do Android 37 (`ANDROID_HOME`).

```bash
cd aplicativo/android && ./gradlew :app:assembleDebug
```
Monta a versão de teste, que fala com o servidor de exemplo da máquina. Com o celular no cabo: `adb reverse tcp:8081 tcp:8081`, instale o APK e digite `lumiar`.

```bash
cd aplicativo/android && ./gradlew :app:lintDebug :app:testDebugUnitTest
```
Confere e testa. As telas nativas saem desenhadas em `app/build/imagens`. `TemaTeste` acusa cor diferente da de `web/src/app.css`.

No GitHub, `android.yml` faz isso, monta a versão de loja e percorre o caminho inteiro num celular simulado (`.github/celular.sh`), do nome da clínica até sair. As imagens de cada passo ficam no resultado.

Commit com `[galeria]` na mensagem fotografa também as clínicas de cada profissão, pessoa por pessoa, os pop-outs e o que é do próprio aparelho. O roteiro é `galeria.json`, ao lado dos testes, e as clínicas de exemplo são postas num fuso em que agora são 10h (`.github/exemplos.sh`). Pop-out que abre fora da tela reprova a prova.

O celular simulado desenha com `swangle_indirect`: o outro modo sem placa de vídeo cai quando a consulta mostra a peça em 3D. Os testes olham a tela só por fora, com UiAutomator, porque metade dela é página.

A janela de dentro precisa dizer o próprio tamanho (`MATCH_PARENT`, em `Janela.kt`). Sem isso o Android conta a altura da tela como zero para a página, e os pop-outs somem.

Desenho em SVG que cresce não começa em `scaleY(0)`: no navegador do Android, com as animações desligadas, ele não volta a aparecer. Comece em `0.01`. Desenho grande que aparece depois da página pede `will-change: transform`: sem camada própria, o motor `swangle_indirect` repete atrás dele um pedaço de outra parte da tela, nos Androids 15 e 16. Com `swiftshader_indirect` o mesmo código sai certo, então o defeito é do motor, não do gráfico. O teste não acusa isso, só a foto. Desenho que depende da largura espera a medida. Para fotografar com o movimento ligado, `ANIMA=1` no `celular.sh`.

## O que falta
- **Aviso com o aplicativo fechado** ("Nair chegou"): precisa de uma conta do Firebase, do Google. O aviso vai sem nome de paciente se a clínica preferir.
- **Entrar com a digital sem senha** depois que a sessão vence: hoje a digital abre o aplicativo, e a senha volta a cada sessão nova.
- **Loja:** servidor e domínio no ar, conta de desenvolvedor no CNPJ, a chave de assinatura (nunca neste repositório) e o nome definitivo do pacote: `app.silvea` não muda mais depois da primeira publicação.
- **Aparelho de verdade:** digital, câmera, ditado e impressora só foram conferidos até onde o celular simulado alcança.

A fonte é a Inter, a mesma da tela, com a licença em `web/src/fontes/LICENCA-INTER.txt`.
