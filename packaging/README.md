# KittyHub 0.2.1 experimental

Os dois executáveis são gerados da mesma branch e compartilham a integração HID. Gere cada pacote com seu alvo explícito.

| Distribuição | Comando | Artefato no Windows |
| --- | --- | --- |
| Pública, Mineral Green | `cargo build --release --locked --bin kittyhub` | `target/release/kittyhub.exe` |
| Bancada, painéis técnicos | `cargo build --release --locked --features bench --bin kittyhub-bench` | `target/release/kittyhub-bench.exe` |

No Ubuntu, os mesmos comandos geram binários sem a extensão `.exe`. Para compilar no Ubuntu com a toolchain GNU do Windows, acrescente `--target x86_64-pc-windows-gnu` e use os artefatos em `target/x86_64-pc-windows-gnu/release/`. Distribua somente o executável correspondente em cada pacote. Feche um app antes de abrir o outro para testar gravações no mesmo periférico.

## Validação física no Windows

Use o executável público e os dongles 2,4 GHz do Attack Shark V6 e do AULA F75 Tri Mode. Em uma VM, redirecione os receptores ao Windows. Registre a versão do Windows, a ordem das conexões e qualquer mensagem de erro ou comportamento divergente.

1. Abra o app sem dongles e confirme **Aguardando conexão**. Conecte o V6 e confira a identificação. Confira que o card aparece diretamente na tela inicial.
2. Abra o card do V6, confirme que DPI, polling e bateria correspondem ao aparelho, aplique uma alteração reversível de polling e confira a leitura de volta. Restaure o valor original.
3. Conecte o F75 com o V6 ainda conectado. Abra o card e confira o painel do F75. Aplique Esc vermelho, A verde e seta direita azul. Confira as três teclas físicas e restaure a paleta. Se o teclado estiver dormindo, confira o fluxo de despertar.
4. Volte à visão geral e confira os dois cards. Remova cada dongle e verifique se o card correspondente some. Reconecte ambos e confirme que voltam diretamente à visão geral.
5. Conecte o G304 e confira os três cards. Abra o painel do G304, alterne o modo da memória integrada e confirme a leitura após aplicar um ajuste reversível. Em modo integrado, confira a persistência após desligar e ligar.

Os testes automatizados simulam os IDs HID e cobrem a fila de descoberta. A leitura e a gravação reais, o retorno do dispositivo depois do despertar e os estados de bateria dependem da bancada.

## Ubuntu (.deb)

Execute `packaging/linux/build-deb.sh` para gerar o pacote público em
`target/kittyhub_0.2.1_amd64.deb` em um host amd64. O script usa um job de
compilação por padrão e instala o atalho **KittyHub** no menu de aplicativos.
O pacote inclui as regras de acesso às coleções HID usadas pelo KittyHub.

## Bancada no Ubuntu

Compile com `cargo build -j 1 --locked --features bench --bin kittyhub-bench`
e execute `target/debug/kittyhub-bench`. O build usa um job. Para rodar sem o
pacote instalado, instale a regra `packaging/linux/70-kittyhub-v6.rules` em
`/etc/udev/rules.d/`, recarregue as regras com `sudo udevadm control --reload-rules`
e reconecte os receptores.

A bancada faz uma sondagem ao abrir. Depois, clique em **Sondar novamente** para atualizar a lista
depois de conectar, desconectar ou acordar um periférico. O V6 precisa retornar o perfil e o F75 precisa emitir
um sinal de despertar ou um relatório de bateria pelo dongle de 2,4 GHz. Para o G304, a bancada confirma
a identidade pelo HID++ antes de mostrar DPI, bateria, firmware e taxa de relatório.
No G304, **Aplicar** confirma os ajustes por leitura. Com a memória integrada
desligada, DPI e polling são aplicados à sessão. Com ela ligada, o polling e os estágios de DPI editados são
salvos no Slot 1. A bancada preserva os demais campos, faz uma cópia do perfil
anterior na pasta temporária do sistema e verifica o setor gravado.
