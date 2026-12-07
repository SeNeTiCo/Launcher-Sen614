# Fase 5 — interface Iced

O binário sem argumentos abre a interface nativa. Os comandos de terminal
anteriores continuam disponíveis. Execute:

```bash
"$HOME/Área de trabalho/laucher-xmen/target/release/victory-xmem-launcher"
```

A interface usa Iced 0.14.0, Wayland/X11 e tiny-skia (renderização por software).
O objetivo é evitar uso do Vulkan do jogo pelo launcher; não há benchmark de
consumo nem promessa de desempenho. Os 248 pacotes adicionais do Cargo.lock
incluem dependências transitivas e plataformas não compiladas neste Fedora.
Não são pacotes RPM instalados no sistema.

A raiz padrão é XDG_DATA_HOME/victory-xmem-launcher, com fallback para
~/.local/share/victory-xmem-launcher. Ela é independente da instalação funcional.
A seleção usa o diálogo nativo kdialog do KDE ou um caminho digitado.
Instalar, preparar, jogar, consultar/realizar atualização, rollback e carregar
logs usam os backends das fases anteriores. Nenhuma instalação ocorre ao abrir.
A consulta remota permanece desativada até definir URL e chave pela configuração
já disponível no terminal; a interface exibe o erro correspondente.

O usuário autoriza pacotes ausentes pela opção na janela; Polkit realiza a
confirmação administrativa. O programa permanece como usuário comum.
kdialog e xdg-utils foram acrescentados à verificação de dependências do Fedora.

Os trabalhos demorados rodam em threads e uma fila limitada a 128 eventos.
A interface conserva até 200 linhas com até 1000 caracteres. A leitura manual
de logs lê apenas os últimos 12000 bytes de cada arquivo conhecido. Progresso
numérico usa as contagens reais emitidas pelo backend; só há barra quando existe
total conhecido. Instalações e atualizações mostram etapas, sem porcentagens fictícias.

Ao iniciar o processo de jogo, a janela solicita minimização; ao terminar,
solicita restauração. O compositor do desktop decide como atender ao pedido.
Durante o jogo, não há consulta de atualização, leitura periódica de logs,
notificações de apoio ou streaming visual da saída. O supervisor mantém o log
em disco. A interface verifica eventos a cada segundo durante operações;
em repouso, o único temporizador é de um minuto para o tempo de uso.
Não há animações próprias. Encerrar sessão chama o cancelamento do backend.
Fechar a janela durante uma operação é bloqueado para evitar abandoná-la;
instalação/atualização ainda não têm botão de cancelamento seguro.

O repositório de apoio é configurável nas preferências, restrito a
https://github.com/dono/repositorio. Ele é independente do upstream xmem.
Abrir o navegador não registra uma estrela. Os lembretes só aparecem após
60 minutos contabilizados com o aplicativo aberto e quando não há operação
ativa. O tempo parcial é salvo em TOML a cada minuto em repouso e ao fechar,
quando há raiz gerenciada válida. Uma interrupção forçada pode perder tempo
não persistido. Durante o jogo, ele só é contabilizado ao terminar.
Já dei uma estrela e Não lembrar novamente persistem a escolha e encerram
os lembretes. Não há login, credenciais, coleta de dados ou serviço permanente.

Arquivos criados: src/ui.rs, src/ui/view.rs, src/ui/worker.rs e este relatório.
Modificados: Cargo.toml/Cargo.lock, src/main.rs, src/lib.rs,
src/models/config.rs, src/services/dnf.rs e README.md. O TOML antigo permanece
compatível via valores padrão. A configuração inválida existente não é
substituída silenciosamente pela gravação das preferências.

A validação de gameplay, instalação completa, minimização com Wine em execução,
comparação de FPS e testes de falhas em Fedora limpo continuam na Fase 6.
Não foi iniciado jogo nem setup do xmem durante esta implementação.
A confirmação visual de aparência e navegação não substitui esses testes.

Referência de APIs Iced: https://docs.rs/iced/0.14.0/iced/

Validação desta fase: 43 testes locais passaram; cargo check, Clippy com
-D warnings e formatação passaram. Dois testes de rede permaneceram ignorados
por padrão; seu código não foi alterado nesta fase. A janela foi aberta no
Fedora/Wayland e sua aparência conferida por captura, sem iniciar jogo ou setup.

A compilação otimizada foi gerada com sucesso. O diagnóstico com os requisitos
da interface não encontrou pacotes ausentes; nenhum RPM foi instalado.
