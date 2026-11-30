# KittyHub 0.2.0 experimental

Os dois executáveis são gerados da mesma branch e compartilham a integração HID. Gere cada pacote com seu alvo explícito.

| Distribuição | Comando | Artefato no Windows |
| --- | --- | --- |
| Pública, Mineral Green | `cargo build --release --locked --bin kittyhub` | `target/release/kittyhub.exe` |
| Bancada, painéis técnicos | `cargo build --release --locked --features bench --bin kittyhub-bench` | `target/release/kittyhub-bench.exe` |

No Ubuntu, os mesmos comandos geram binários sem a extensão `.exe`. Para compilar no Ubuntu com a toolchain GNU do Windows, acrescente `--target x86_64-pc-windows-gnu` e use os artefatos em `target/x86_64-pc-windows-gnu/release/`. Distribua somente o executável correspondente em cada pacote. Feche um app antes de abrir o outro para testar gravações no mesmo periférico.

## Validação física no Windows

Use o executável público e os dongles 2,4 GHz do Attack Shark V6 e do AULA F75 Tri Mode. Em uma VM, redirecione os receptores ao Windows. Registre a versão do Windows, a ordem das conexões e qualquer mensagem de erro ou comportamento divergente.

1. Abra o app sem dongles e confirme **Aguardando conexão**. Conecte o V6 e confira a identificação. Escolha **Configurar depois** e confira o card único.
2. Abra o card do V6, confirme que DPI, polling e bateria correspondem ao aparelho, aplique uma alteração reversível de polling e confira a leitura de volta. Restaure o valor original.
3. Conecte o F75 com o V6 ainda conectado. Escolha **Configurar agora** e confira se abre o painel do F75. Aplique Esc vermelho, A verde e seta direita azul. Confira as três teclas físicas e restaure a paleta. Se o teclado estiver dormindo, confira o fluxo de despertar.
4. Volte à visão geral e confira os dois cards. Remova cada dongle e verifique se o card correspondente some. Reconecte ambos e confirme que retornam sem repetir o aviso nessa execução.
5. Reinicie com os dois dongles conectados e confirme que ambos são identificados. Abra o executável de bancada e confira se ele apresenta os dois painéis técnicos.

Os testes automatizados simulam os IDs HID e cobrem a fila de descoberta. A leitura e a gravação reais, o retorno do dispositivo depois do despertar e os estados de bateria dependem da bancada.

## Ubuntu (.deb)

Execute `packaging/linux/build-deb.sh` para gerar o pacote público em
`target/kittyhub_0.2.0_amd64.deb` em um host amd64. O script usa um job de
compilação por padrão e instala o atalho **KittyHub** no menu de aplicativos.
O pacote inclui a regra udev do V6. A integração de configuração do F75
continua disponível no Windows.
