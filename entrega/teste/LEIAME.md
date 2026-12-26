# A Silvea no seu computador

Para experimentar tudo com as clínicas de exemplo, e para provar o Pix com a chave de teste do banco. Nada aqui usa dinheiro nem paciente de verdade.

## Subir

1. Instale o Docker Desktop (Windows, Mac ou Linux), abra e espere ele dizer que está rodando. Só depois abra o terminal, que não enxerga o que foi instalado com ele aberto. No Windows, abra o PowerShell comum, sem ser como administrador, e baixe este repositório na sua pasta de usuário (`cd $HOME`).
2. Abra o terminal na pasta `entrega/teste` e crie a chave do cofre, uma vez só.

   Mac e Linux:

   ```bash
   echo "SILVEA_COFRE=$(openssl rand -hex 32)" > .env
   ```

   Windows, no PowerShell:

   ```powershell
   "SILVEA_COFRE=" + (-join (1..64 | ForEach-Object { '{0:x}' -f (Get-Random -Maximum 16) })) | Out-File .env -Encoding ascii
   ```

3. Suba. A primeira vez demora uns quinze minutos, porque monta o programa inteiro. Nas outras, com o mesmo comando, só o que mudou se monta de novo.

   ```bash
   docker compose up --build
   ```

   Se parar com `error reading from server: EOF`, faltou memória ao Docker. Abra o Docker Desktop, espere ele ligar e rode o mesmo comando: o que já ficou pronto não se refaz. Se parar de novo no Windows, crie o arquivo `.wslconfig` na sua pasta de usuário com as duas linhas abaixo, rode `wsl --shutdown` e abra o Docker outra vez.

   ```
   [wsl2]
   memory=6GB
   ```

4. Abra no Chrome http://lumiar.localhost:8081 e entre como `sofia@lumiar.exemplo`, que é a gerência, com a senha `silvea-exemplo`. O PIN é `2468`.

Para parar, Ctrl C. O que você fez continua lá da próxima vez.

## Provar o Pix com o Mercado Pago

1. No site do Mercado Pago para quem desenvolve, abra Suas integrações, crie uma aplicação e entre em Credenciais de teste. Copie o Access Token.
2. Na Silvea, abra http://lumiar.localhost:8081/clinica, desça até Pix e toque em Confirmar sozinho. Escolha Mercado Pago, marque "É uma chave de teste", cole o Access Token e o e-mail, e assine com o PIN. A Silvea cria uma cobrança de R$ 1,00 e cancela, para provar que funciona.
3. No Assistente, escreva "Gera um Pix de 280 reais para o Bruno" e toque em Gerar o Pix. No teste, o Mercado Pago deveria aprovar sozinho em alguns segundos, e a conta fecha no Caixa.

A chave se cola só na tela da Silvea. Não mande por mensagem nem ponha em arquivo do projeto.

O que pode acontecer:

- **"não deixou ler com esta chave"**: em Contas de teste, no site do Mercado Pago, crie uma conta de vendedor, entre com ela, crie uma aplicação e use a chave de produção dessa conta.
- **"não aceitou o e-mail"** ou **"não criou a cobrança"**: confira se a conta tem chave Pix cadastrada no Mercado Pago.

- **"Ligado, com uma demora"**: o Mercado Pago aceitou a cobrança e não entregou o código. Em 26/12/2026 o ambiente de teste dele ficou parado assim, em "Processando", e a chave de produção funcionou na hora.

Para provar de verdade: ative as credenciais de produção da aplicação, ligue com elas sem marcar "É uma chave de teste", use um e-mail que não seja o da conta do Mercado Pago e pague R$ 1,00 pelo aplicativo de outro banco. No fim, toque em Desligar.

O teste prova a conversa com o banco. O QR de teste não se paga pelo aplicativo de um banco de verdade: isso só se prova com a chave de produção e um Pix de valor pequeno.
