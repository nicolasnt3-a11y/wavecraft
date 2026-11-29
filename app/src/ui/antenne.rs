//! Boussole et assistant d'alignement d'antenne dipôle en temps réel.
//!
//! Inspiré d'un viseur d'alignement type Starlink, dans la charte monochrome
//! de Wavecraft : un radar affiche en direct la direction de l'émetteur, les
//! lobes en « 8 » du dipôle, la qualité RF mesurée (SNR en temps réel + pic)
//! et, si un téléphone est connecté sur `/antenne` ou si l'utilisateur tourne
//! le cadran, l'écart angulaire exact jusqu'au verrouillage.

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::{Align2, FontFamily, FontId, Pos2, RichText, Sense, Stroke, pos2, vec2};

use super::style;
use crate::antenna::{AlignmentSnapshot, AlignmentState, Guidance, dipole_setup};
use crate::format;
use crate::theme;

/// Radar interactif d'alignement en temps réel.
///
/// Renvoie `Some(deg)` si l'utilisateur fait glisser ou clique sur le cadran
/// pour indiquer l'orientation physique actuelle de son dipôle.
pub fn radar_alignement(
    ui: &mut egui::Ui,
    guidance: Option<&Guidance>,
    align: &AlignmentSnapshot,
    taille: f32,
) -> Option<f64> {
    let (rect, resp) = ui.allocate_exact_size(vec2(taille, taille), Sense::click_and_drag());
    let p = ui.painter();
    let centre = rect.center();
    let rayon = taille * 0.41;

    // Fond et cercles concentriques du radar.
    p.circle_filled(centre, rayon, theme::BACKGROUND.egui());
    p.circle_stroke(centre, rayon * 0.33, Stroke::new(1.0, theme::LINE.egui()));
    p.circle_stroke(centre, rayon * 0.66, Stroke::new(1.0, theme::LINE.egui()));
    p.circle_stroke(centre, rayon, Stroke::new(1.0, theme::BORDER.egui()));

    // Croix cardinale et graduations tous les 30°.
    p.line_segment(
        [pos2(centre.x - rayon, centre.y), pos2(centre.x + rayon, centre.y)],
        Stroke::new(1.0, theme::LINE.egui()),
    );
    p.line_segment(
        [pos2(centre.x, centre.y - rayon), pos2(centre.x, centre.y + rayon)],
        Stroke::new(1.0, theme::LINE.egui()),
    );
    let vers = |deg: f64, r: f32| -> Pos2 {
        let rad = (deg as f32).to_radians() - FRAC_PI_2;
        pos2(centre.x + r * rad.cos(), centre.y + r * rad.sin())
    };
    for pas in 0..12 {
        let deg = pas as f64 * 30.0;
        let a = vers(deg, rayon * 0.92);
        let b = vers(deg, rayon);
        p.line_segment([a, b], Stroke::new(1.0, theme::BORDER.egui()));
    }

    // Repères N / E / S / O.
    let font = FontId::new(10.0, FontFamily::Monospace);
    let marge = rayon + 10.0;
    for (label, dx, dy, col) in [
        ("N", 0.0, -marge, theme::ACCENT),
        ("E", marge, 0.0, theme::MUTED),
        ("S", 0.0, marge, theme::MUTED),
        ("O", -marge, 0.0, theme::MUTED),
    ] {
        p.text(
            pos2(centre.x + dx, centre.y + dy),
            Align2::CENTER_CENTER,
            label,
            font.clone(),
            col.egui(),
        );
    }

    // 1. Lobes de réception en « 8 » du dipôle (axe actuel si connu, sinon axe cible).
    let lobe_axis = align
        .heading_deg
        .or_else(|| guidance.map(|g| g.wire_axis_deg));
    if let Some(axis_deg) = lobe_axis {
        let steps = 72usize;
        let mut pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let theta_deg = (i as f64) * (360.0 / steps as f64);
            let rel = (theta_deg - axis_deg).to_radians();
            // Un dipôle capte au maximum perpendiculairement à son axe : |sin(rel)|.
            let gain = rel.sin().abs() as f32;
            let r = rayon * 0.82 * gain;
            pts.push(vers(theta_deg, r));
        }
        let lobe_col = if align.state == AlignmentState::Locked {
            theme::TEXT_SOFT.egui()
        } else {
            theme::BORDER.egui()
        };
        for seg in pts.windows(2) {
            p.line_segment([seg[0], seg[1]], Stroke::new(1.0, lobe_col));
        }
    }

    // 2. Carte polaire mesurée (si des secteurs ont été balayés avec cap connu).
    let polar_max = align
        .polar_snr
        .iter()
        .flatten()
        .copied()
        .fold(0.0f32, f32::max);
    if polar_max > 1.0 {
        for (idx, maybe_snr) in align.polar_snr.iter().enumerate() {
            let Some(snr) = maybe_snr else { continue };
            let frac = (*snr / polar_max).clamp(0.12, 1.0);
            let r = rayon * (0.20 + 0.72 * frac);
            let deg = idx as f64 * 5.0 + 2.5;
            let col = theme::BORDER.mix(theme::ACCENT, frac).egui();
            // Symétrie 180° du dipôle : on trace les deux côtés.
            p.circle_filled(vers(deg, r), 2.0, col);
            p.circle_filled(vers(deg + 180.0, r), 2.0, col);
        }
    }

    // 3. Anneau de verrouillage RF en temps réel (clarté et rayon proportionnels à la qualité).
    if align.state != AlignmentState::Waiting {
        let q = f32::from(align.quality_pct) / 100.0;
        let ring_r = rayon * (0.18 + 0.76 * q);
        let (ring_w, ring_col) = if align.state == AlignmentState::Locked {
            (2.2, theme::ACCENT.egui())
        } else {
            (1.3, theme::DECOR.mix(theme::TEXT, q).egui())
        };
        p.circle_stroke(centre, ring_r, Stroke::new(ring_w, ring_col));
    }

    // 4. Axe cible conseillé du dipôle + flèche vers l'émetteur (si géolocalisé).
    if let Some(g) = guidance {
        // Axe cible en segments discontinus (repère Starlink).
        let fil_a = vers(g.wire_axis_deg, rayon * 0.84);
        let fil_b = vers((g.wire_axis_deg + 180.0) % 360.0, rayon * 0.84);
        let target_col = if align.heading_deg.is_some() {
            theme::MUTED.egui()
        } else {
            theme::TEXT_SOFT.egui()
        };
        draw_dashed_line(p, fil_a, fil_b, 6.0, 4.0, Stroke::new(1.8, target_col));
        p.circle_stroke(fil_a, 3.5, Stroke::new(1.2, target_col));
        p.circle_stroke(fil_b, 3.5, Stroke::new(1.2, target_col));

        // Flèche blanche pointant vers l'émetteur.
        let pointe = vers(g.bearing_deg, rayon * 0.90);
        p.line_segment([centre, pointe], Stroke::new(1.8, theme::ACCENT.egui()));
        let aile_g = vers((g.bearing_deg + 155.0) % 360.0, 8.5) - centre;
        let aile_d = vers((g.bearing_deg + 205.0) % 360.0, 8.5) - centre;
        p.line_segment([pointe, pointe + aile_g], Stroke::new(1.8, theme::ACCENT.egui()));
        p.line_segment([pointe, pointe + aile_d], Stroke::new(1.8, theme::ACCENT.egui()));
    }

    // 5. Barre réelle du dipôle (si cap fourni par boussole téléphone ou cadran manuel).
    if let Some(heading) = align.heading_deg {
        let locked_angle = align
            .angular_error_deg
            .map(|e| e.abs() <= 8.0)
            .unwrap_or(false);
        let rod_col = if locked_angle || align.state == AlignmentState::Locked {
            theme::ACCENT.egui()
        } else {
            theme::TEXT.egui()
        };
        let tip_a = vers(heading, rayon * 0.84);
        let tip_b = vers((heading + 180.0) % 360.0, rayon * 0.84);
        p.line_segment([tip_a, tip_b], Stroke::new(3.0, rod_col));
        p.circle_filled(tip_a, 4.0, rod_col);
        p.circle_filled(tip_b, 4.0, rod_col);

        // Arc de guidage angulaire vers l'axe cible.
        if let (Some(g), Some(err)) = (guidance, align.angular_error_deg)
            && err.abs() > 4.0
        {
            let arc_r = rayon * 0.56;
            let steps = (err.abs() / 4.0).ceil().clamp(3.0, 24.0) as usize;
            let start = heading;
            let mut prev = vers(start, arc_r);
            for i in 1..=steps {
                let d = start + err * (i as f64 / steps as f64);
                let pt = vers(d, arc_r);
                p.line_segment([prev, pt], Stroke::new(2.0, theme::ACCENT.egui()));
                prev = pt;
            }
            // Repère cible sur l'arc.
            let _ = g;
            p.circle_filled(prev, 3.0, theme::ACCENT.egui());
        }
    }

    // Réticule central de verrouillage.
    if align.state == AlignmentState::Locked {
        p.circle_stroke(centre, 7.0, Stroke::new(1.5, theme::ACCENT.egui()));
        p.circle_filled(centre, 2.5, theme::ACCENT.egui());
    } else {
        p.circle_filled(centre, 2.5, theme::TEXT.egui());
    }

    // Interaction souris : cliquer/glisser sur le radar définit manuellement l'axe du dipôle.
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let dx = pos.x - centre.x;
        let dy = pos.y - centre.y;
        if dx * dx + dy * dy > 16.0 {
            let rad = dy.atan2(dx) + FRAC_PI_2;
            let deg = ((rad.rem_euclid(TAU)) as f64).to_degrees();
            return Some(deg);
        }
    }
    None
}

/// Trace une ligne pointillée simple dans egui.
fn draw_dashed_line(
    p: &egui::Painter,
    a: Pos2,
    b: Pos2,
    dash: f32,
    gap: f32,
    stroke: Stroke,
) {
    let delta = b - a;
    let len = delta.length();
    if len <= 1e-3 {
        return;
    }
    let dir = delta / len;
    let mut dist = 0.0;
    while dist < len {
        let end = (dist + dash).min(len);
        p.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += dash + gap;
    }
}

/// Courbe temps réel du SNR (12 dernières secondes) avec ligne de pic.
fn courbe_snr(ui: &mut egui::Ui, align: &AlignmentSnapshot, largeur: f32, hauteur: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(largeur, hauteur), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, theme::BACKGROUND.egui());
    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, theme::LINE.egui()),
        egui::StrokeKind::Inside,
    );

    if align.history.len() < 2 {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "En attente de mesure SNR…",
            FontId::new(10.0, FontFamily::Monospace),
            theme::MUTED.egui(),
        );
        return;
    }

    let max_snr = align.peak_snr_db.max(12.0) * 1.15;
    let y_of = |snr: f32| -> f32 {
        let norm = (snr / max_snr).clamp(0.0, 1.0);
        rect.bottom() - 4.0 - norm * (rect.height() - 8.0)
    };

    // Ligne horizontale du meilleur pic observé.
    let peak_y = y_of(align.peak_snr_db);
    draw_dashed_line(
        p,
        pos2(rect.left() + 2.0, peak_y),
        pos2(rect.right() - 2.0, peak_y),
        4.0,
        4.0,
        Stroke::new(1.0, theme::DECOR.egui()),
    );
    p.text(
        pos2(rect.right() - 4.0, (peak_y - 2.0).max(rect.top() + 9.0)),
        Align2::RIGHT_BOTTOM,
        format!("PIC +{:.1} dB", align.peak_snr_db),
        FontId::new(9.5, FontFamily::Monospace),
        theme::MUTED.egui(),
    );

    // Courbe SNR en direct.
    let n = align.history.len();
    let dx = (rect.width() - 8.0) / (n.saturating_sub(1).max(1) as f32);
    let mut prev: Option<Pos2> = None;
    for (i, &val) in align.history.iter().enumerate() {
        let pt = pos2(rect.left() + 4.0 + i as f32 * dx, y_of(val));
        if let Some(a) = prev {
            p.line_segment([a, pt], Stroke::new(1.5, theme::TEXT.egui()));
        }
        prev = Some(pt);
    }
    if let Some(last) = prev {
        p.circle_filled(last, 2.8, theme::ACCENT.egui());
    }
}

/// Panneau complet : alignement temps réel du dipôle RTL-SDR V4 + boussole + conseils.
pub fn panneau(app: &mut super::App, ui: &mut egui::Ui, station_id: Option<&str>) {
    let status = app.state.status();
    let freq_hz = status.as_ref().map(|s| s.frequency_hz).unwrap_or(0);
    let guide = app.state.antenna_guidance(station_id);
    let align = app.state.alignment_snapshot(station_id);
    let dipole = dipole_setup(freq_hz);

    style::panel().show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        // En-tête : titre, badge d'état Starlink et boutons d'action.
        ui.horizontal(|ui| {
            style::caption(ui, "Alignement dipôle RTL-SDR V4");
            ui.add_space(10.0);

            // Badge d'état en direct.
            let locked = align.state == AlignmentState::Locked;
            let badge_fill = if locked {
                theme::ACCENT.egui()
            } else {
                theme::SURFACE.egui()
            };
            let badge_fg = if locked {
                theme::BACKGROUND.egui()
            } else {
                theme::TEXT_SOFT.egui()
            };
            egui::Frame::NONE
                .fill(badge_fill)
                .stroke(Stroke::new(1.0, theme::BORDER.egui()))
                .inner_margin(egui::Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(align.state.label())
                            .size(10.5)
                            .color(badge_fg),
                    );
                });

            if align.heading_from_sensor {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("● BOUSSOLE MOBILE")
                        .size(10.5)
                        .color(theme::ACCENT.egui()),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.state.is_locating() {
                    ui.label(
                        RichText::new("Localisation…")
                            .size(11.0)
                            .color(theme::MUTED.egui()),
                    );
                } else {
                    let libellé = if app.state.settings.position.is_some() {
                        "Actualiser position"
                    } else {
                        "Me localiser"
                    };
                    if ui.button(libellé).clicked() {
                        app.state.locate();
                    }
                }
                if align.state != AlignmentState::Waiting && ui.button("Réinitialiser pic").clicked() {
                    app.state.alignment.reset_peak();
                }
                if align.heading_deg.is_some()
                    && !align.heading_from_sensor
                    && ui.button("Effacer angle").clicked()
                {
                    app.state.alignment.set_heading(None, false);
                }
            });
        });

        ui.add_space(8.0);

        ui.horizontal_top(|ui| {
            // Colonne gauche : radar Starlink interactif.
            ui.vertical(|ui| {
                if let Some(new_deg) = radar_alignement(ui, guide.as_ref(), &align, 152.0) {
                    app.state.alignment.set_heading(Some(new_deg), false);
                }
                ui.add_space(2.0);
                let legende = if let Some(h) = align.heading_deg {
                    format!("Dipôle : {:.0}° (glisser)", h)
                } else {
                    "Glisser pour tourner".to_string()
                };
                ui.label(RichText::new(legende).size(10.0).color(theme::MUTED.egui()));
            });

            ui.add_space(16.0);

            // Colonne droite : consigne en direct, métriques, courbe SNR et conseils V4.
            ui.vertical(|ui| {
                // Consigne principale style Starlink.
                ui.label(
                    RichText::new(&align.instruction)
                        .size(13.5)
                        .color(theme::ACCENT.egui()),
                );
                ui.add_space(6.0);

                // Barre de métriques RF en direct.
                if align.state != AlignmentState::Waiting {
                    ui.horizontal_wrapped(|ui| {
                        let metric = |ui: &mut egui::Ui, k: &str, v: String, bright: bool| {
                            ui.label(RichText::new(k).size(10.5).color(theme::MUTED.egui()));
                            ui.label(
                                RichText::new(v)
                                    .size(12.0)
                                    .color(if bright {
                                        theme::ACCENT.egui()
                                    } else {
                                        theme::TEXT.egui()
                                    }),
                            );
                            ui.add_space(10.0);
                        };
                        metric(ui, "SNR", format!("+{:.1} dB", align.snr_db), true);
                        metric(ui, "PIC", format!("+{:.1} dB", align.peak_snr_db), false);
                        metric(ui, "BRUIT", format!("{:.0} dB", align.noise_floor_db), false);
                        metric(
                            ui,
                            "QUALITÉ",
                            format!("{} %", align.quality_pct),
                            align.quality_pct >= 88,
                        );
                        if let Some(err) = align.angular_error_deg {
                            metric(
                                ui,
                                "ÉCART",
                                format!("{:+.0}°", err),
                                err.abs() <= 8.0,
                            );
                        }
                    });
                    ui.add_space(6.0);

                    let largeur = ui.available_width().clamp(220.0, 560.0);
                    courbe_snr(ui, &align, largeur, 48.0);
                    ui.add_space(6.0);
                }

                // Conseil physique RTL-SDR Blog V4.
                ui.label(
                    RichText::new(format!("━ {}", dipole.summary))
                        .size(11.5)
                        .color(theme::TEXT.egui()),
                );

                // Direction géographique (si localisé) ou invitation.
                if let (Some(pos), Some(g)) = (&app.state.settings.position, &guide) {
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(format!(
                            "→ {} → {} ({} · {:.0}° · {} km) · axe dipôle : {}",
                            pos.label,
                            g.transmitter_label,
                            g.direction,
                            g.bearing_deg,
                            format::khz(g.distance_km.round() as u32),
                            g.wire_axis_label
                        ))
                        .size(11.5)
                        .color(theme::TEXT_SOFT.egui()),
                    );
                } else {
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(
                            "Cliquez sur « Me localiser » pour afficher aussi l'azimut \
                             théorique de l'émetteur sur le radar.",
                        )
                        .size(11.5)
                        .color(theme::MUTED.egui()),
                    );
                }

                // Lien vers la boussole mobile temps réel (via le serveur web intégré).
                #[cfg(feature = "server")]
                {
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        if let Some(handle) = &app.serveur.handle {
                            let url = format!("{}antenne", handle.url());
                            ui.label(
                                RichText::new(format!("Boussole téléphone : {url}"))
                                    .size(11.0)
                                    .color(theme::TEXT_SOFT.egui()),
                            );
                            if ui.small_button("Copier").clicked() {
                                ui.ctx().copy_text(url);
                                app.state.message = "lien de la boussole mobile copié".into();
                            }
                        } else {
                            ui.label(
                                RichText::new(
                                    "Astuce : lancez le serveur web pour utiliser la boussole de votre téléphone.",
                                )
                                .size(11.0)
                                .color(theme::MUTED.egui()),
                            );
                            if ui.small_button("Ouvrir Serveur").clicked() {
                                app.page = super::Page::Serveur;
                            }
                        }
                    });
                }
            });
        });
    });
}
