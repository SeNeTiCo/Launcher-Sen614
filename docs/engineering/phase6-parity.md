# Fase 6 — Checklist de paridade funcional v1 → Fusion

Data: 2026-12-24

Legenda: **OK** = verificado por teste automatizado ou smoke local;
**PENDENTE** = implementado, mas exige teste manual real; **N/A** = não se
aplica ou foi deliberadamente delegado ao menu do port.

## Infraestrutura e distribuição

| Item | Xmem | larp-xmem | Observação |
|---|---|---|---|
| Adoção da instalação v1 no lugar | OK | OK | Detectada a raiz v1; status/dry-run reais executados |
| Instalação nova gerenciada | OK (testes/contrato) / PENDENTE (real) | OK (testes/contrato) / PENDENTE (real) | ZIP, Proton, Git, Rust e setup.sh cobertos por validação/contrato |
| Verificação de hashes fixos | OK | OK | GE-Proton SHA-512, ZIP/exe SHA-256, artefatos FSR/DLL |
| Atualização | BLOQUEADA (port abandonado) | BLOQUEADA (port abandonado) | Upstream caiu há semanas; botões substituídos por cadeado com tooltip “Abandonado” e funções de update retornam erro |
| Rollback preservando saves/config | OK (estado/testes) / PENDENTE (manual) | OK (estado/testes) / PENDENTE (manual) | Troca atômica de versão; não apaga dados |
| Backups de configuração do port | OK (config Fusion separada) | OK (backup do config.toml) | v1 preservado; saves do larp têm cópia antes de update |
| Saves separados por port | OK | OK | Formatos diferentes; não são compartilhados |
| Pasta do jogo global | OK | OK | Configurada em Configurações; migrada do v1/Xmem |
| Caminhos externos (ex.: `/run/media`) | OK (validação via host) | OK (validação via host) | Sem ampliar permissões Flatpak |
| Perfil do console Series X/S | OK (golden) / PENDENTE (jogo real) | OK (golden) / PENDENTE (jogo real) | Xmem via `CONSOLE=`; larp via `--console series-s` |
| Perfis gráficos avançados / presets / FSR / frame gen | N/A | N/A | Delegado aos menus dos ports; valores antigos preservados |
| Resolução e qualidade gráfica | N/A | N/A | Não exposto no Fusion; controlado pelo port |
| MangoHud | OK (lógica de ambiente) / PENDENTE (real) | N/A | v1 só aplicava no Xmem |
| Sessão / systemd / escopos ativos | OK (checagem de escopos/contrato) | OK (checagem de escopos/contrato) | Bloqueia operações concorrentes |
| Logs e diagnóstico | OK | OK | Logs privados em `~/.local/share/sen614-fusion/logs/` |
| Migração de config v1 | OK | OK | Importação somente leitura; config Fusion separada |
| Instalação manual do port | N/A | OK (testes) | Disponível em “Opções avançadas” |
| Piloto v1 (`larpcity-rc4-piloto`) | N/A | OK (lógica) | Detectado apenas se presente |

## Contrato de execução

| Verificação | Resultado |
|---|---|
| argv, cwd e ambiente do Xmem comparados com v1 | OK — testes golden + dry-run real |
| argv, cwd, script e ambiente do larp-xmem comparados com v1 | OK — testes golden + dry-run real |
| Wrapper Flatpak preservando ambiente/cwd | OK — testes do core |
| Script `larpcity-launch.sh` com bwrap/binds/DLLs/Wine | OK — cópia fiel + extensão opcional de console |
| Jogo montado somente leitura e `setpriv` | OK — testes de contrato |
| Mapas de estado/versão compatíveis com v1 | OK — `version-state.toml` e `versions.toml` |

## Pendências manuais para fechar a Fase 6

1. Abrir o jogo real pelo Fusion (Xmem e larp-xmem) e confirmar visual,
   áudio, controles e saves.
2. Coletar o benchmark numérico v1 × Fusion definido em
   `phase6-benchmark.md`.
3. Validar instalação/execução em pelo menos uma distro de cada família
   além do Fedora (ver `phase6-distro-matrix.md`) ou registrar aceite de risco.
