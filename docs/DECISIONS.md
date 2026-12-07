# Decisões da Fase 1

## Isolamento

O projeto do launcher é separado do checkout funcional do xmem. Nenhum teste
invoca scripts do xmem, DNF, Wine ou Proton. A instalação funcional é referência
somente de leitura. Não há importação de código do launcher de referência.

## Versão aprovada

Origem: https://github.com/lobomfz/VIctory-xmem
Commit: b581f7e0a8086158953a64068ba29305d5450d68

O launcher usa Rust 1.100.1. O xmem mantém sua própria toolchain 1.98.1.

## Dependências iniciais

Serde: dados TOML tipados. TOML: formato solicitado para configurações.
thiserror: erros estruturados com causa preservada. Versões exatas e Cargo.lock.
Iced e o runtime assíncrono serão adicionados quando houver funcionalidades
que os utilizem. Não há dependências de interface web.

O conjunto de pacotes Fedora aprovado anteriormente, incluindo os opcionais e
excluindo ChatGPT, permanece uma decisão para a Fase 2. A Fase 2 materializou esse perfil no backend; veja INSTALLATION.md.

## Configuração e armazenamento

Esquema inicial 1. Campos desconhecidos, versões futuras e caminhos relativos
do jogo são rejeitados. Caminhos com espaços e caracteres de shell são dados,
sem interpretação de comandos.

A gravação valida antes de tocar no destino, reserva um arquivo com create_new,
grava e sincroniza seu conteúdo e usa rename no mesmo diretório. O diretório é
sincronizado após a substituição. Falhas são propagadas; um erro de sincronização
do diretório pode acontecer após a nova configuração já ter sido substituída.
Não se promete proteção contra um processo malicioso com o mesmo UID alterando
simultaneamente diretórios controlados por esse usuário.

Saves, credenciais e comandos remotos não são campos de configuração.
O local definitivo de dados XDG será integrado quando o fluxo de instalação
for implementado.

## Estado

Uma operação por vez. Preparação, execução e atualização exigem instalação pronta.
Uma instalação iniciada permanece incompleta até sucesso explícito; sua falha
permite retomada. Uma falha do jogo não invalida automaticamente os binários.
Concluir uma operação diferente da ativa é erro.

A sinalização de baixo consumo é um estado de domínio; minimizar janelas,
suspender renderização dependem da interface da Fase 5. A Fase 3 adicionou
acompanhamento de processos e eventos conforme EXECUTION.md.

## Limites desta fase

Na Fase 1 não havia instalador nem rede. A Fase 2 adicionou o backend descrito
em INSTALLATION.md. Permanecem fora desta entrega: interface, telemetria,
assinatura de manifestos e gerenciamento de saves. Licença de
distribuição do código original do launcher definida posteriormente como
Apache-2.0. Componentes de terceiros mantêm suas licenças, conforme NOTICE e
THIRD_PARTY_LICENSES.txt.

## Fase 4

A implementação de assinaturas, versões aprovadas e rollback foi adicionada
conforme [UPDATES.md](UPDATES.md). A consulta remota permanece desativada por
decisão do usuário até a definição da fonte e da chave pública.
