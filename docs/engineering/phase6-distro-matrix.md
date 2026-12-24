# Fase 6 — Matriz de compatibilidade multi-distro

Data: 2026-12-24

## Classificação

- **Tier 1:** preflight + catálogo + instalação/execução validadas no
  ambiente real (ou pela mesma base Fedora usada no v1).
- **Tier 2:** catálogo/preflight cobertos por testes automatizados e
  estruturais, mas ainda sem execução real do jogo nesta rodada.
- **Não suportado:** família fora dos catálogos, arquitetura diferente de
  x86_64 ou GPU não AMD para os ports antigos.

## Matriz atual

| Distro/família | Catálogo/preflight | Instalação real | Execução real | Tier |
|---|---|---|---|---|
| Fedora 45 / Nobara (dnf) | OK — preflight real `COMPATÍVEL` + testes | PENDENTE (instalação nova E2E) | PENDENTE (teste manual do jogo) | **Tier 1** (base v1) |
| Arch / Manjaro / CachyOS (pacman) | OK — catálogo e preflight simulados | PENDENTE | PENDENTE | **Tier 2** |
| openSUSE Tumbleweed (zypper) | OK — catálogo e preflight simulados | PENDENTE | PENDENTE | **Tier 2** |
| Ubuntu/Debian recentes (apt) | OK — catálogo e preflight simulados | PENDENTE | PENDENTE | **Tier 2** |
| Distros antigas (libdrm < 2.4.133 / wayland-protocols < 1.49 etc.) | Bloqueio previsto no preflight | — | — | **Não suportado** |
| Alpine/musl, NixOS etc. | Bloqueio explícito | — | — | **Não suportado** |
| NVIDIA / Intel | Bloqueio explícito para ports antigos (AMD-only) | — | — | **Não suportado** |

## Evidências automatizadas

- Catálogos do Fusion para as quatro famílias:
  - expansão de todos os grupos lógicos;
  - allowlist com nomes bem formados;
  - presença de `bubblewrap`, `bison` etc.
- Preflight simulado por família: Fedora/Nobara, Debian/Ubuntu,
  Arch/CachyOS e openSUSE passam nos checks de distro.
- Core `PackageManager`: dnf/dnf5, apt, pacman e zypper com allowlist local,
  autorização e comandos nativos no host.
- Hermes/PengVIn: mesma esteira multi-distro preservada.

## Limitações conhecidas

- Os nomes de pacotes das famílias Tier 2 foram catalogados localmente e
  passam na validação estrutural, mas precisam de teste em VM/container real
  para confirmar disponibilidade e versões mínimas.
- A validação de `pkg-config` exige versões específicas do runtime Xmem;
  distros mais antigas serão bloqueadas com mensagem clara em vez de falhar
  no meio do build.
- Testes reais de instalação e jogo em outras distros ficam pendentes até
  haver VM/hardware disponível ou aceite explícito de risco.
