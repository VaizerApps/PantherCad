//! Dimension properties editor opened by double-clicking a dimension.

use crate::CadApp;
use cadcraft_doc::{EntityKind, Handle};
use serde_json::json;

#[derive(Clone, Default, PartialEq)]
struct Values {
    prefix: String,
    suffix: String,
    text: String,
    text_mode: usize,
    mode: usize,
    upper: f64,
    lower: f64,
    symmetric: f64,
    decimals: u8,
    scale: f64,
}

#[derive(Clone, Default)]
struct State {
    uid: u64,
    values: Values,
    original: Values,
    message: String,
    pass: u64,
}

fn initial(app: &CadApp, hex: &str) -> Option<State> {
    let h = Handle::parse_hex(hex)?;
    let uid = app.session.state().ok()?.uid;
    let doc = app.session.doc().ok()?;
    let entity = doc.entity(h)?;

    let EntityKind::Dimension(dm) = &entity.kind else {
        return None;
    };

    let style = doc.dim_style(&dm.style)
        .cloned()
        .unwrap_or_default()
        .with_overrides(&dm.overrides);

    let (prefix, suffix) =
        cadcraft_engine::properties::split_post(&style.post);

    let mode = if style.limits {
        3
    } else if !style.tolerance {
        0
    } else if style.tol_plus >= 0.0
        && (style.tol_plus - style.tol_minus).abs() < 1e-12
    {
        1
    } else {
        2
    };

    let values = Values {
        prefix,
        suffix,
        text: dm.nominal.clone()
            .unwrap_or_else(|| dm.text.clone()),
        text_mode: if dm.nominal.is_some() {
            1
        } else if dm.text.is_empty() || dm.text == "<>" {
            0
        } else {
            2
        },
        mode,
        upper: style.tol_plus,
        lower: -style.tol_minus,
        symmetric: style.tol_plus.abs(),
        decimals: style.tol_decimals as u8,
        scale: style.tol_scale,
    };

    Some(State {
        uid,
        original: values.clone(),
        values,
        message: String::new(),
        pass: 0,
    })
}

pub fn dialog(
    app: &mut CadApp,
    ctx: &egui::Context,
    spec: &str,
    open: &mut bool,
) {
    let hex = spec.strip_prefix("dimedit:").unwrap_or_default();
    let sid = egui::Id::unique("dimension_editor").with(hex);
    let pass = ctx.cumulative_pass_nr();

    let cached: Option<State> = ctx.data_mut(|d| d.get_temp(sid));

    let Some(mut st) = cached
        .filter(|s| s.pass.saturating_add(1) >= pass)
        .or_else(|| initial(app, hex))
    else {
        *open = false;
        return;
    };

    st.pass = pass;

    let mut keep = *open;
    let mut commit = false;
    let mut cancel = false;

    let tr = crate::i18n::t;

    egui::Window::new(tr("Edit Dimension"))
        .id(sid)
        .open(&mut keep)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            let v = &mut st.values;

            ui.label(format!("{}: {}", tr("Dimension"), hex));
            ui.separator();

            egui::Grid::new("dimension_editor_fields")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label(tr("Prefix:"));

                    egui::ComboBox::from_id_salt("prefix")
                        .selected_text(match v.prefix.as_str() {
                            "" => tr("No prefix"),
                            "%%c" => "⌀",
                            "S%%c" => "S⌀",
                            "%%p" => "±",
                            other => other,
                        })
                        .show_ui(ui, |ui| {
                            for (label, value) in [
                                ("No prefix", ""),
                                ("⌀ – Diameter", "%%c"),
                                ("R – Radius", "R"),
                                ("S⌀ – Spherical diameter", "S%%c"),
                                ("SR – Spherical radius", "SR"),
                                ("M – Metric thread", "M"),
                                ("□ – Square", "□"),
                                ("± – Plus-minus", "%%p"),
                                ("≈ – Approximate", "≈"),
                                ("≠ – Not equal", "≠"),
                                ("Δ – Difference", "Δ"),
                            ] {
                                ui.selectable_value(
                                    &mut v.prefix,
                                    value.to_string(),
                                    tr(label),
                                );
                            }
                        });

                    ui.end_row();

                    ui.label(tr("Dimension text mode"));
                    let text_modes = [
                        "Automatic", "Custom nominal", "Custom text"
                    ];

                    egui::ComboBox::from_id_salt("dimension_text_mode")
                        .selected_text(tr(text_modes[v.text_mode]))
                        .show_ui(ui, |ui| {
                            for (i, label) in text_modes.iter().enumerate() {
                                ui.selectable_value(
                                    &mut v.text_mode, i, tr(label)
                                );
                            }
                        });
                    ui.end_row();

                    let text_label = ui.label(tr("Dimension text:"));
                    ui.add_enabled(
                        v.text_mode != 0,
                        egui::TextEdit::singleline(&mut v.text)
                            .desired_width(200.0)
                    ).labelled_by(text_label.id);
                    ui.end_row();

                    let suffix_label = ui.label(tr("Suffix:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut v.suffix)
                            .desired_width(200.0)
                    ).labelled_by(suffix_label.id);
                    ui.end_row();

                    ui.label(tr("Tolerance method"));

                    let modes = [
                        "None", "Symmetric", "Deviation", "Limits"
                    ];

                    egui::ComboBox::from_id_salt("tolerance_mode")
                        .selected_text(tr(modes[v.mode]))
                        .show_ui(ui, |ui| {
                            for (i, label) in modes.iter().enumerate() {
                                ui.selectable_value(
                                    &mut v.mode, i, tr(label)
                                );
                            }
                        });

                    ui.end_row();

                    if v.mode == 1 {
                        ui.label(tr("Tolerance (±)"));
                        ui.add(
                            egui::DragValue::new(&mut v.symmetric)
                                .custom_parser(|text| {
                                    text.trim()
                                        .replace(',', ".")
                                        .parse::<f64>()
                                        .ok()
                                        .filter(|v| v.is_finite())
                                })
                                .speed(0.001)
                                .range(0.0..=f64::MAX)
                                .max_decimals(8)
                        );
                        ui.end_row();
                    }

                    if v.mode == 2 || v.mode == 3 {
                        ui.label(tr("Upper deviation"));
                        ui.add(
                            egui::DragValue::new(&mut v.upper)
                                .custom_parser(|text| {
                                    text.trim()
                                        .replace(',', ".")
                                        .parse::<f64>()
                                        .ok()
                                        .filter(|v| v.is_finite())
                                })
                                .speed(0.001)
                                .max_decimals(8)
                        );
                        ui.end_row();

                        ui.label(tr("Lower deviation"));
                        ui.add(
                            egui::DragValue::new(&mut v.lower)
                                .custom_parser(|text| {
                                    text.trim()
                                        .replace(',', ".")
                                        .parse::<f64>()
                                        .ok()
                                        .filter(|v| v.is_finite())
                                })
                                .speed(0.001)
                                .max_decimals(8)
                        );
                        ui.end_row();
                    }

                    if v.mode != 0 {
                        ui.label(tr("Tolerance precision"));
                        ui.add(
                            egui::DragValue::new(&mut v.decimals)
                                .range(0..=8)
                        );
                        ui.end_row();

                        ui.label(tr("Tolerance height"));
                        ui.add(
                            egui::DragValue::new(&mut v.scale)
                                .custom_parser(|text| {
                                    text.trim()
                                        .replace(',', ".")
                                        .parse::<f64>()
                                        .ok()
                                        .filter(|v| v.is_finite())
                                })
                                .speed(0.05)
                                .range(0.01..=100.0)
                                .max_decimals(3)
                        );
                        ui.end_row();
                    }
                });

            ui.separator();
            ui.label(tr("Preview"));
            dimension_preview(ui, app, hex, v);
            ui.separator();

            ui.horizontal(|ui| {
                if ui.button(tr("OK")).clicked() {
                    commit = true;
                }
                if ui.button(tr("Cancel")).clicked() {
                    cancel = true;
                }
            });

            if !st.message.is_empty() {
                ui.label(&st.message);
            }
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        cancel = true;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
        commit = true;
    }

    if cancel {
        keep = false;
        commit = false;
    }

    if commit {
        let valid_nominal = st.values.text.len() <= 128
            && st.values.text.trim().replace(',', ".")
                .parse::<f64>().is_ok_and(|v| v.is_finite());

        if st.values.text_mode == 1 && !valid_nominal {
            st.message = tr("Enter a valid nominal value.").to_string();
        } else if app.session.state().map(|s| s.uid).ok() != Some(st.uid) {
            st.message = tr(
                "The drawing changed. Close the window and open it again."
            ).to_string();
        } else if st.values == st.original {
            keep = false;
        } else {
            let v = &st.values;
            let mut params = json!({"handles": [hex]});

            if v.prefix != st.original.prefix {
                params["prefix"] = json!(v.prefix);
            }

            if v.suffix != st.original.suffix {
                params["suffix"] = json!(v.suffix);
            }

            if v.text != st.original.text
                || v.text_mode != st.original.text_mode
            {
                match v.text_mode {
                    1 => {
                        params["nominal"] = json!(v.text.trim());
                    }
                    2 => {
                        params["textOverride"] = json!(v.text);
                    }
                    _ => {
                        params["textOverride"] = json!("");
                    }
                }
            }

            if v.mode != st.original.mode
                || v.upper != st.original.upper
                || v.lower != st.original.lower
                || v.symmetric != st.original.symmetric
                || v.decimals != st.original.decimals
                || v.scale != st.original.scale
            {
                let (upper, lower) = if v.mode == 1 {
                    (v.symmetric.abs(), v.symmetric.abs())
                } else {
                    (v.upper, -v.lower)
                };

                params["tolerance"] = json!(v.mode == 1 || v.mode == 2);
                params["limits"] = json!(v.mode == 3);
                params["tolPlus"] = json!(upper);
                params["tolMinus"] = json!(lower);
                params["tolDecimals"] = json!(v.decimals);
                params["tolScale"] = json!(v.scale);
            }

            match app.run("properties.set", params) {
                Ok(_) => keep = false,
                Err(e) => st.message = e,
            }
        }
    }

    *open = keep;

    if keep {
        ctx.data_mut(|d| d.insert_temp(sid, st));
    } else {
        ctx.data_mut(|d| d.remove_temp::<State>(sid));
    }
}


fn dimension_preview(
    ui: &mut egui::Ui,
    app: &CadApp,
    hex: &str,
    v: &Values,
) {
    use std::hash::{Hash, Hasher};

    let size = egui::vec2(390.0, 170.0);
    let bg = crate::theme::Tokens::get().canvas;

    let Some(h) = Handle::parse_hex(hex) else {
        return;
    };

    let Ok(doc) = app.session.doc() else {
        return;
    };

    let Some(entity) = doc.entity(h) else {
        return;
    };

    let EntityKind::Dimension(dm) = &entity.kind else {
        return;
    };

    let mut style = doc.dim_style(&dm.style)
        .cloned()
        .unwrap_or_default()
        .with_overrides(&dm.overrides);

    style.post = cadcraft_engine::properties::join_post(
        &v.prefix, &v.suffix
    );

    style.tolerance = v.mode == 1 || v.mode == 2;
    style.limits = v.mode == 3;

    if v.mode == 1 {
        style.tol_plus = v.symmetric.abs();
        style.tol_minus = v.symmetric.abs();
    } else {
        style.tol_plus = v.upper;
        style.tol_minus = -v.lower;
    }

    style.tol_decimals = v.decimals as _;
    style.tol_scale = v.scale;

    let mut dimension = dm.clone();
    dimension.nominal = if v.text_mode == 1 {
        Some(v.text.trim().to_string())
    } else {
        None
    };
    dimension.text = if v.text_mode == 2 {
        v.text.clone()
    } else {
        String::new()
    };
    dimension.style = "Preview".into();
    dimension.overrides.clear();
    dimension.block = None;
    dimension.assoc.clear();

    let mut hasher = std::hash::DefaultHasher::new();

    serde_json::to_string(&style)
        .unwrap_or_default()
        .hash(&mut hasher);

    serde_json::to_string(&dimension)
        .unwrap_or_default()
        .hash(&mut hasher);

    serde_json::to_string(&doc.text_styles)
        .unwrap_or_default()
        .hash(&mut hasher);

    bg.to_array().hash(&mut hasher);

    let key = hasher.finish();
    let id = ui.scope_id().with("dimension_preview_texture");

    let cached = ui.data(|m| {
        m.get_temp::<(u64, egui::TextureHandle)>(id)
    })
    .filter(|(k, _)| *k == key)
    .map(|(_, t)| t);

    let texture = cached.or_else(|| {
        let mut session = cadcraft_engine::Session::new();

        {
            let preview = session.doc_mut().ok()?;

            preview.text_styles.clone_from(&doc.text_styles);
            preview.linetypes.clone_from(&doc.linetypes);

            style.name = "Preview".into();
            preview.dim_styles = vec![style].into();
            preview.header.set_str("DIMSTYLE", "Preview");
            preview.sync_dim_vars();

            preview.add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Dimension(dimension),
            ).ok()?;
        }

        let preview = session.doc().ok()?;

        let list = cadcraft_engine::render::build(
            preview,
            &cadcraft_doc::Space::Model,
            &cadcraft_engine::render::Options::default(),
        );

        let view = cadcraft_engine::render::raster::View::fit(
            &list.bounds, 780, 340, 0.10
        );

        let background =
            cadcraft_color::Rgb(bg.r(), bg.g(), bg.b());

        let png = cadcraft_engine::render::raster::render_png(
            &list,
            &view,
            &cadcraft_engine::render::raster::RasterOptions {
                background,
                ..Default::default()
            },
        )?;

        let img = image::load_from_memory(&png)
            .ok()?
            .to_rgba8();

        let color_image =
            egui::ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            );

        let texture = ui.ctx().load_texture(
            "dimension_editor_preview",
            color_image,
            egui::TextureOptions::LINEAR,
        );

        ui.data_mut(|m| {
            m.insert_temp(id, (key, texture.clone()))
        });

        Some(texture)
    });

    if let Some(texture) = texture {
        ui.image((texture.id(), size));
    } else {
        ui.allocate_space(size);
    }
}
