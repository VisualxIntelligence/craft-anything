# Contribuire a Craft Anything

[Indice italiano](README.md) · [Originale inglese](../../CONTRIBUTING.md)

Traduzione assistita da AI della fonte alla revisione `eef22259`; revisione madrelingua pendente.
Le verifiche e le regole descritte sono quelle della fonte, non nuove prove eseguite per questa traduzione.

Grazie per il contributo. Le regole valide per persone e agent AI sono in
[AGENTS.md](../../AGENTS.md); gli errori da cui derivano sono in [pitfalls](../pitfalls.md).

- **Scegli un'attività dalla [roadmap](../ROADMAP.md)**; `cargo xtask pending` elenca quelle aperte.
  Rivendicala prima con un commento sull'issue, seguendo
  [claims.md](https://github.com/storytold/craft-contrib/blob/main/standards/claims.md),
  così nessun altro lavora sullo stesso punto.
- **Una modifica per PR**, su branch `feature/`, `bugfix/`, `docs/`, `test/`, `refactor/` o `chore/`
  seguito dall'id della roadmap, per esempio `feature/r1.4-provider-key-ui`.
  Le PR vengono unite tramite squash: il titolo diventa il messaggio del commit e va scritto
  in inglese semplice, descrivendo cosa cambia per l'utente o lo sviluppatore.
- **Dove inserire le modifiche:** [estendere il progetto](extending.md), per tool, tipi di target,
  check, coding agent, engine e plugin.
- **Nessun crash, solo Rust sicuro, programmi esterni tramite `craft_anything_platform::process`,
  nessun segreto o dato personale.** Tutto deve essere lavoro originale: non copiare codice,
  nomi o formulazioni da altri progetti.

Prima di chiedere una review:

```sh
cargo xtask fmt                     # this workspace's targets, as cargo fmt --all, in batches Windows takes
cargo test -p <crates you touched>
cargo clippy -p <crates> --all-targets -- -D warnings
cargo xtask layers
cargo xtask secrets
```

Attiva una volta per clone l'hook sui segreti: `git config core.hooksPath .githooks`.

Il codice ha doppia licenza MIT o Apache-2.0 ([LICENSE-MIT](../../LICENSE-MIT),
[LICENSE-APACHE](../../LICENSE-APACHE)); la fonte precisa che contribuendo si accetta di
rilasciare il proprio lavoro alle stesse condizioni. Questa pagina traduce la policy;
i testi originali delle licenze restano il riferimento.
