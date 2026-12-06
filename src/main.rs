#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Facturalo: control de facturas por cobrar con vencimiento, abonos, adjuntos y saldo por cliente.

mod csvx;
mod dinero;
mod logica;

use chrono::NaiveDate;
use comun::{eframe, egui, ic, icono, Aviso, Idioma, Marca, Paleta};
use dinero::Moneda;
use egui::{Align, Color32, CornerRadius, Key, Layout, Margin, RichText, Sense, vec2};
use egui_extras::{Column, TableBuilder};
use logica::{Datos, Err as E, Estado, Factura, FiltroEstado, Orden};
use std::path::{Path, PathBuf};

const MARCA: Marca = Marca { nombre: "Facturalo", id: "facturalo", acento_claro: "#1e3a8a", acento_oscuro: "#93c5fd", icono_png: include_bytes!("../assets/icon.png") };
const ARCHIVO: &str = "datos.json";

#[derive(PartialEq, Clone, Copy)]
enum Vista {
    Panel,
    Facturas,
    Ajustes,
}

#[derive(PartialEq, Clone, Copy)]
enum Lateral {
    Nada,
    Nueva,
    Factura(u64),
}

#[derive(Default, Clone)]
struct Form {
    cliente: String,
    numero: String,
    fecha: String,
    vencimiento: String,
    valor: String,
    categoria: String,
    descripcion: String,
}

enum Confirma {
    Borrar(u64),
    Copia(Box<Datos>),
    Csv(String),
}

struct App {
    datos: Datos,
    idioma: Idioma,
    vista: Vista,
    lateral: Lateral,
    form: Form,
    pendiente: Option<PathBuf>,
    ab_monto: String,
    ab_fecha: String,
    ab_nota: String,
    busqueda: String,
    est: FiltroEstado,
    cliente: String,
    orden: Orden,
    foco_busqueda: bool,
    confirma: Option<Confirma>,
    aviso: Aviso,
    sucio: bool,
    hoy: NaiveDate,
}

fn carpeta_adjuntos() -> PathBuf {
    let d = comun::ruta_datos(MARCA.id, "adjuntos");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn leer_texto(ruta: &Path) -> std::io::Result<String> {
    let b = std::fs::read(ruta)?;
    Ok(String::from_utf8(b.clone()).unwrap_or_else(|_| b.iter().map(|&x| x as char).collect()))
}

/// Copia el archivo a la carpeta de adjuntos con un nombre que no choca; devuelve el nombre guardado.
fn copiar_adjunto(origen: &Path) -> std::io::Result<String> {
    let base = origen.file_name().map(|n| n.to_string_lossy().replace(['/', '\\', ':'], "_")).unwrap_or_else(|| "file".into());
    let sello = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let nombre = format!("{sello}-{base}");
    std::fs::copy(origen, carpeta_adjuntos().join(&nombre))?;
    Ok(nombre)
}

fn es_adjuntable(p: &Path) -> bool {
    p.extension().is_some_and(|e| ["png", "jpg", "jpeg", "webp", "gif", "bmp", "pdf"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

impl App {
    fn new() -> Self {
        let captura = comun::captura_activa();
        let datos: Datos = if captura { Datos::default() } else { comun::cargar(MARCA.id, ARCHIVO) };
        let idioma = if captura { comun::idioma_inicial() } else { datos.idioma.unwrap_or_else(comun::idioma_inicial) };
        let hoy = logica::hoy();
        let mut a = Self {
            datos,
            idioma,
            vista: Vista::Panel,
            lateral: Lateral::Nada,
            form: Form::default(),
            pendiente: None,
            ab_monto: String::new(),
            ab_fecha: logica::fecha_str(hoy),
            ab_nota: String::new(),
            busqueda: String::new(),
            est: FiltroEstado::Todas,
            cliente: String::new(),
            orden: Orden::Vencimiento,
            foco_busqueda: false,
            confirma: None,
            aviso: Aviso::default(),
            sucio: false,
            hoy,
        };
        if captura {
            a.datos = Datos::ejemplo(idioma);
            let id = a.datos.facturas.first().map(|f| f.id);
            match comun::vista_captura().as_deref() {
                Some("facturas") => a.vista = Vista::Facturas,
                Some("factura") => {
                    a.vista = Vista::Facturas;
                    if let Some(id) = id {
                        a.abrir(id);
                    }
                }
                Some("nueva") => {
                    a.vista = Vista::Facturas;
                    a.nueva();
                }
                Some("ajustes") => a.vista = Vista::Ajustes,
                _ => {}
            }
        }
        a
    }

    fn t<'a>(&self, en: &'a str, es: &'a str) -> &'a str {
        self.idioma.t(en, es)
    }
    fn m(&self) -> Moneda {
        self.datos.moneda
    }

    fn abrir(&mut self, id: u64) {
        if let Some(f) = self.datos.factura(id) {
            self.form = Form { cliente: f.cliente.clone(), numero: f.numero.clone(), fecha: f.fecha.clone(), vencimiento: f.vencimiento.clone(), valor: self.m().plano(f.valor), categoria: f.categoria.clone(), descripcion: f.descripcion.clone() };
            self.pendiente = None;
            self.ab_monto = self.m().plano(f.saldo());
            self.lateral = Lateral::Factura(id);
        }
    }

    fn nueva(&mut self) {
        self.vista = Vista::Facturas;
        self.form = Form { fecha: logica::fecha_str(self.hoy), vencimiento: logica::fecha_str(self.hoy + chrono::Duration::days(30)), ..Default::default() };
        self.pendiente = None;
        self.lateral = Lateral::Nueva;
    }

    fn fallo(&mut self, e: E) {
        let m = self.m();
        let s = match e {
            E::Cliente => self.t("Enter the customer.", "Escribe el cliente.").into(),
            E::Valor => self.t("Enter an amount greater than zero.", "Escribe un valor mayor que cero.").into(),
            E::FechaFactura => self.t("Invoice date must be YYYY-MM-DD.", "La fecha debe ser AAAA-MM-DD.").into(),
            E::FechaVence => self.t("Due date must be YYYY-MM-DD.", "El vencimiento debe ser AAAA-MM-DD.").into(),
            E::Orden => self.t("The due date is before the invoice date.", "El vencimiento es anterior a la fecha de la factura.").into(),
            E::NumeroRepetido => self.t("That customer already has an invoice with this number.", "Ese cliente ya tiene una factura con ese número.").into(),
            E::NoExiste => self.t("That invoice no longer exists.", "Esa factura ya no existe.").into(),
            E::AbonoInvalido => self.t("Enter a valid amount and date (YYYY-MM-DD).", "Escribe un monto y una fecha (AAAA-MM-DD) válidos.").into(),
            E::Excede { saldo } => format!("{} {}", self.t("Limit exceeded. Balance/paid:", "Excede el límite. Saldo/abonado:"), m.fmt(saldo)),
        };
        self.aviso.error(s);
    }

    fn leer_form(&self) -> Option<Factura> {
        let f = &self.form;
        Some(Factura { cliente: f.cliente.clone(), numero: f.numero.clone(), fecha: f.fecha.clone(), vencimiento: f.vencimiento.clone(), valor: self.m().parse(&f.valor)?, categoria: f.categoria.clone(), descripcion: f.descripcion.clone(), ..Default::default() })
    }

    fn guardar_form(&mut self) {
        let Some(fac) = self.leer_form() else { return self.fallo(E::Valor) };
        match self.lateral {
            Lateral::Nueva => match self.datos.crear(fac) {
                Ok(id) => {
                    if let Some(p) = self.pendiente.take() {
                        self.adjuntar(id, &p);
                    }
                    self.sucio = true;
                    self.aviso.ok(self.t("Invoice saved.", "Factura guardada.").to_string());
                    self.abrir(id);
                }
                Err(e) => self.fallo(e),
            },
            Lateral::Factura(id) => match self.datos.editar(id, fac) {
                Ok(()) => {
                    self.sucio = true;
                    self.aviso.ok(self.t("Saved.", "Guardado.").to_string());
                }
                Err(e) => self.fallo(e),
            },
            Lateral::Nada => {}
        }
    }

    fn adjuntar(&mut self, id: u64, origen: &Path) {
        if !es_adjuntable(origen) {
            let m = self.t("Only images (png, jpg, webp, gif, bmp) and PDF files can be attached.", "Solo se pueden adjuntar imágenes (png, jpg, webp, gif, bmp) y PDF.").to_string();
            return self.aviso.error(m);
        }
        match copiar_adjunto(origen) {
            Ok(n) => {
                if let Some(f) = self.datos.facturas.iter_mut().find(|f| f.id == id) {
                    f.adjunto = Some(n);
                }
                self.sucio = true;
                self.aviso.ok(self.t("Attachment saved.", "Adjunto guardado.").to_string());
            }
            Err(e) => {
                let m = format!("{}: {e}", self.t("Could not copy the file", "No se pudo copiar el archivo"));
                self.aviso.error(m)
            }
        }
    }

    fn soltar(&mut self, p: PathBuf) {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
            if let Ok(s) = leer_texto(&p) {
                self.confirma = Some(Confirma::Csv(s));
            }
            return;
        }
        match self.lateral {
            Lateral::Factura(id) => self.adjuntar(id, &p),
            _ => {
                if self.lateral == Lateral::Nada {
                    self.nueva();
                }
                if es_adjuntable(&p) {
                    self.pendiente = Some(p);
                } else {
                    let m = self.t("Only images and PDF files can be attached.", "Solo se pueden adjuntar imágenes y PDF.").to_string();
                    self.aviso.error(m);
                }
            }
        }
    }

    fn exportar(&mut self, nombre: &str, ext: &str, contenido: String) {
        let Some(ruta) = rfd::FileDialog::new().add_filter(ext, &[ext.to_lowercase().as_str()]).set_file_name(nombre).save_file() else { return };
        match std::fs::write(&ruta, contenido) {
            Ok(()) => {
                let m = format!("{} {}", self.t("Saved to", "Guardado en"), ruta.display());
                self.aviso.ok(m)
            }
            Err(e) => {
                let m = format!("{}: {e}", self.t("Could not save", "No se pudo guardar"));
                self.aviso.error(m)
            }
        }
    }

    // ---- Interfaz ----

    fn chip(&self, ui: &mut egui::Ui, texto: &str, c: Color32) {
        egui::Frame::new().fill(c.gamma_multiply(0.16)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(texto).small().strong().color(c)).selectable(false));
        });
    }

    fn nombre_estado(&self, e: Estado) -> &'static str {
        match e {
            Estado::Pendiente => self.t("Pending", "Pendiente"),
            Estado::Pagada => self.t("Paid", "Pagada"),
            Estado::Vencida => self.t("Overdue", "Vencida"),
        }
    }

    fn color_estado(p: &Paleta, e: Estado) -> Color32 {
        match e {
            Estado::Pendiente => p.aviso,
            Estado::Pagada => p.exito,
            Estado::Vencida => p.peligro,
        }
    }

    fn barra(&mut self, ui: &mut egui::Ui, p: &Paleta) {
        egui::Panel::top("barra").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(MARCA.nombre).heading().color(p.acento));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.idioma.selector(ui) {
                        self.datos.idioma = Some(self.idioma);
                        self.sucio = true;
                    }
                    let tip = self.t("Settings and data", "Ajustes y datos");
                    if ui.selectable_label(self.vista == Vista::Ajustes, icono(ic::AJUSTES, 18.0)).on_hover_text(tip).clicked() {
                        self.vista = Vista::Ajustes;
                    }
                });
            });
            ui.horizontal(|ui| {
                for (v, n) in [(Vista::Panel, self.t("Dashboard", "Panel")), (Vista::Facturas, self.t("Invoices", "Facturas"))] {
                    if ui.selectable_label(self.vista == v, n).clicked() {
                        self.vista = v;
                        if v == Vista::Facturas {
                            self.foco_busqueda = true;
                        }
                    }
                }
            });
        });
    }

    fn panel(&mut self, ui: &mut egui::Ui, p: &Paleta) {
        let m = self.m();
        let mes = logica::fecha_str(self.hoy)[..7].to_string();
        if self.datos.facturas.is_empty() {
            let (a, b, c) = (self.t("No invoices yet", "Aún no hay facturas").to_string(), self.t("Register an invoice, or drop an image or PDF on the window.", "Registra una factura o suelta una imagen o PDF en la ventana.").to_string(), self.t("New invoice", "Nueva factura").to_string());
            if comun::vacio(ui, ic::ARCHIVO, &a, &b, &c) {
                self.nueva();
            }
            return;
        }
        let hoy = self.hoy;
        let items = [
            (self.t("To collect", "Por cobrar").to_string(), m.fmt(self.datos.por_cobrar()), format!("{} {}", self.datos.cuenta(Estado::Pendiente, hoy) + self.datos.cuenta(Estado::Vencida, hoy), self.t("open invoices", "facturas abiertas")), p.texto),
            (self.t("Collected this month", "Cobrado del mes").to_string(), m.fmt(self.datos.cobrado_mes(&mes)), format!("{} {}", self.t("Invoiced:", "Facturado:"), m.fmt(self.datos.facturado_mes(&mes))), p.exito),
            (self.t("Overdue", "Vencido").to_string(), m.fmt(self.datos.vencido(hoy)), format!("{} {}", self.datos.cuenta(Estado::Vencida, hoy), self.t("invoices", "facturas")), p.peligro),
        ];
        let mut ir = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let cols = if ui.available_width() >= 700.0 { 3 } else { 1 };
            for fila in items.chunks(cols) {
                ui.columns(cols, |c| {
                    for (i, (t, v, n, col)) in fila.iter().enumerate() {
                        comun::tarjeta(&mut c[i], |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(egui::Label::new(RichText::new(t).small().color(p.texto2)).truncate());
                            ui.add(egui::Label::new(RichText::new(v).size(24.0).strong().color(*col)).truncate());
                            ui.add(egui::Label::new(RichText::new(n).small().color(p.texto2)).truncate());
                        });
                    }
                });
                ui.add_space(4.0);
            }
            comun::tarjeta(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(self.t("Balance by customer", "Saldo por cliente")).strong());
                let lista = self.datos.saldo_por_cliente();
                if lista.is_empty() {
                    ui.label(RichText::new(self.t("Everything is paid.", "Todo está pagado.")).color(p.texto2));
                }
                for (c, s, n) in lista {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(m.fmt(s)).strong());
                            ui.label(RichText::new(format!("{n} {}", self.t("inv.", "fact."))).small().color(p.texto2));
                            if ui.add(egui::Label::new(&c).truncate().sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                ir = Some(c.clone());
                            }
                        });
                    });
                }
            });
        });
        if let Some(c) = ir {
            self.cliente = c;
            self.est = FiltroEstado::Todas;
            self.vista = Vista::Facturas;
        }
    }

    fn lista(&mut self, ui: &mut egui::Ui, p: &Paleta, ancho_central: f32) {
        let m = self.m();
        ui.horizontal_wrapped(|ui| {
            ui.label(icono(ic::BUSCAR, 16.0).color(p.texto2));
            let hint = self.t("Search customer, number…", "Buscar cliente, número…");
            let r = ui.add(egui::TextEdit::singleline(&mut self.busqueda).hint_text(hint).desired_width(190.0));
            if self.foco_busqueda {
                r.request_focus();
                self.foco_busqueda = false;
            }
            let nombres = [(FiltroEstado::Todas, self.t("All", "Todas")), (FiltroEstado::Pendiente, self.t("Pending", "Pendientes")), (FiltroEstado::Vencida, self.t("Overdue", "Vencidas")), (FiltroEstado::Pagada, self.t("Paid", "Pagadas"))];
            egui::ComboBox::from_id_salt("est").selected_text(nombres.iter().find(|x| x.0 == self.est).map(|x| x.1).unwrap_or("")).show_ui(ui, |ui| {
                for (e, n) in nombres {
                    ui.selectable_value(&mut self.est, e, n);
                }
            });
            let todos = self.t("All customers", "Todos los clientes").to_string();
            let clientes = self.datos.clientes();
            egui::ComboBox::from_id_salt("cli").selected_text(if self.cliente.is_empty() { todos.clone() } else { self.cliente.clone() }).width(140.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.cliente, String::new(), todos);
                for c in clientes {
                    ui.selectable_value(&mut self.cliente, c.clone(), c);
                }
            });
            let ordenes = [(Orden::Vencimiento, self.t("By due date", "Por vencimiento")), (Orden::Reciente, self.t("Newest", "Más recientes")), (Orden::ValorDesc, self.t("Highest amount", "Mayor valor")), (Orden::Cliente, self.t("By customer", "Por cliente"))];
            egui::ComboBox::from_id_salt("ord").selected_text(ordenes.iter().find(|x| x.0 == self.orden).map(|x| x.1).unwrap_or("")).show_ui(ui, |ui| {
                for (e, n) in ordenes {
                    ui.selectable_value(&mut self.orden, e, n);
                }
            });
            let et = self.t("New invoice", "Nueva factura");
            let click = if self.lateral == Lateral::Nada { comun::boton_primario(ui, et).clicked() } else { ui.button(et).clicked() };
            if click {
                self.nueva();
            }
        });
        if self.datos.facturas.is_empty() {
            let (a, b, c) = (self.t("No invoices yet", "Aún no hay facturas").to_string(), self.t("Drop an image or PDF here, or add one.", "Suelta una imagen o PDF aquí, o agrega una.").to_string(), self.t("New invoice", "Nueva factura").to_string());
            if comun::vacio(ui, ic::ARCHIVO, &a, &b, &c) {
                self.nueva();
            }
            return;
        }
        let idx = self.datos.filtrar(&self.busqueda, self.est, &self.cliente, self.orden, self.hoy);
        if idx.is_empty() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(self.t("No invoice matches the filters.", "Ninguna factura coincide con los filtros.")).color(p.texto2)));
            return;
        }
        let ancha = ancho_central >= 760.0;
        let sel = if let Lateral::Factura(id) = self.lateral { Some(id) } else { None };
        let mut clic = None;
        let this = &*self;
        let idioma = this.idioma;
        let hoy = this.hoy;
        let mut t = TableBuilder::new(ui).striped(true).sense(Sense::click()).cell_layout(Layout::left_to_right(Align::Center)).column(Column::remainder().at_least(110.0).clip(true));
        if ancha {
            t = t.column(Column::exact(90.0).clip(true)).column(Column::exact(96.0));
        }
        t = t.column(Column::exact(110.0)).column(Column::exact(90.0));
        t.header(26.0, |mut h| {
            let mut c = |s: &str| {
                h.col(|ui| {
                    ui.label(RichText::new(s.to_uppercase()).small().strong().color(p.texto2));
                });
            };
            c(idioma.t("Customer", "Cliente"));
            if ancha {
                c(idioma.t("Number", "Número"));
                c(idioma.t("Due", "Vence"));
            }
            c(idioma.t("Balance", "Saldo"));
            c(idioma.t("Status", "Estado"));
        })
        .body(|body| {
            body.rows(36.0, idx.len(), |mut row| {
                let f = &this.datos.facturas[idx[row.index()]];
                row.set_selected(sel == Some(f.id));
                let e = f.estado(hoy);
                row.col(|ui| {
                    let clip = if f.adjunto.is_some() { " 📎" } else { "" };
                    ui.add(egui::Label::new(format!("{}{clip}", f.cliente)).truncate().selectable(false));
                });
                if ancha {
                    row.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(&f.numero).monospace().color(p.texto2)).truncate().selectable(false));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&f.vencimiento).color(if e == Estado::Vencida { p.peligro } else { p.texto2 }));
                    });
                }
                row.col(|ui| {
                    ui.add(egui::Label::new(RichText::new(m.fmt(f.saldo())).strong()).truncate().selectable(false));
                });
                row.col(|ui| this.chip(ui, this.nombre_estado(e), Self::color_estado(p, e)));
                if row.response().clicked() {
                    clic = Some(f.id);
                }
            });
        });
        if let Some(id) = clic {
            self.abrir(id);
        }
    }

    fn campo(ui: &mut egui::Ui, p: &Paleta, etiqueta: &str, v: &mut String) {
        ui.label(RichText::new(etiqueta).small().color(p.texto2));
        ui.add(egui::TextEdit::singleline(v).desired_width(f32::INFINITY));
    }

    fn detalle(&mut self, ui: &mut egui::Ui, p: &Paleta) {
        let m = self.m();
        let idioma = self.idioma;
        let t = |a, b| idioma.t(a, b);
        let id = if let Lateral::Factura(id) = self.lateral { Some(id) } else { None };
        let fac = id.and_then(|i| self.datos.factura(i)).cloned();
        let hoy = self.hoy;
        let (mut cerrar, mut guardar, mut borrar, mut abonar, mut quitar, mut abrir_adj, mut elegir, mut sin_adj) = (false, false, false, false, None, false, false, false);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                let titulo = fac.as_ref().map(|f| f.cliente.clone()).unwrap_or_else(|| t("New invoice", "Nueva factura").to_string());
                let w = (ui.available_width() - 44.0).max(40.0);
                ui.allocate_ui_with_layout(vec2(w, 30.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(titulo).heading()).truncate());
                });
                if ui.button(icono(ic::CERRAR, 16.0)).on_hover_text(t("Close (Esc)", "Cerrar (Esc)")).clicked() {
                    cerrar = true;
                }
            });
            if let Some(f) = &fac {
                let e = f.estado(hoy);
                comun::tarjeta(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(m.fmt(f.saldo())).size(26.0).strong().color(Self::color_estado(p, e)));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(t("balance", "saldo")).small().color(p.texto2));
                            self.chip(ui, self.nombre_estado(e), Self::color_estado(p, e));
                        });
                    });
                    ui.label(RichText::new(format!("{} {} · {} {}", t("Total", "Total"), m.fmt(f.valor), t("paid", "abonado"), m.fmt(f.abonado()))).small().color(p.texto2));
                });
                comun::tarjeta(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(t("Payments", "Abonos")).strong());
                    for (i, a) in f.abonos.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button(icono(ic::PAPELERA, 13.0)).on_hover_text(t("Remove", "Quitar")).clicked() {
                                    quitar = Some(i);
                                }
                                ui.label(RichText::new(m.fmt(a.monto)).strong().color(p.exito));
                                ui.add(egui::Label::new(RichText::new(format!("{} {}", a.fecha, a.nota)).small().color(p.texto2)).truncate());
                            });
                        });
                    }
                    if f.saldo() > 0 {
                        ui.label(RichText::new(format!("{} ({})", t("New payment", "Nuevo abono"), m.codigo())).small().color(p.texto2));
                        let r = ui.add(egui::TextEdit::singleline(&mut self.ab_monto).desired_width(f32::INFINITY));
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        ui.columns(2, |c| {
                            Self::campo(&mut c[0], p, t("Date", "Fecha"), &mut self.ab_fecha);
                            Self::campo(&mut c[1], p, t("Note", "Nota"), &mut self.ab_nota);
                        });
                        if ui.button(t("Add payment", "Registrar abono")).clicked() || enter {
                            abonar = true;
                        }
                    }
                });
            }
            comun::tarjeta(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(t("Invoice details", "Datos de la factura")).strong());
                Self::campo(ui, p, t("Customer", "Cliente"), &mut self.form.cliente);
                Self::campo(ui, p, t("Number", "Número"), &mut self.form.numero);
                ui.columns(2, |c| {
                    Self::campo(&mut c[0], p, t("Date (YYYY-MM-DD)", "Fecha (AAAA-MM-DD)"), &mut self.form.fecha);
                    Self::campo(&mut c[1], p, t("Due (YYYY-MM-DD)", "Vence (AAAA-MM-DD)"), &mut self.form.vencimiento);
                });
                Self::campo(ui, p, &format!("{} ({})", t("Amount", "Valor"), m.codigo()), &mut self.form.valor);
                Self::campo(ui, p, t("Category", "Categoría"), &mut self.form.categoria);
                Self::campo(ui, p, t("Notes", "Notas"), &mut self.form.descripcion);
                ui.horizontal(|ui| {
                    let b = if fac.is_none() { comun::boton_primario(ui, t("Save invoice", "Guardar factura")) } else { ui.button(t("Save changes", "Guardar cambios")) };
                    if b.clicked() {
                        guardar = true;
                    }
                    if fac.is_some() && ui.add(egui::Button::new(RichText::new(t("Delete", "Eliminar")).color(p.peligro))).clicked() {
                        borrar = true;
                    }
                });
            });
            comun::tarjeta(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(t("Attachment (image or PDF)", "Adjunto (imagen o PDF)")).strong());
                let nombre = match (&fac, &self.pendiente) {
                    (Some(f), _) => f.adjunto.clone(),
                    (None, Some(pp)) => pp.file_name().map(|n| n.to_string_lossy().to_string()),
                    _ => None,
                };
                match &nombre {
                    Some(n) => {
                        let corto = n.split_once('-').map(|x| x.1).unwrap_or(n);
                        ui.add(egui::Label::new(corto).truncate());
                    }
                    None => {
                        ui.add(egui::Label::new(RichText::new(t("Drop a file on the window or choose one.", "Suelta un archivo en la ventana o elige uno.")).color(p.texto2)).wrap());
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(t("Choose file", "Elegir archivo")).clicked() {
                        elegir = true;
                    }
                    if fac.as_ref().is_some_and(|f| f.adjunto.is_some()) && ui.button(t("Open", "Abrir")).clicked() {
                        abrir_adj = true;
                    }
                    if nombre.is_some() && ui.button(t("Remove", "Quitar")).clicked() {
                        sin_adj = true;
                    }
                });
            });
        });
        if cerrar {
            self.lateral = Lateral::Nada;
        }
        if guardar {
            self.guardar_form();
        }
        if borrar && let Some(id) = id {
            self.confirma = Some(Confirma::Borrar(id));
        }
        if abonar && let Some(id) = id {
            match m.parse(&self.ab_monto) {
                None => self.fallo(E::AbonoInvalido),
                Some(v) => match self.datos.abonar(id, v, &self.ab_fecha.clone(), &self.ab_nota.clone()) {
                    Ok(saldo) => {
                        self.sucio = true;
                        self.ab_monto = m.plano(saldo);
                        self.ab_nota.clear();
                        self.aviso.ok(self.t("Payment saved.", "Abono guardado.").to_string());
                    }
                    Err(e) => self.fallo(e),
                },
            }
        }
        if let (Some(i), Some(id)) = (quitar, id) {
            self.datos.quitar_abono(id, i);
            self.sucio = true;
        }
        if elegir && let Some(f) = rfd::FileDialog::new().add_filter("Images / PDF", &["png", "jpg", "jpeg", "webp", "gif", "bmp", "pdf"]).pick_file() {
            self.soltar(f);
        }
        if abrir_adj && let Some(n) = fac.as_ref().and_then(|f| f.adjunto.clone()) {
            let ruta = carpeta_adjuntos().join(n);
            if !ruta.exists() {
                let m = self.t("The attached file is missing from the attachments folder.", "El archivo adjunto no está en la carpeta de adjuntos.").to_string();
                self.aviso.error(m);
            } else if let Err(e) = open::that(&ruta) {
                let m = format!("{}: {e}", self.t("Could not open the file", "No se pudo abrir el archivo"));
                self.aviso.error(m);
            }
        }
        if sin_adj {
            match id {
                Some(id) => {
                    if let Some(f) = self.datos.facturas.iter_mut().find(|f| f.id == id) {
                        f.adjunto = None; // el archivo queda en la carpeta: nunca se borra solo
                        self.sucio = true;
                    }
                }
                None => self.pendiente = None,
            }
        }
    }

    fn ajustes(&mut self, ui: &mut egui::Ui, p: &Paleta) {
        let idioma = self.idioma;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(640.0);
            comun::tarjeta(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(idioma.t("Currency", "Moneda")).strong());
                ui.add(egui::Label::new(RichText::new(idioma.t("Amounts are stored as whole units (pesos or cents). Changing the currency only changes how they are shown and typed.", "Los importes se guardan como enteros (pesos o centavos). Cambiar la moneda solo cambia cómo se muestran y se escriben.")).small().color(p.texto2)).wrap());
                egui::ComboBox::from_id_salt("moneda").selected_text(self.datos.moneda.codigo()).show_ui(ui, |ui| {
                    for x in Moneda::TODAS {
                        if ui.selectable_value(&mut self.datos.moneda, x, format!("{} · {}", x.codigo(), x.fmt(123_456))).changed() {
                            self.sucio = true;
                        }
                    }
                });
            });
            ui.add_space(8.0);
            comun::tarjeta(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("CSV (Excel)").strong());
                ui.add(egui::Label::new(RichText::new(idioma.t("Import adds invoices and skips the ones whose customer + number already exist. Balance and status are recalculated. Drop a .csv on the window to import.", "Al importar se agregan facturas y se omiten las que ya existen (cliente + número). El saldo y el estado se recalculan. Suelta un .csv en la ventana para importar.")).small().color(p.texto2)).wrap());
                ui.horizontal_wrapped(|ui| {
                    if ui.button(idioma.t("Export CSV", "Exportar CSV")).clicked() {
                        let c = self.datos.csv(idioma, self.hoy);
                        self.exportar("invoices.csv", "CSV", c);
                    }
                    if ui.button(idioma.t("Import CSV", "Importar CSV")).clicked()
                        && let Some(r) = rfd::FileDialog::new().add_filter("CSV", &["csv", "txt"]).pick_file()
                    {
                        match leer_texto(&r) {
                            Ok(s) => self.confirma = Some(Confirma::Csv(s)),
                            Err(e) => self.aviso.error(e.to_string()),
                        }
                    }
                });
            });
            ui.add_space(8.0);
            comun::tarjeta(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(idioma.t("Backup", "Copia de seguridad")).strong());
                ui.add(egui::Label::new(RichText::new(idioma.t("JSON with all invoices and payments. Attachments stay in the attachments folder.", "JSON con todas las facturas y abonos. Los adjuntos quedan en la carpeta de adjuntos.")).small().color(p.texto2)).wrap());
                ui.horizontal_wrapped(|ui| {
                    if ui.button(idioma.t("Export backup", "Exportar copia")).clicked() {
                        match serde_json::to_string_pretty(&self.datos) {
                            Ok(s) => self.exportar("facturalo-backup.json", "JSON", s),
                            Err(e) => self.aviso.error(e.to_string()),
                        }
                    }
                    if ui.button(idioma.t("Import backup", "Importar copia")).clicked()
                        && let Some(r) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file()
                    {
                        match leer_texto(&r).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str::<Datos>(&s).map_err(|e| e.to_string())) {
                            Ok(d) => self.confirma = Some(Confirma::Copia(Box::new(d))),
                            Err(e) => {
                                let m = format!("{}: {e}", idioma.t("That file is not a valid backup", "Ese archivo no es una copia válida"));
                                self.aviso.error(m)
                            }
                        }
                    }
                });
                ui.add(egui::Label::new(RichText::new(format!("{} {}", idioma.t("Data folder:", "Carpeta de datos:"), comun::ruta_datos(MARCA.id, ARCHIVO).display())).small().color(p.texto2)).wrap());
            });
        });
    }

    fn modal(&mut self, ctx: &egui::Context, p: &Paleta) {
        let Some(c) = &self.confirma else { return };
        let idioma = self.idioma;
        let (titulo, texto, boton, peligro) = match c {
            Confirma::Borrar(id) => {
                let n = self.datos.factura(*id).map(|f| f.cliente.clone()).unwrap_or_default();
                (idioma.t("Delete invoice?", "¿Eliminar factura?").to_string(), format!("{n}: {}", idioma.t("its payments are deleted too. The attached file stays in the attachments folder.", "también se borran sus abonos. El archivo adjunto se queda en la carpeta de adjuntos.")), idioma.t("Delete", "Eliminar"), true)
            }
            Confirma::Copia(d) => (idioma.t("Replace all data with this backup?", "¿Reemplazar todos los datos con esta copia?").to_string(), format!("{} {}", d.facturas.len(), idioma.t("invoices. Current data will be replaced.", "facturas. Los datos actuales se reemplazarán.")), idioma.t("Replace", "Reemplazar"), true),
            Confirma::Csv(_) => (idioma.t("Import this CSV?", "¿Importar este CSV?").to_string(), idioma.t("New invoices are added; duplicates are skipped.", "Se agregan las facturas nuevas; los duplicados se omiten.").to_string(), idioma.t("Import", "Importar"), false),
        };
        let mut decision = None;
        egui::Modal::new(egui::Id::unique("confirmar")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading(titulo);
            ui.add(egui::Label::new(texto).wrap());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(idioma.t("Cancel", "Cancelar")).clicked() {
                    decision = Some(false);
                }
                let b = if peligro { ui.add(egui::Button::new(RichText::new(boton).color(p.peligro))) } else { comun::boton_primario(ui, boton) };
                if b.clicked() {
                    decision = Some(true);
                }
            });
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            decision = Some(false);
        }
        match (decision, self.confirma.take()) {
            (Some(true), Some(Confirma::Borrar(id))) => {
                self.datos.eliminar(id);
                self.lateral = Lateral::Nada;
                self.sucio = true;
                self.aviso.ok(idioma.t("Invoice deleted.", "Factura eliminada.").to_string());
            }
            (Some(true), Some(Confirma::Copia(d))) => {
                let actual = self.idioma;
                self.datos = *d;
                self.idioma = self.datos.idioma.unwrap_or(actual);
                self.datos.idioma = Some(self.idioma);
                self.lateral = Lateral::Nada;
                self.sucio = true;
                self.aviso.ok(idioma.t("Backup restored.", "Copia restaurada.").to_string());
            }
            (Some(true), Some(Confirma::Csv(s))) => match self.datos.importar(&s, self.hoy) {
                Ok(r) => {
                    self.sucio = true;
                    self.aviso.ok(format!("{}: {} {}, {} {}", idioma.t("Imported", "Importado"), r.nuevas, idioma.t("new", "nuevas"), r.omitidas, idioma.t("skipped", "omitidas")));
                }
                Err(_) => self.aviso.error(idioma.t("The CSV needs at least Customer and Amount columns.", "El CSV necesita al menos las columnas Cliente y Valor.").to_string()),
            },
            (None, c) => self.confirma = c,
            _ => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = Paleta::actual(&ctx);
        let ancho = ui.available_width();
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F)) {
            self.vista = Vista::Facturas;
            self.foco_busqueda = true;
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::N)) {
            self.nueva();
        }
        if self.confirma.is_none() && self.lateral != Lateral::Nada && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.lateral = Lateral::Nada;
        }
        let soltados: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let Some(f) = soltados.into_iter().next() {
            self.soltar(f);
        }
        self.barra(ui, &p);
        egui::Panel::bottom("estado").show(ui, |ui| {
            ui.horizontal(|ui| {
                self.aviso.mostrar(ui);
                let n = format!("{} {}", self.datos.facturas.len(), self.t("invoices", "facturas"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(n).small().color(p.texto2)));
            });
        });
        let estrecho = ancho < 900.0;
        let lateral = self.lateral != Lateral::Nada && self.vista == Vista::Facturas;
        if lateral && !estrecho {
            egui::Panel::right("detalle").exact_size(400.0).resizable(false).show(ui, |ui| self.detalle(ui, &p));
        }
        egui::CentralPanel::default().show(ui, |ui| match self.vista {
            Vista::Panel => self.panel(ui, &p),
            Vista::Facturas if lateral && estrecho => self.detalle(ui, &p),
            Vista::Facturas => self.lista(ui, &p, ancho - if lateral { 400.0 } else { 0.0 }),
            Vista::Ajustes => self.ajustes(ui, &p),
        });
        self.modal(&ctx, &p);
        if self.sucio {
            self.sucio = false;
            if let Err(e) = comun::guardar(MARCA.id, ARCHIVO, &self.datos) {
                let m = format!("{}: {e}", self.t("Could not save data", "No se pudieron guardar los datos"));
                self.aviso.error(m);
            }
        }
    }
}

fn main() -> eframe::Result {
    comun::ejecutar(MARCA, |_| App::new())
}
