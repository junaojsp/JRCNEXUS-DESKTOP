# JRCNEXUS Desktop

Cliente multi-protocolo de acesso a equipamentos (SSH / Telnet / Serial), nativo, em **Rust + egui/eframe**. App local, **sem conta/login**.

Reimplementação própria das funcionalidades do ManagerPro Desktop, com stack e código próprios.

## Status — v1 (esqueleto)

Já funciona:

- Janela nativa (winit + glow/OpenGL), tema escuro/indigo estilizado
- Tela **Conexões**: sidebar, topbar (Local/Servidor), filtro por protocolo, busca, grade de equipamentos com badges
- Clique no equipamento abre a tela de **Terminal** (protótipo navegável)
- Equipamentos de exemplo embutidos (infra JR CONECT)

Próximas camadas:

- Persistência local das conexões (JSON em disco, sem conta)
- Cadastro/edição/exclusão de conexões e grupos
- Canais reais: **SSH**, **Telnet**, **Serial** (terminal de verdade)
- Cofre de chaves SSH, Snippets, Fabricantes e modelos
- Transferência de arquivos, Assistente de IA (Ollama/OpenRouter/etc.)

## Rodar

Requer [Rust](https://rustup.rs) instalado.

```bash
cargo run            # desenvolvimento
cargo run --release  # build otimizado
```

## Stack

| Camada    | Tecnologia            |
|-----------|-----------------------|
| GUI       | egui / eframe 0.32    |
| Janela    | winit                 |
| Render    | glow (OpenGL)         |
| Linguagem | Rust (edition 2021)   |

## Estrutura

```
src/
  main.rs    # boot do eframe
  app.rs     # UI: sidebar, topbar, conexões, terminal
  model.rs   # modelo de dados + seed de equipamentos
  theme.rs   # paleta, tema escuro, cards e badges
```
