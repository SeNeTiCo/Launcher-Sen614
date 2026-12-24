# Fase 0 — Baseline do Sen614 v2 e proteção contra regressão

Data: 2026-12-24
Branch de trabalho: `feat/hermes-fusion`

## 1. Pontos de retorno no Git

| Referência | Commit | Conteúdo |
|---|---|---|
| tag `legacy-v1` | `4c495cc4d7229d5ada66e4469075812bbb8e0f53` | Sen614 v1 / v0.5.0 “Fusion” (Xmem + LarpCity, Fedora) |
| tag `v2-baseline` | `38d696fa98e6c62d8a90fca99c3d9c54d43e0076` | Sen614 v2 (PengVIn + Flatpak multi-distro), antes de qualquer refatoração desta evolução |
| branch `feat/hermes-fusion` | parte de `v2-baseline` | Commits desta evolução |

O código v1 permanece inteiramente recuperável pela tag `legacy-v1`.
O módulo local `src/ui/devtools/` continua ignorado pelo Git e não entrou em
nenhum commit.

## 2. Ambiente do baseline

- Host de desenvolvimento: Fedora 45 x86_64, 31999 MiB de RAM, GPU AMD.
- Toolchain: Rust/Cargo 1.100.1 (`rust-toolchain.toml`).
- Build limpo de referência em `target/release/`.

## 3. Verificações automatizadas do v2-baseline

| Verificação | Resultado |
|---|---|
| `cargo test --locked` | **31 passed, 0 failed, 1 ignored** (teste de rede `tests/network.rs`) |
| `cargo clippy --locked --all-targets -- -D warnings` | limpo |
| `cargo build --release --locked` | sucesso |
| `CARGO_TARGET_DIR=target/devtools-build cargo build --release --locked --features devtools` | sucesso |
| `victory-xmem-launcher --version` | `Sen614 0.5.0` |
| `victory-xmem-launcher --diagnose` | `fedora 45 (x86_64) \| RAM: 31999 MiB \| GPU AMD: true`; `Pacotes ausentes para PengVIn: nenhum` |

Detalhamento dos testes:

- biblioteca: 19 testes;
- `tests/backend.rs`: 3 testes;
- `tests/binary.rs`: 2 testes;
- `tests/configuration.rs`: 7 testes;
- `tests/network.rs`: 1 teste ignorado (requer rede; baixa ferramentas fixadas para HOME temporário).

### Hashes dos binários

- Limpo (`target/release/victory-xmem-launcher`), 20 MiB:
  `89ca81f35dcd578f6546ccca0074ff067c25a6efc1ed17354e4e9ba76bf8ec77`
- Devtools local (`target/devtools-build/release/victory-xmem-launcher`), 20 MiB:
  `40440696615ee235c52bf97fbb37d20ee12aec1043f13e620e334dfc93e91a2b`

## 4. Baseline de desempenho do larp-xmem (v1)

Foi detectada uma instalação local do v1 em
`~/.local/share/victory-xmem-launcher`, com estado de versões gerenciado,
runtime GE-Proton, toolchains, logs e o port LarpCity. A pasta do jogo está
em um volume removível (`/run/media/...`), fora de `$HOME`; esse fato será
considerado no desenho de permissões do Fusion.

**Status: pendente de medição manual no jogo.** O agente não executa o jogo
nem altera a instalação v1. Antes da Fase 6, o usuário (ou alguém autorizado)
deve registrar o baseline no mesmo hardware/jogo/configuração:

1. Usar o Sen614 v1 0.5.0, o mesmo jogo, save, perfil/config gráfica e sessão
   de desktop que serão usados no Fusion.
2. Confirmar a versão ativa do Xmem e o runtime usados no momento do teste
   (registrar os hashes/estado em `version-state.toml` e
   `graphics-runtime/`).
3. Coletar pelo menos 3 execuções no modo `play`, com MangoHud habilitado,
   guardando os logs gerados:
   - FPS médio;
   - 1% low;
   - frame time (ou curva equivalente do MangoHud);
   - tempo até a cena de teste começar.
4. Não atualizar nem modificar a instalação v1 durante a coleta.

Critério provisório de não-regressão, a confirmar com o usuário antes da
Fase 6:

- argv, cwd, ambiente, configs e scripts de execução do larp-xmem devem ser
  idênticos aos do v1;
- FPS médio e 1% low do Fusion dentro de ±2% do baseline ou dentro da
  variação entre as 3 execuções do v1 (o que for mais permissivo);
- sem novo stutter perceptível e sem regressão no tempo de inicialização.

Esse baseline manual é um item de aceite da Fase 0. Ele pode ser dispensado
somente por decisão explícita do usuário, registrando o risco de não haver
comparação numérica antes da Fase 6.

## 5. Verificações conhecidas como ainda não cobertas

- Build real do `flatpak-builder` e execução do fluxo de release no GitHub
  Actions não foram validados neste ambiente.
- Atualização automática do app em dispositivo real não foi testada de ponta a
  ponta.
- A abertura do Fusion, a separação de crates e o port dos ports antigos só
  existirão nas fases seguintes.

## 6. Critérios de aceite das fases seguintes (resumo)

- **Fase 1:** workspace `core + hermes` sem mudança de comportamento; todos os
  testes atuais mantidos; devtools local preservado.
- **Fase 2:** Fusion isolado em binário/processo próprio; Hermes não linka
  Fusion; botão experimental com confirmação; crash do Fusion não derruba o
  Hermes.
- **Fase 3:** preflight multi-distro com catálogos validados, allowlists,
  versões mínimas e mensagens de bloqueio claras; nenhuma permissão Flatpak
  nova sem autorização.
- **Fase 4/5:** contratos de comando/ambiente/config do Xmem e larp-xmem
  preservados; migração v1 não destrutiva; adoção no lugar quando validada.
- **Fase 6:** paridade funcional, matriz multi-distro, benchmark v1 × Fusion e
  revisão de segurança aprovados.
- **Fase 7:** Flatpak único com Hermes + Fusion, atualização testada,
  documentação e autorização explícita de publicação.

## 7. Estado da Fase 0

- [x] Tags/branches de baseline criadas.
- [x] Verificações automatizadas do v2 registradas.
- [x] Contrato do v1 inventariado em `docs/engineering/legacy-v1-contract.md`.
- [x] Instalação v1 local detectada e preservada sem alteração.
- [ ] Baseline numérico de desempenho do larp-xmem (medição manual pendente
      ou dispensa explícita do usuário).

Próxima fase somente após autorização explícita: **“Autorizo Fase 1”**.
