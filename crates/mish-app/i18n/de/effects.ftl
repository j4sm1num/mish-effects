# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = Weich- und Scharfzeichnen
effects-category-channel = Kanäle
effects-category-color = Farbe
effects-category-control = Ausdruckssteuerung
effects-category-distort = Verzerren
effects-category-generate = Generieren
effects-category-noise = Rauschen und Korn
effects-category-stylize = Stilisieren
effects-category-transition = Übergänge

effects-search = Effekte und Vorlagen suchen
effects-presets = Meine Vorlagen
effects-apply = Auf ausgewählte Ebenen anwenden
effects-add = Effekt hinzufügen
effects-on = Effekt ist an
effects-reset = Zurücksetzen
effects-pick-layer = Wählen Sie eine Ebene mit Bild
effects-none = Keine Effekte
effects-none-hint = Ziehen Sie einen hierher oder fügen Sie ihn mit dem Plus hinzu
effects-no-picture = Diese Ebene hat kein Bild, das sich ändern ließe, aber sie kann Steuerungen für Ausdrücke haben
effects-locked = Die Ebene ist gesperrt
effects-unknown = Diese Version des Programms kennt diesen Effekt nicht. Im Projekt bleibt er unverändert
effects-preset-title = Vorlage speichern
effects-preset-replaces = Ersetzt die Vorlage mit diesem Namen
effects-preset-saved = Vorlage gespeichert: { $name }
effects-preset-failed = Die Vorlage konnte nicht geändert werden: { $why }
effects-delete-preset = Vorlage löschen
effects-delete-for-good = Endgültig löschen
effects-broken-presets = { $n ->
    [one] { $n } Vorlagendatei ist nicht lesbar
   *[other] { $n } Vorlagendateien sind nicht lesbar
}

curve-add = Punkt hinzufügen
curve-point = Punkt { $n }
curve-input = Eingabe
curve-output = Ausgabe
curve-delete = Punkt löschen
curve-straight = Begradigen

table-choose = Datei wählen…
table-missing = { $file } wurde nicht gefunden, der Effekt ändert nichts
table-unreadable = { $file } ist nicht als LUT lesbar, der Effekt ändert nichts

effect-directional_blur = Richtungsunschärfe
effect-directional_blur-direction = Richtung
effect-directional_blur-length = Länge

effect-gaussian_blur = Gaußsche Unschärfe
effect-gaussian_blur-radius = Radius
effect-gaussian_blur-directions = Richtungen
effect-gaussian_blur-directions-both = Beide
effect-gaussian_blur-directions-across = Horizontal
effect-gaussian_blur-directions-down = Vertikal
effect-gaussian_blur-keep_shape = Umriss halten

effect-lens_blur = Objektivunschärfe
effect-lens_blur-radius = Radius
effect-lens_blur-shape = Blendenform
effect-lens_blur-shape-circle = Kreis
effect-lens_blur-shape-three = 3 Lamellen
effect-lens_blur-shape-four = 4 Lamellen
effect-lens_blur-shape-five = 5 Lamellen
effect-lens_blur-shape-six = 6 Lamellen
effect-lens_blur-shape-seven = 7 Lamellen
effect-lens_blur-shape-eight = 8 Lamellen
effect-lens_blur-rotation = Drehung
effect-lens_blur-roundness = Rundheit
effect-lens_blur-highlights = Lichtverstärkung
effect-lens_blur-threshold = Lichtschwelle
effect-map_blur = Unschärfe nach Karte
effect-map_blur-radius = Radius
effect-map_blur-map = Kartenebene
effect-map_blur-place = Lage der Karte
effect-map_blur-place-stretched = Auf die Ebene gestreckt
effect-map_blur-place-in_place = An ihrem Platz
effect-map_blur-invert = Dunkles unscharf

effect-sharpen = Scharfzeichnen
effect-sharpen-amount = Stärke
effect-sharpen-radius = Radius
effect-sharpen-threshold = Schwellenwert

effect-spin_blur = Drehunschärfe
effect-spin_blur-center = Mitte
effect-spin_blur-angle = Winkel

effect-zoom_blur = Zoom-Unschärfe
effect-zoom_blur-center = Mitte
effect-zoom_blur-amount = Stärke

effect-color_balance = Farbbalance
effect-color_balance-shadow_red = Tiefen: Rot
effect-color_balance-shadow_green = Tiefen: Grün
effect-color_balance-shadow_blue = Tiefen: Blau
effect-color_balance-middle_red = Mitteltöne: Rot
effect-color_balance-middle_green = Mitteltöne: Grün
effect-color_balance-middle_blue = Mitteltöne: Blau
effect-color_balance-light_red = Lichter: Rot
effect-color_balance-light_green = Lichter: Grün
effect-color_balance-light_blue = Lichter: Blau
effect-color_balance-keep_light = Luminanz erhalten

effect-curves = Kurven
effect-curves-all = Alle Farben
effect-curves-red = Rot
effect-curves-green = Grün
effect-curves-blue = Blau
effect-curves-alpha = Alpha

effect-exposure = Belichtung
effect-exposure-stops = Blendenstufen
effect-exposure-offset = Versatz
effect-exposure-gamma = Gamma

effect-hue_saturation = Farbton/Sättigung
effect-hue_saturation-range = Farben
effect-hue_saturation-range-all = Alle
effect-hue_saturation-range-reds = Rottöne
effect-hue_saturation-range-yellows = Gelbtöne
effect-hue_saturation-range-greens = Grüntöne
effect-hue_saturation-range-cyans = Cyantöne
effect-hue_saturation-range-blues = Blautöne
effect-hue_saturation-range-magentas = Magentatöne
effect-hue_saturation-hue = Farbton
effect-hue_saturation-saturation = Sättigung
effect-hue_saturation-lightness = Helligkeit
effect-hue_saturation-colorize = Einfärben

effect-levels = Tonwertkorrektur
effect-levels-channel = Kanal
effect-levels-channel-all = Alle Farben
effect-levels-channel-red = Rot
effect-levels-channel-green = Grün
effect-levels-channel-blue = Blau
effect-levels-channel-alpha = Alpha
effect-levels-black = Schwarz, Eingabe
effect-levels-white = Weiß, Eingabe
effect-levels-gamma = Gamma
effect-levels-out_black = Schwarz, Ausgabe
effect-levels-out_white = Weiß, Ausgabe
effect-levels-clip_black = Schwarz kappen
effect-levels-clip_white = Weiß kappen

effect-lut = LUT anwenden
effect-lut-file = Datei
effect-lut-amount = Stärke

effect-photo_filter = Fotofilter
effect-photo_filter-color = Farbe
effect-photo_filter-density = Dichte
effect-photo_filter-keep_light = Luminanz erhalten

effect-tint = Färbung
effect-tint-black = Schwarz wird zu
effect-tint-white = Weiß wird zu
effect-tint-amount = Stärke

effect-tritone = Dreifarbig
effect-tritone-shadows = Tiefen
effect-tritone-middle = Mitteltöne
effect-tritone-highlights = Lichter
effect-tritone-amount = Stärke

effect-fill = Füllung
effect-fill-color = Farbe
effect-fill-amount = Stärke

effect-four_colors = 4-Farben-Verlauf
effect-four_colors-point_1 = Punkt 1
effect-four_colors-color_1 = Farbe 1
effect-four_colors-point_2 = Punkt 2
effect-four_colors-color_2 = Farbe 2
effect-four_colors-point_3 = Punkt 3
effect-four_colors-color_3 = Farbe 3
effect-four_colors-point_4 = Punkt 4
effect-four_colors-color_4 = Farbe 4
effect-four_colors-softness = Weichheit
effect-four_colors-scatter = Streuung
effect-four_colors-amount = Stärke

effect-gradient = Verlauf
effect-gradient-start = Anfang
effect-gradient-start_color = Anfangsfarbe
effect-gradient-end = Ende
effect-gradient-end_color = Endfarbe
effect-gradient-shape = Form
effect-gradient-shape-linear = Linearer Verlauf
effect-gradient-shape-radial = Radialer Verlauf
effect-gradient-scatter = Streuung
effect-gradient-amount = Stärke

effect-drop_shadow = Schlagschatten
effect-drop_shadow-color = Farbe
effect-drop_shadow-opacity = Deckkraft
effect-drop_shadow-direction = Richtung
effect-drop_shadow-distance = Abstand
effect-drop_shadow-softness = Weichheit
effect-drop_shadow-only = Nur Schatten

effect-glow = Leuchten
effect-glow-threshold = Schwellenwert
effect-glow-radius = Radius
effect-glow-intensity = Intensität
effect-glow-colors = Farben
effect-glow-colors-own = Der Ebene
effect-glow-colors-chosen = Gewählte
effect-glow-color = Farbe
effect-glow-mode = Modus
effect-glow-mode-add = Addieren
effect-glow-mode-screen = Negativ multiplizieren
effect-glow-only = Nur Leuchten

effect-mirror = Spiegel
effect-mirror-center = Mitte
effect-mirror-angle = Winkel

effect-offset = Versatz
effect-offset-center = Neue Mitte
effect-offset-original = Originalanteil

effect-gradient_wipe = Verlaufsblende
effect-gradient_wipe-completion = Fortschritt
effect-gradient_wipe-softness = Weichheit
effect-gradient_wipe-invert = Helles zuerst
effect-gradient_wipe-map = Kartenebene
effect-gradient_wipe-place = Lage der Karte
effect-gradient_wipe-place-stretched = Auf die Ebene gestreckt
effect-gradient_wipe-place-in_place = An ihrem Platz

effect-linear_wipe = Lineare Blende
effect-linear_wipe-completion = Fortschritt
effect-linear_wipe-angle = Richtung
effect-linear_wipe-feather = Weiche Kante

effect-radial_wipe = Radiale Blende
effect-radial_wipe-completion = Fortschritt
effect-radial_wipe-start = Startwinkel
effect-radial_wipe-center = Mitte
effect-radial_wipe-way = Drehsinn
effect-radial_wipe-way-clockwise = Im Uhrzeigersinn
effect-radial_wipe-way-counterclockwise = Gegen den Uhrzeigersinn
effect-radial_wipe-way-both = Beide Richtungen
effect-radial_wipe-feather = Weiche Kante

effect-motion_tile = Kacheln
effect-motion_tile-center = Kachelmitte
effect-motion_tile-tile_width = Kachelbreite
effect-motion_tile-tile_height = Kachelhöhe
effect-motion_tile-output_width = Ausgabebreite
effect-motion_tile-output_height = Ausgabehöhe
effect-motion_tile-mirror = Kanten spiegeln
effect-motion_tile-phase = Phase
effect-motion_tile-rows = Zeilen versetzen

effect-transform = Transformieren
effect-transform-anchor = Ankerpunkt
effect-transform-position = Position
effect-transform-uniform = Proportional
effect-transform-scale = Skalierung
effect-transform-scale_width = Breite skalieren
effect-transform-skew = Neigung
effect-transform-skew_axis = Neigungsachse
effect-transform-rotation = Drehung
effect-transform-opacity = Deckkraft

effect-fractal_noise = Fraktales Rauschen
effect-fractal_noise-kind = Typ
effect-fractal_noise-kind-basic = Einfach
effect-fractal_noise-kind-turbulent = Turbulent
effect-fractal_noise-kind-ridged = Grate
effect-fractal_noise-invert = Umkehren
effect-fractal_noise-contrast = Kontrast
effect-fractal_noise-brightness = Helligkeit
effect-fractal_noise-size = Größe
effect-fractal_noise-stretch = Dehnung
effect-fractal_noise-rotation = Drehung
effect-fractal_noise-offset = Versatz
effect-fractal_noise-complexity = Komplexität
effect-fractal_noise-influence = Detailstärke
effect-fractal_noise-detail = Detailgröße
effect-fractal_noise-evolution = Entwicklung
effect-fractal_noise-cycle = Zyklus in Umdr.
effect-fractal_noise-seed = Zufallswert
effect-fractal_noise-amount = Stärke

effects-no-layer = Keine
effects-this-layer = Diese Ebene
effects-is-on = Ein
effects-off = Aus
effects-names-hint = Einer pro Zeile

effect-angle_control = Winkelsteuerung
effect-angle_control-angle = Winkel

effect-checkbox_control = Kontrollkästchen-Steuerung
effect-checkbox_control-checkbox = Kontrollkästchen

effect-color_control = Farbsteuerung
effect-color_control-color = Farbe

effect-dropdown_menu_control = Menüsteuerung
effect-dropdown_menu_control-menu = Menü
effect-dropdown_menu_control-items = Einträge

effect-layer_control = Ebenensteuerung
effect-layer_control-layer = Ebene

effect-point_control = Punktsteuerung
effect-point_control-point = Punkt

effect-slider_control = Reglersteuerung
effect-slider_control-slider = Regler
