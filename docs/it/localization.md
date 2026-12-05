# Localizzazione dell'interfaccia

[Indice italiano](README.md) · [Originale inglese](../localization.md)

Traduzione assistita da AI della fonte alla revisione `58918ca`; revisione madrelingua pendente.
Le verifiche e le regole descritte sono quelle della fonte, non nuove prove eseguite per questa traduzione.
Questa pagina descrive le regole della revisione indicata. Dopo la review, le proposte italiane
sono state spostate in [craft-i18n #577](https://github.com/storytold/craft-i18n/pull/577):
il vecchio TSV app-local commentato non fa più parte di questa PR. Per lo stato della proposta
consulta l’[indice](README.md) e il [materiale per la review](review.md).

L'app desktop offre **Čeština** (`cs`), **Deutsch** (`de`), **Eesti** (`et`), **Español** (`es`),
**Italiano** (`it`), **ქართული** (`ka`), **한국어** (`ko`), **Русский** (`ru`), **Tiếng Việt** (`vi`),
**Português (Brasil)** (`pt-br`), **Türkçe** (`tr`), **ไทย** (`th`), **简体中文** (`zh-hans`)
e **繁體中文** (`zh-hant`), oltre a inglese, francese e giapponese, in
**Settings → General → Language**. La scelta è salvata nell'impostazione `language`.
**System** usa la lingua supportata preferita dal sistema operativo oppure l'inglese se nessuna
corrisponde. La scelta esplicita prevale sulla lingua di sistema.

I locale cinesi senza indicazione di scrittura (`zh`, `zh-CN`, `zh-SG`) selezionano il cinese
semplificato; `zh-TW`, `zh-HK`, `zh-MO` quello tradizionale. `Hans` o `Hant` espliciti prevalgono
sulla regione. Il confronto dei locale accetta underscore, differenze maiuscole/minuscole
e suffissi di codifica Unix.

## Tedesco

**Deutsch** (`de`) usa il «du» informale. Lo selezionano `de`, `de-DE`, `de-AT`, `de-CH` e la
lingua di sistema tedesca. `crates/ui-egui/src/i18n/de/` ha le stesse chiavi dei cataloghi cinesi,
come controlla un test, ma è scritto dalle fonti inglesi. Bozza assistita da AI, senza revisione
madrelingua: sono benvenute correzioni. Prodotti, tecnologie, id e shortcut mantengono il nome.
Il rilevamento del tipo di richiesta conosce *Spiel*, *Webseite*, *Internetseite*, così un
suggerimento tradotto mantiene il tipo di progetto.

## Estone

**Eesti** (`et`) è selezionato da `et`, `et-EE` e dalla lingua di sistema estone.
`crates/ui-egui/src/i18n/et/` ha le stesse chiavi degli altri cataloghi; bozza AI dalle fonti
inglesi, aperta a correzioni madrelingua. Prodotti, tecnologie, id e shortcut mantengono il nome.
Glossario: *Puhas ruum* (Clean room), *Sügav* (Deep), *Uuri / Ehita / Kontrolli / Valmis*
(Study / Build / Check / Ready), *Tõendid* (Evidence), *leid* (finding), *projekt* (Project),
*sihtmärk* (target), *tööriist* (tool), *töölaud* (workbench), *ehitaja* (builder),
*Seaded* (Settings), *taasehitus* (rebuild).

Il rilevamento conosce *mäng* per gioco e *veebileht*, *koduleht*, *veebisait* per sito.
Se una richiesta contiene entrambi, prevale il nucleo della proposizione principale:
*mängust*, *veebilehega* indicano fonte o argomento, non il risultato da costruire.
*Tee sellest mängust veebileht* è quindi un sito; *Loo mäng nimega Veebileht* è un gioco.

## Georgiano

**ქართული** (`ka`) è selezionato da `ka`, `ka-GE` e dalla lingua di sistema georgiana.
`crates/ui-egui/src/i18n/ka/` ha le stesse chiavi degli altri cataloghi. È stato scritto con
Claude Code a partire dal significato delle stringhe inglesi; terminologia e dubbi sono stati
risolti dal madrelingua @devius. I glifi provengono da Noto Sans Georgian in craft-fonts,
già presente nella revisione fissata; un test lo controlla.

## Italiano

**Italiano** (`it`) usa il «tu» informale. Lo selezionano `it`, `it-IT` e la lingua di sistema
italiana. `crates/ui-egui/src/i18n/it/` conserva le chiavi degli altri cataloghi ed è scritto
dalle fonti inglesi. La bozza è assistita da AI e attende revisione madrelingua.
Prodotti, tecnologie, id e shortcut mantengono il nome; il rilevamento conosce *gioco* e *sito*.
Nella revisione di riferimento Clean room è reso come *Camera bianca* e Deep come
*modalità Approfondita*. Le scelte proposte successivamente appartengono alla review del
[catalogo centrale](https://github.com/storytold/craft-i18n/pull/577), non a questa guida.

## Vietnamita

**Tiếng Việt** (`vi`) si rivolge all'utente con *bạn*. `vi`, `vi-VN` e la lingua di sistema
vietnamita lo selezionano. `crates/ui-egui/src/i18n/vi/` ha le chiavi degli altri cataloghi;
la bozza AI deriva dall'inglese ed è NFC, con Unicode precomposto. Correzioni madrelingua
sono benvenute. Prodotti, tecnologie e nomi degli engine restano invariati.
Glossario: *Phòng sạch* (Clean room), *Chuyên sâu* (Deep),
*Tìm hiểu / Xây dựng / Kiểm tra / Tinh chỉnh / Sẵn sàng* (Study / Build / Check / Refine / Ready),
*Bằng chứng* (Evidence), *Phát hiện* (finding), *Dự án* (Project), *Mục tiêu* (target),
*Công cụ* (tool), *Bàn làm việc* (workbench), *Cài đặt* (Settings),
*Dựng lại* (rebuild). Il rilevamento conosce *trò chơi* per gioco e *trang web*
per sito, mantenendo il tipo nei suggerimenti tradotti.

## Turco e thai

**Türkçe** (`tr`) è selezionato da `tr`, `tr-TR`; **ไทย** (`th`) da `th`, `th-TH`.
Entrambi conservano le chiavi degli altri cataloghi. Il rilevamento conosce *jogo*,
*oyun* con desinenze come parole intere (quindi *oyuncak*, giocattolo, resta app),
*web sitesi*, *internet sitesi*. Il thai aggiunge *เกม* per gioco e *เว็บไซต์*, *หน้าเว็บ* per sito.

L'avviso sul builder sostitutivo in Make, all'avvio e dopo Just ask usa una voce UI.
Il testo turco è stato rivisto e approvato dal madrelingua @MacallanTheRoot.
Gli altri cataloghi, compreso l'italiano della revisione di riferimento, conservano
l'inglese in attesa delle proprie review. I nomi dei builder sono inseriti dopo la traduzione.
Il `builder_notice` headless per CLI, MCP e domande conserva il contratto inglese.
Le risposte alle domande possono avere nomi `builder_replacement` opzionali (`saved`, `used`):
Just ask li inserisce nello stesso template UI senza interpretare l'avviso inglese né riscrivere
i nomi. Le vecchie risposte con il solo `builder_notice` sono mostrate come ricevute.

Il thai usa *คุณ* e mantiene **Clean room** e **Deep** come nella barra del titolo.
Glossario: *หลักฐาน* (Evidence), *สิ่งที่พบ* (finding), *โปรเจกต์* (Project), *เป้าหมาย* (target),
*เครื่องมือ* (tool), *เวิร์กเบนช์* (workbench), *ตัวสร้าง* (builder), *การตั้งค่า* (Settings),
*ศึกษา / สร้าง / ตรวจ / พร้อม* (Study / Build / Check / Ready). Bozza AI senza review madrelingua.
Noto Sans Thai in craft-fonts fornisce i glifi, verificati dal test delle scritture in `theme.rs`.

## Ambito e formato

I cataloghi in `crates/ui-egui/src/i18n/` hanno una cartella per lingua:
`cs/`, `de/`, `es/`, `et/`, `it/`, `ka/`, `ko/`, `pt-br/`, `ru/`, `th/`, `tr/`, `vi/`,
`zh-hans/`, `zh-hant/`. Le traduzioni originali hanno licenza MIT OR Apache-2.0 del repository.
Ogni `.tsv` ha righe UTF-8 a due colonne: `English source<TAB>translation`.
I commenti iniziano con `#`; `\n` indica un ritorno a capo. `build.rs` unisce i file di ogni
cartella nell'ordine dei nomi e il registro in `i18n.rs` incorpora il risultato.

Aggiungi nuove stringhe in un file proprio per ciascuna lingua, chiamato come branch o punto
della roadmap, per esempio `de/r5.4-context-budget.tsv`. Non accodarle a `core.tsv`:
due PR che lo fanno confliggono appena una entra; due nuovi file no (#1465).
Una chiave può apparire in un solo file della cartella: la build segnala duplicati con entrambi
i nomi. Anche un `.tsv` accanto alle cartelle delle lingue fa fallire la build: deve stare dentro.

I cataloghi coprono primo avvio, nuovi progetti, controlli, Impostazioni, workbench, titoli e
gruppi dei tool, descrizioni dei target, tooltip ed etichette accessibili. La command palette
cerca titoli tradotti, titoli inglesi e id stabili. Una traduzione mancante usa il testo inglese.
Prodotti e tecnologie mantengono il nome.

Testi dell'utente, risposte AI, prove, risultati grezzi, riepiloghi e descrizioni degli schemi
dei tool, log e report esportati conservano il testo originale. CLI, MCP, id dei tool,
dati dei progetti e browser viewer separato non cambiano.

Conserva placeholder come `{name}`, `{n}`, id dei comandi, shortcut, escape e `…` finale.
Se cambiano chiavi inglesi, aggiorna tutti i cataloghi (`cs`, `de`, `es`, `et`, `it`, `ka`, `ko`,
`pt-br`, `ru`, `th`, `tr`, `vi`, `zh-hans`, `zh-hant`): i test richiedono chiavi coincidenti.
Termini comuni cinesi: 净室 / 淨室 (Clean room), 深度 (Deep), 构建 / 建置 (Build),
证据 / 證據 (Evidence), 项目 / 專案 (Project). Il coreano `ko/` usa 클린룸 (Clean room), 심층 (Deep),
분석 / 만들기 / 검사 / 완성 (Study / Build / Check / Ready), 근거 (Evidence), 프로젝트 (Project);
le etichette brevi sono nomi e le frasi usano lo stile formale 합니다.

## Spagnolo

**Español** (`es`) usa «tú» informale e lessico messicano (*agregar*, *computadora*, *presiona*).
Lo selezionano `es`, `es-MX`, `es-419` e le altre regioni `es-`.
Registro, lessico e glossario sono stati scelti da un madrelingua; il catalogo è una bozza
assistita da AI dalle fonti inglesi, aperta a correzioni di altri parlanti.

Prodotti, tecnologie e modalità mantengono il nome: **Clean room** e **Deep** identificano le
modalità nella barra del titolo; anche Ghidra, Unity, Unreal, Godot, Claude Code restano invariati.
Glossario dei termini tradotti: *construir* / *construcción* (Build), *evidencia* (Evidence),
*proyecto* (Project), *hallazgo* (finding), *objetivo* (target), *herramienta* (tool),
*banco de trabajo* (workbench), *constructor* (builder), *Configuración* (Settings),
*Estudiar / Construir / Verificar / Listo* (Study / Build / Check / Ready).
*Plugin* resta invariato nelle 16 stringhe che lo usano, anziché *complemento* della suite:
è il termine usato dagli utenti messicani e una terminologia uniforme è preferibile a una
traduzione che cambia a metà catalogo.

Il rilevamento conosce *juego*, *juegos*, *jugabilidad*, *videojuego* per gioco e *sitio web*,
*página web* per sito. La sola parola *web* non è un segnale: *una aplicación web* è un'app.

## Validazione

Esegui:

```sh
cargo test -p craft-anything-ui-egui
cargo test -p xtask
cargo clippy -p craft-anything-ui-egui -p xtask --all-targets -- -D warnings
cargo xtask i18n-coverage
```

I test controllano duplicati, voci vuote, chiavi coincidenti, placeholder ed ellissi.
La copertura controlla chiamate letterali, etichette comuni dei widget, titoli e gruppi dei
tool registrati; viene eseguita anche da `cargo xtask ci`. Non prova la copertura di testo
arbitrario a runtime o etichette in tabelle: controllali quando modifichi la UI.

Una modifica UI può entrare con stringhe inglesi mentre le traduzioni ricevono review separate.
Elencale in `crates/ui-egui/src/i18n/awaiting.txt`, una per riga come prima colonna del catalogo.
Il check tollera le assenze elencate; l'app usa inglese finché non c'è la traduzione.
Il comando fallisce quando una stringa è in tutti i cataloghi oppure non è più mostrata:
la PR di traduzione la rimuove dalla lista. Poiché i test richiedono chiavi uguali,
quella PR aggiunge ogni stringa a tutti i cataloghi insieme. Possono essere elencate solo stringhe
rilevate dal comando: letterali in `tr`, `trf` o etichette widget, non costanti come `tr(LABEL)`,
che risulterebbero non mostrate.

L'esempio snapshot accetta codici catalogo tramite `--lang`, come `--lang zh-hant` o `--lang ko`:

```sh
cargo run -p craft-anything-ui-egui --example snapshot -- --lang zh-hant --only settings --out-dir target/snapshots/zh-hant
```

La fonte contiene frammenti ripetuti nel paragrafo sui font; qui le indicazioni sono riunite.
Spagnolo ed estone usano caratteri latini senza glifi aggiuntivi. Cinese, coreano e georgiano
usano i fallback craft-fonts già inclusi in release e CI. Anche il vietnamita richiede
craft-fonts: Figtree e font predefiniti egui non hanno lettere con segni sovrapposti
(ạ, ả, ấ, ế, ơ, ư, ữ…). Senza fallback compaiono riquadri; con craft-fonts, Noto Sans CJK SC
fornisce quei glifi, con aspetto diverso dal Figtree circostante. Il test in `theme.rs` li
controlla tutti. Per la stessa copertura nelle build locali imposta `CRAFT_FONTS_DIR` a un
checkout craft-fonts prima della compilazione. Con `CRAFT_FONTS_REQUIRED=1` la build fallisce
se la cartella manca o non è valida, anziché produrre riquadri. I cataloghi non aggiungono font.
Verifica visivamente ogni scrittura, clipping, finestre strette e dialoghi nativi su ogni
piattaforma: la sola copertura del catalogo non verifica layout e font.
