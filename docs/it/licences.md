# Licenze

[English](../licences.md) · [Indice italiano](README.md)

Traduzione della policy del progetto alla revisione `eef22259`; i nomi delle licenze e i comandi
restano invariati. Questa pagina non modifica i testi delle licenze originali.

Craft Anything è distribuito con licenza MIT OR Apache-2.0. Qui sono descritti dipendenze
consentite, controlli e generazione del pacchetto di licenze di terzi per una release.

## Policy

- **Codice collegato o distribuito con l'app: licenze permissive.** Rust crate, font, icone e
  altro materiale compilato o incluso devono usare una licenza ammessa da
  [`deny.toml`](../../deny.toml): MIT, Apache-2.0 anche WITH LLVM-exception, BSD-2/3-Clause, ISC,
  Zlib, 0BSD, Unicode-3.0, BSL-1.0, CDLA-Permissive-2.0, OFL-1.1 e Ubuntu Font Licence,
  quest'ultima soltanto per i font.
- **MPL-2.0 soltanto per nome.** Essendo copyleft a livello di file, è ammessa per singoli crate,
  non in generale: nella revisione descritta soltanto `option-ext`, tramite `dirs`, senza
  modifiche. I crate con doppia licenza, come `self_cell` e `r-efi`, usano l'opzione permissiva.
- **Non si collegano né distribuiscono componenti copyleft**, come GPL, LGPL, AGPL, SSPL, EUPL
  o CC-BY-SA.
- **I programmi eseguiti soltanto come processi esterni possono avere qualsiasi licenza.** Ghidra,
  rizin, tshark, Frida, JADX, Apktool, rtl_433, adb, browser e agent CLI non sono collegati o
  distribuiti dal progetto. Li installa l'utente, oppure il progetto scarica la release upstream
  su richiesta; il loro codice non viene copiato nel nostro.
- **Evitare codec soggetti a brevetti.** Non aggiungere encoder H.264/AVC, HEVC/H.265 o AAC.
  Preferire AV1, VP9, Opus, FLAC, PNG e WebP. Per decodificare i formati soggetti a brevetti,
  usare i codec del sistema operativo.

### Casi da controllare

| Componente | Problema |
|---|---|
| `dssim`, similarità delle immagini | AGPL-3.0: non usarlo; scegliere una metrica permissiva o scriverne una propria. |
| Modelli Hunyuan3D | La licenza esclude UE, Regno Unito e Corea del Sud: non distribuirli o usarli come default. |
| Pesi FLUX.1 [dev] | Licenza non commerciale: soltanto tramite un'API in hosting i cui termini consentano l'uso previsto. |

Pesi dei modelli e API in hosting hanno termini propri: leggerli prima di introdurli come default.

## Controlli

```sh
cargo install cargo-deny --locked   # once
cargo xtask licenses                # = cargo deny check licenses
cargo deny check                    # also advisories, bans (no wildcard versions) and sources
```

Una nuova licenza o un'eccezione per un crate richiede una voce motivata in `deny.toml` e una
voce qui se cambia la policy.

## Pacchetto della release

Le release includono un file delle licenze di terzi, generato con
[cargo-about](https://github.com/EmbarkStudios/cargo-about) da
[`about.toml`](../../about.toml) e dal template [`about.hbs`](../../about.hbs):

```sh
cargo install cargo-about --locked  # once
cargo about generate about.hbs -o THIRD-PARTY-LICENSES.html
```

Mantieni `accepted` di `about.toml` allineato a `deny.toml`. Font e icone di `assets/` e font
integrati di egui sono elencati in [`NOTICE`](../../NOTICE) e
[`ATTRIBUTION.md`](../../ATTRIBUTION.md), distribuiti insieme al pacchetto.
