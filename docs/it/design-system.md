# Design system

[Indice italiano](README.md) · [Originale inglese](../design-system.md)

Traduzione assistita da AI della fonte alla revisione `eef22259`; revisione madrelingua pendente.
Le verifiche e le regole descritte sono quelle della fonte, non nuove prove eseguite per questa traduzione.

L'app desktop disegna tutte le schermate usando un'unica scala e gli stessi componenti: dimensioni,
pulsanti e spazi sono coerenti ovunque. La scala è in `crates/ui-egui/src/theme.rs`; i componenti
sono in `crates/ui-egui/src/widgets.rs` e gli icon button in `icons.rs`. Le schermate non scrivono
valori numerici per dimensioni, padding o colori: il test
`screens_take_sizes_and_colours_from_the_scale` in `theme.rs` analizza i sorgenti e fallisce se ne trova.

## La scala (`theme.rs`)

| Elemento | Nomi | Valori |
|---|---|---|
| Titoli (Figtree semibold, `theme::heading`) | `TITLE`, `SECTION`, `CARD` | 26, 18, 16 |
| Testo (Figtree regular o medium tramite `theme::medium` / `label_text`) | `LEAD`, `BODY`, `SMALL`, `LABEL`, `CAPTION`, `TINY` | 17, 15, 14, 13, 12, 11 |
| Codice, percorsi e numeri (JetBrains Mono, `theme::mono`) | `CODE` | 12.5 |
| Interlinea dei paragrafi con ritorno a capo | `theme::leading(size)` | 1.45 × la dimensione |
| Spazi (`ui.add_space`, distanza tra elementi) | `space::XXS` … `space::XXL` | 2, 4, 8, 12, 16, 24, 32 |
| Padding interno ai frame | `pad::MENU`, `TIGHT`, `PANEL`, `CARD`, `ROOMY`, `ROW`, `BAR`, `CHIP`, `GUTTER`, `FIELD`, `FIELD_COMPACT` | derivato dagli spazi |
| Icone | `icon::XS` … `icon::XXL` | 12, 14, 16, 20, 24, 32 |
| Angoli | `Tokens::radius_sm`, `radius`, `radius_lg` | 4 (segmenti e righe), 6 (controlli e campi), 8 (card e finestre di dialogo); gli indicatori di stato sono completamente arrotondati |
| Colori | `Tokens` (`Tokens::get(ctx)`) | un insieme per tema; il contrasto è verificato dai test |

`TINY` serve per gli elenchi densi del workbench Avanzato; gli altri testi sono di almeno 12 pt.

### Font

Testi, etichette e titoli usano Figtree: un unico file variabile con pesi 400, 500 e 600.
Il codice usa JetBrains Mono. Entrambi sono in `assets/fonts`, con le relative licenze
(`ATTRIBUTION.md`). Figtree copre solo latino e latino esteso; le altre scritture provengono da
craft-fonts, incorporato nelle build di release e CI (`CRAFT_FONTS_DIR`, vedi
[localizzazione](localization.md)). Senza di esso, una build locale mostra quelle scritture come riquadri.

### Dimensioni dei controlli

`ControlSize` collega altezza, dimensione dell'etichetta, padding laterale e icona:
due controlli della stessa misura si allineano sempre.

| Dimensione | Altezza | Etichetta | Icona | Utilizzo |
|---|---|---|---|---|
| `Small` | 24 | `LABEL` | 14 | toolbar, righe degli elenchi, workbench |
| `Medium` (predefinita) | 32 | `BODY` | 16 | pulsanti, interruttori, dropdown e loro righe, campi compatti |
| `Large` | 40 | `BODY` | 16 | interruttore principale della schermata, campi di testo completi |
| `Hero` | 48 | `CARD` | 20 | azione principale della schermata, come Avvia |

Etichetta dei pulsanti, valore del dropdown, righe del suo elenco e testo nei campi usano `BODY`,
come il testo circostante. I controlli egui (dropdown e righe dei menu) sono configurati in
`theme::apply`: `Medium` in modalità Semplice e `Small` in Avanzato.

### Superfici e bordi

- La pagina è `canvas`, le card sono `card` e gli elementi su cui scrivere o premere sono `field`,
  più chiari della card (bianchi sulla card color carta del tema chiaro). `hover` e `pressed`
  sono ancora un passo più chiari.
- Tutti i controlli usano `card_border` a riposo, `field_border` sotto il puntatore e il colore
  dell'app quando sono premuti, aperti o ricevono testo. `field_border` ha contrasto 3:1;
  a riposo il campo si distingue per riempimento più chiaro e bordo tenue, non per un bordo 3:1.
- Il focus da tastiera è una linea sottile `accent_ink` sul bordo e un alone esterno morbido di
  3 px (`focus_ring`). I campi di testo usano lo stesso effetto con dissolvenza
  (`text_focus_ring`), disegnato una volta per frame sul campo che ha il focus.

## Componenti (`widgets.rs`)

| Esigenza | Componente |
|---|---|
| Azione principale di schermata o card | `primary`, `primary_icon` |
| Altra azione | `secondary` |
| Azione discreta, senza riquadro fino al passaggio del puntatore | `ghost` |
| Eliminazione o azione irreversibile | `danger`, con riempimento nel colore di pericolo |
| Altra misura, stato disabilitato o larghezza dell'intero pannello | `Button::new(kind, label).icon(..).size(..).enabled(..).wide()` |
| Icona da sola | `icons::button(ui, name, ControlSize, selected, tooltip)` |
| Elenco di azioni sul contenuto del pannello | `action_row`, una per riga in una `card` con `pad::TIGHT` |
| Link nel testo | `link`; nelle didascalie, `caption_link` |
| Poche opzioni | `segmented(ui, options, selected, ControlSize)`; la card scorre sul segmento scelto. Per opzioni grandi con testo, `choice_tile` |
| Molte opzioni | `dropdown(id)`, il combo box egui configurato, con `menu_item` o `menu_choice` per riga |
| Riga di un menu | `menu_item` |
| Acceso/spento | `toggle` |
| Campo di testo | `egui::TextEdit` con `.frame(text_field_frame(&t))` (`Large`) oppure `text_field_frame_compact` (`Medium`). Dentro un riquadro più grande che mostra già il focus, usa `frameless_field` |
| Parola di stato | `pill`; per il grado di certezza, `confidence_badge` |
| Riquadro attorno al contenuto | `card` nelle schermate, `panel` nel workbench |
| Didascalia di sezione | `caption` |
| Nome e valore | `stat_row` |
| Nessun contenuto disponibile | `empty_state` |
| Lavoro in corso | `Spinner`, `ProgressBar`, `working`; non quelli egui, perché ridisegnano ogni frame |

Ogni componente disegna gli stati hover e pressed con una breve interpolazione (`hover_t`),
il focus ring, lo stato disabilitato se previsto, e fornisce un nome agli screen reader.
Le etichette sono tradotte dentro il componente: passa la chiave inglese.
Le righe degli elenchi (`menu_item`) mostrano invece il testo ricevuto.

## Comportamento

- **Scorrimento.** Uno scatto della rotella sposta di `theme::WHEEL_STEP` punti (100), con
  interpolazione. Le scrollbar hanno un cursore sottile senza traccia, che si allarga sotto
  il puntatore (`theme::scroll_style`) e mantiene contrasto 3:1 su tutte le superfici.
- **Elenchi a comparsa.** Menu e dropdown appaiono in dissolvenza (`POPUP_FADE`), mostrano circa
  nove righe prima di scorrere e hanno la larghezza della riga più larga.
- **Messaggi.** `CraftApp::toast` mostra una card compatta al centro sotto la barra del titolo.
  I clic attraversano la card tranne sul pulsante di chiusura. Le conferme spariscono da sole
  e una nuova sostituisce la precedente; gli errori restano finché non vengono chiusi.
- **Testo.** I glifi sono allineati a pixel interi (`subpixel_binning` disattivato), mantenendo
  nitidi i caratteri piccoli su display al 100 %.
- **Finestra.** Senza cornice nativa l'app disegna un bordo di 1 px con `card_border`;
  su Windows il lato superiore è lasciato alla linea disegnata dal sistema.

## Regole

- Nuove misure, spazi e colori appartengono alla scala. Se nessun valore va bene, probabilmente
  il design richiede uno dei passi già disponibili.
- Sono ammesse dimensioni derivate da altre, come `body.size + 2.0` o la misura della barra
  del titolo moltiplicata per lo zoom.
- Il padding con quattro lati diversi, per esempio nei prompt con pulsanti, usa `Margin { .. }`
  nel punto d'impiego; il padding uniforme proviene da `pad`.
- I paragrafi con ritorno a capo impostano l'interlinea con `theme::leading`; una riga singola no.
- Le righe di menu e dropdown sono `menu_item`: non usare `ui.button` o `selectable_label`.
- La barra del titolo segue la cornice della finestra e su macOS mantiene la propria misura
  durante lo zoom; scala quindi gli stessi token senza usare `ControlSize`.
- Controlla ogni modifica in entrambi i temi:
  `cargo run -p craft-anything-ui-egui --example snapshot -- --out-dir <dir>` renderizza tutte
  le scene; `--light` usa Studio Light e `--scale 1` riproduce un display al 100 %.
  Le immagini del README provengono dalle stesse scene, indicate nell'intestazione dell'esempio.
