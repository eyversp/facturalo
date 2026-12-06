//! Lógica pura de Facturalo: facturas con vencimiento, abonos parciales, estado calculado por fecha,
//! saldo por cliente, totales y CSV. Sin egui. Dinero en enteros (unidad menor de la moneda).

use crate::csvx;
use crate::dinero::Moneda;
use chrono::{Duration, NaiveDate};
use comun::Idioma;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Abono {
    pub fecha: String,
    pub monto: i64,
    pub nota: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Factura {
    pub id: u64,
    pub cliente: String,
    pub numero: String,
    pub fecha: String,
    pub vencimiento: String,
    pub valor: i64,
    pub categoria: String,
    pub descripcion: String,
    /// Nombre del archivo copiado en la carpeta de adjuntos (no la ruta original).
    pub adjunto: Option<String>,
    pub abonos: Vec<Abono>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    Pendiente,
    Pagada,
    Vencida,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FiltroEstado {
    #[default]
    Todas,
    Pendiente,
    Pagada,
    Vencida,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Orden {
    #[default]
    Vencimiento,
    Reciente,
    ValorDesc,
    Cliente,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Datos {
    pub facturas: Vec<Factura>,
    pub sig_id: u64,
    pub moneda: Moneda,
    pub idioma: Option<Idioma>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Err {
    Cliente,
    Valor,
    FechaFactura,
    FechaVence,
    Orden,
    NumeroRepetido,
    NoExiste,
    AbonoInvalido,
    Excede { saldo: i64 },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ResumenImport {
    pub nuevas: usize,
    pub omitidas: usize,
}

pub fn parse_fecha(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

pub fn fecha_str(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub fn hoy() -> NaiveDate {
    chrono::Local::now().date_naive()
}

impl Factura {
    pub fn abonado(&self) -> i64 {
        self.abonos.iter().fold(0i64, |a, x| a.saturating_add(x.monto))
    }
    pub fn saldo(&self) -> i64 {
        (self.valor - self.abonado()).max(0)
    }
    /// Pagada si no queda saldo; vencida si el vencimiento ya pasó (estrictamente) y queda saldo.
    pub fn estado(&self, hoy: NaiveDate) -> Estado {
        if self.saldo() == 0 {
            Estado::Pagada
        } else if parse_fecha(&self.vencimiento).is_some_and(|v| v < hoy) {
            Estado::Vencida
        } else {
            Estado::Pendiente
        }
    }
}

impl Datos {
    fn id_nuevo(&mut self) -> u64 {
        self.sig_id = self.sig_id.max(1);
        self.sig_id += 1;
        self.sig_id - 1
    }

    pub fn factura(&self, id: u64) -> Option<&Factura> {
        self.facturas.iter().find(|f| f.id == id)
    }

    fn validar(&self, f: &Factura) -> Result<(), Err> {
        if f.cliente.trim().is_empty() {
            return Err(Err::Cliente);
        }
        if f.valor <= 0 {
            return Err(Err::Valor);
        }
        let fe = parse_fecha(&f.fecha).ok_or(Err::FechaFactura)?;
        let ve = parse_fecha(&f.vencimiento).ok_or(Err::FechaVence)?;
        if ve < fe {
            return Err(Err::Orden);
        }
        let n = f.numero.trim();
        if !n.is_empty() && self.facturas.iter().any(|o| o.id != f.id && o.numero.eq_ignore_ascii_case(n) && o.cliente.eq_ignore_ascii_case(f.cliente.trim())) {
            return Err(Err::NumeroRepetido);
        }
        Ok(())
    }

    fn limpiar(mut f: Factura) -> Factura {
        f.cliente = f.cliente.trim().into();
        f.numero = f.numero.trim().into();
        f.categoria = f.categoria.trim().into();
        f.descripcion = f.descripcion.trim().into();
        f
    }

    pub fn crear(&mut self, f: Factura) -> Result<u64, Err> {
        let mut f = Self::limpiar(f);
        f.id = 0;
        self.validar(&f)?;
        f.id = self.id_nuevo();
        f.abonos.clear();
        let id = f.id;
        self.facturas.push(f);
        Ok(id)
    }

    /// Edita los datos; los abonos y el adjunto se conservan (se cambian con sus propias funciones).
    /// Un valor menor que lo ya abonado se rechaza para no dejar abonos de más.
    pub fn editar(&mut self, id: u64, nueva: Factura) -> Result<(), Err> {
        let actual = self.factura(id).ok_or(Err::NoExiste)?.clone();
        let f = Factura { id, abonos: actual.abonos.clone(), adjunto: actual.adjunto.clone(), ..Self::limpiar(nueva) };
        self.validar(&f)?;
        if f.valor < actual.abonado() {
            return Err(Err::Excede { saldo: actual.abonado() });
        }
        if let Some(x) = self.facturas.iter_mut().find(|x| x.id == id) {
            *x = f;
        }
        Ok(())
    }

    pub fn eliminar(&mut self, id: u64) -> Option<Factura> {
        let i = self.facturas.iter().position(|f| f.id == id)?;
        Some(self.facturas.remove(i))
    }

    pub fn abonar(&mut self, id: u64, monto: i64, fecha: &str, nota: &str) -> Result<i64, Err> {
        let f = self.facturas.iter_mut().find(|f| f.id == id).ok_or(Err::NoExiste)?;
        if monto <= 0 || parse_fecha(fecha).is_none() {
            return Err(Err::AbonoInvalido);
        }
        if monto > f.saldo() {
            return Err(Err::Excede { saldo: f.saldo() });
        }
        f.abonos.push(Abono { fecha: fecha.trim().into(), monto, nota: nota.trim().into() });
        Ok(f.saldo())
    }

    pub fn quitar_abono(&mut self, id: u64, idx: usize) {
        if let Some(f) = self.facturas.iter_mut().find(|f| f.id == id)
            && idx < f.abonos.len()
        {
            f.abonos.remove(idx);
        }
    }

    // ---- Totales ----

    pub fn por_cobrar(&self) -> i64 {
        self.facturas.iter().fold(0i64, |a, f| a.saturating_add(f.saldo()))
    }

    pub fn vencido(&self, hoy: NaiveDate) -> i64 {
        self.facturas.iter().filter(|f| f.estado(hoy) == Estado::Vencida).fold(0i64, |a, f| a.saturating_add(f.saldo()))
    }

    /// Suma de los abonos con fecha en el mes («AAAA-MM»).
    pub fn cobrado_mes(&self, mes: &str) -> i64 {
        self.facturas.iter().flat_map(|f| &f.abonos).filter(|a| a.fecha.starts_with(mes)).fold(0i64, |a, x| a.saturating_add(x.monto))
    }

    pub fn facturado_mes(&self, mes: &str) -> i64 {
        self.facturas.iter().filter(|f| f.fecha.starts_with(mes)).fold(0i64, |a, f| a.saturating_add(f.valor))
    }

    pub fn cuenta(&self, e: Estado, hoy: NaiveDate) -> usize {
        self.facturas.iter().filter(|f| f.estado(hoy) == e).count()
    }

    /// (cliente, saldo pendiente, facturas con saldo), mayor saldo primero; solo clientes con saldo.
    pub fn saldo_por_cliente(&self) -> Vec<(String, i64, usize)> {
        let mut m: BTreeMap<String, (String, i64, usize)> = BTreeMap::new();
        for f in self.facturas.iter().filter(|f| f.saldo() > 0) {
            let e = m.entry(f.cliente.to_lowercase()).or_insert((f.cliente.clone(), 0, 0));
            e.1 = e.1.saturating_add(f.saldo());
            e.2 += 1;
        }
        let mut v: Vec<_> = m.into_values().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        v
    }

    pub fn clientes(&self) -> Vec<String> {
        let mut c: Vec<String> = self.facturas.iter().map(|f| f.cliente.clone()).collect();
        c.sort_by_key(|c| c.to_lowercase());
        c.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        c
    }

    /// Índices que cumplen la búsqueda (cliente, número, descripción, categoría), el estado y el cliente.
    pub fn filtrar(&self, q: &str, est: FiltroEstado, cliente: &str, orden: Orden, hoy: NaiveDate) -> Vec<usize> {
        let q = q.trim().to_lowercase();
        let mut v: Vec<usize> = (0..self.facturas.len())
            .filter(|&i| {
                let f = &self.facturas[i];
                let e = f.estado(hoy);
                (q.is_empty() || [&f.cliente, &f.numero, &f.descripcion, &f.categoria].iter().any(|s| s.to_lowercase().contains(&q)))
                    && (cliente.is_empty() || f.cliente.eq_ignore_ascii_case(cliente))
                    && match est {
                        FiltroEstado::Todas => true,
                        FiltroEstado::Pendiente => e == Estado::Pendiente,
                        FiltroEstado::Pagada => e == Estado::Pagada,
                        FiltroEstado::Vencida => e == Estado::Vencida,
                    }
            })
            .collect();
        let f = |i: &usize| &self.facturas[*i];
        match orden {
            // Lo que se cobra primero arriba; las pagadas al final.
            Orden::Vencimiento => v.sort_by(|a, b| (f(a).saldo() == 0, &f(a).vencimiento).cmp(&(f(b).saldo() == 0, &f(b).vencimiento))),
            Orden::Reciente => v.sort_by(|a, b| f(b).fecha.cmp(&f(a).fecha).then(f(b).id.cmp(&f(a).id))),
            Orden::ValorDesc => v.sort_by_key(|i| std::cmp::Reverse(f(i).valor)),
            Orden::Cliente => v.sort_by_key(|i| f(i).cliente.to_lowercase()),
        }
        v
    }

    // ---- CSV ----

    pub fn csv(&self, idioma: Idioma, hoy: NaiveDate) -> String {
        let t = |a, b| idioma.t(a, b).to_string();
        let mut filas = vec![vec![t("Customer", "Cliente"), t("Number", "Número"), t("Date", "Fecha"), t("Due", "Vencimiento"), t("Amount", "Valor"), t("Paid", "Abonado"), t("Balance", "Saldo"), t("Status", "Estado"), t("Category", "Categoría"), t("Description", "Descripción")]];
        for f in &self.facturas {
            let est = match f.estado(hoy) {
                Estado::Pendiente => t("Pending", "Pendiente"),
                Estado::Pagada => t("Paid", "Pagada"),
                Estado::Vencida => t("Overdue", "Vencida"),
            };
            filas.push(vec![f.cliente.clone(), f.numero.clone(), f.fecha.clone(), f.vencimiento.clone(), self.moneda.plano(f.valor), self.moneda.plano(f.abonado()), self.moneda.plano(f.saldo()), est, f.categoria.clone(), f.descripcion.clone()]);
        }
        csvx::escribir(&filas)
    }

    /// Importa facturas; lo abonado se registra como un abono con la fecha de hoy. Omite filas inválidas
    /// y las que repiten cliente + número. El estado y el saldo se recalculan, no se leen.
    pub fn importar(&mut self, texto: &str, hoy: NaiveDate) -> Result<ResumenImport, String> {
        let filas = csvx::leer(texto);
        let cab = filas.first().ok_or("empty")?;
        let col = |n: &[&str]| cab.iter().position(|c| n.contains(&c.trim().to_lowercase().as_str()));
        let (Some(cc), Some(cv)) = (col(&["customer", "cliente"]), col(&["amount", "valor", "monto"])) else { return Err("columns".into()) };
        let (cn, cf, cd, cp, ccat, cdesc) = (col(&["number", "número", "numero"]), col(&["date", "fecha"]), col(&["due", "vencimiento"]), col(&["paid", "abonado", "pagado"]), col(&["category", "categoría", "categoria"]), col(&["description", "descripción", "descripcion"]));
        let mut r = ResumenImport::default();
        for fila in &filas[1..] {
            let g = |c: Option<usize>| c.and_then(|i| fila.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
            let Some(valor) = self.moneda.parse(&g(Some(cv))) else {
                r.omitidas += 1;
                continue;
            };
            let fecha = parse_fecha(&g(cf)).unwrap_or(hoy);
            let venc = parse_fecha(&g(cd)).unwrap_or(fecha + Duration::days(30));
            let f = Factura { cliente: g(Some(cc)), numero: g(cn), fecha: fecha_str(fecha), vencimiento: fecha_str(venc), valor, categoria: g(ccat), descripcion: g(cdesc), ..Default::default() };
            match self.crear(f) {
                Ok(id) => {
                    let pagado = if cp.is_some() { self.moneda.parse(&g(cp)).unwrap_or(0).min(valor) } else { 0 };
                    if pagado > 0 {
                        let _ = self.abonar(id, pagado, &fecha_str(hoy), "CSV");
                    }
                    r.nuevas += 1;
                }
                Err(_) => r.omitidas += 1,
            }
        }
        Ok(r)
    }

    pub fn ejemplo(idioma: Idioma) -> Datos {
        let h = hoy();
        let d = |n: i64| fecha_str(h + Duration::days(n));
        let t = |a, b| idioma.t(a, b).to_string();
        let mut x = Datos { moneda: Moneda::Cop, idioma: Some(idioma), ..Default::default() };
        let lista = [
            ("Distribuidora Andina", "FAC-1042", -20, 10, 1_850_000, 500_000, t("Products", "Productos")),
            ("Café La Montaña", "FAC-1038", -45, -15, 640_000, 0, t("Products", "Productos")),
            ("Hotel Plaza", "FAC-1051", -5, 25, 2_400_000, 0, t("Services", "Servicios")),
            ("Café La Montaña", "FAC-1029", -70, -40, 380_000, 380_000, t("Services", "Servicios")),
            ("Constructora Río", "FAC-1055", -2, 28, 5_200_000, 1_000_000, t("Rent", "Alquiler")),
            ("Hotel Plaza", "FAC-1033", -50, -20, 910_000, 300_000, t("Products", "Productos")),
        ];
        for (c, n, f, v, valor, pag, cat) in lista {
            let id = x.crear(Factura { cliente: c.into(), numero: n.into(), fecha: d(f), vencimiento: d(v), valor, categoria: cat, ..Default::default() }).unwrap();
            if pag > 0 {
                x.abonar(id, pag, &d(-3), "").unwrap();
            }
        }
        x
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dia(s: &str) -> NaiveDate {
        parse_fecha(s).unwrap()
    }
    fn fac(cliente: &str, num: &str, fecha: &str, venc: &str, valor: i64) -> Factura {
        Factura { cliente: cliente.into(), numero: num.into(), fecha: fecha.into(), vencimiento: venc.into(), valor, ..Default::default() }
    }
    const H: &str = "2026-12-10";

    #[test]
    fn estado_se_calcula_por_fecha_y_saldo() {
        let hoy = dia(H);
        let mut f = fac("A", "1", "2026-11-01", "2026-12-09", 1000);
        assert_eq!(f.estado(hoy), Estado::Vencida);
        f.vencimiento = H.into();
        assert_eq!(f.estado(hoy), Estado::Pendiente, "vence hoy: aún no está vencida");
        f.vencimiento = "2026-12-11".into();
        assert_eq!(f.estado(hoy), Estado::Pendiente);
        f.vencimiento = "2026-01-01".into();
        f.abonos.push(Abono { fecha: H.into(), monto: 1000, nota: String::new() });
        assert_eq!(f.estado(hoy), Estado::Pagada, "pagada gana a vencida");
    }

    #[test]
    fn abonos_parciales_y_saldo() {
        let mut d = Datos::default();
        let id = d.crear(fac("A", "1", "2026-12-01", "2026-12-31", 1_000_000)).unwrap();
        assert_eq!(d.abonar(id, 300_000, H, ""), Ok(700_000));
        assert_eq!(d.abonar(id, 700_001, H, ""), Err(Err::Excede { saldo: 700_000 }));
        assert_eq!(d.abonar(id, 0, H, ""), Err(Err::AbonoInvalido));
        assert_eq!(d.abonar(id, 5, "10/12/2026", ""), Err(Err::AbonoInvalido));
        assert_eq!(d.abonar(id, 700_000, H, ""), Ok(0));
        assert_eq!(d.factura(id).unwrap().abonado(), 1_000_000);
        d.quitar_abono(id, 1);
        assert_eq!(d.factura(id).unwrap().saldo(), 700_000);
    }

    #[test]
    fn validaciones_de_factura() {
        let mut d = Datos::default();
        assert_eq!(d.crear(fac(" ", "1", "2026-12-01", "2026-12-31", 5)), Err(Err::Cliente));
        assert_eq!(d.crear(fac("A", "1", "2026-12-01", "2026-12-31", 0)), Err(Err::Valor));
        assert_eq!(d.crear(fac("A", "1", "01/12/2026", "2026-12-31", 5)), Err(Err::FechaFactura));
        assert_eq!(d.crear(fac("A", "1", "2026-12-01", "mañana", 5)), Err(Err::FechaVence));
        assert_eq!(d.crear(fac("A", "1", "2026-12-10", "2026-12-01", 5)), Err(Err::Orden));
        d.crear(fac("A", "F1", "2026-12-01", "2026-12-31", 5)).unwrap();
        assert_eq!(d.crear(fac("a", "f1", "2026-12-01", "2026-12-31", 5)), Err(Err::NumeroRepetido));
        assert!(d.crear(fac("B", "F1", "2026-12-01", "2026-12-31", 5)).is_ok(), "mismo número, otro cliente");
    }

    #[test]
    fn editar_conserva_abonos_y_no_baja_del_abonado() {
        let mut d = Datos::default();
        let id = d.crear(fac("A", "1", "2026-12-01", "2026-12-31", 1000)).unwrap();
        d.abonar(id, 600, H, "").unwrap();
        assert_eq!(d.editar(id, fac("A", "1", "2026-12-01", "2026-12-31", 500)), Err(Err::Excede { saldo: 600 }));
        d.editar(id, fac("A2", "1", "2026-12-01", "2026-12-31", 2000)).unwrap();
        let f = d.factura(id).unwrap();
        assert_eq!((f.cliente.as_str(), f.valor, f.abonado(), f.saldo()), ("A2", 2000, 600, 1400));
    }

    #[test]
    fn totales_por_cobrar_cobrado_del_mes_y_vencido() {
        let hoy = dia(H);
        let mut d = Datos::default();
        let a = d.crear(fac("A", "1", "2026-11-01", "2026-11-30", 1000)).unwrap(); // vencida
        let b = d.crear(fac("B", "2", "2026-12-01", "2026-12-31", 2000)).unwrap();
        d.crear(fac("C", "3", "2026-12-02", "2026-12-31", 500)).unwrap();
        d.abonar(a, 400, "2026-11-20", "").unwrap(); // mes anterior
        d.abonar(b, 2000, "2026-12-05", "").unwrap(); // paga todo
        d.abonar(a, 100, "2026-12-08", "").unwrap();
        assert_eq!(d.por_cobrar(), 500 + 500);
        assert_eq!(d.cobrado_mes("2026-12"), 2100);
        assert_eq!(d.cobrado_mes("2026-11"), 400);
        assert_eq!(d.vencido(hoy), 500);
        assert_eq!(d.facturado_mes("2026-12"), 2500);
        assert_eq!((d.cuenta(Estado::Pagada, hoy), d.cuenta(Estado::Vencida, hoy), d.cuenta(Estado::Pendiente, hoy)), (1, 1, 1));
    }

    #[test]
    fn saldo_por_cliente_agrupa_sin_importar_mayusculas() {
        let mut d = Datos::default();
        d.crear(fac("Ana", "1", "2026-12-01", "2026-12-31", 1000)).unwrap();
        d.crear(fac("ana", "2", "2026-12-01", "2026-12-31", 500)).unwrap();
        let pagada = d.crear(fac("Beto", "3", "2026-12-01", "2026-12-31", 9000)).unwrap();
        d.crear(fac("Caro", "4", "2026-12-01", "2026-12-31", 2000)).unwrap();
        d.abonar(pagada, 9000, H, "").unwrap();
        let s = d.saldo_por_cliente();
        assert_eq!(s, vec![("Caro".to_string(), 2000, 1), ("Ana".to_string(), 1500, 2)]);
    }

    #[test]
    fn filtros_busqueda_y_orden() {
        let hoy = dia(H);
        let mut d = Datos::default();
        d.crear(Factura { descripcion: "Mantenimiento".into(), ..fac("Ana", "F-9", "2026-11-01", "2026-11-30", 100) }).unwrap(); // vencida
        let pag = d.crear(fac("Beto", "F-1", "2026-12-01", "2026-12-20", 300)).unwrap();
        d.crear(fac("Caro", "F-2", "2026-12-02", "2026-12-15", 200)).unwrap();
        d.abonar(pag, 300, H, "").unwrap();
        let ids = |v: Vec<usize>| v.iter().map(|&i| d.facturas[i].numero.clone()).collect::<Vec<_>>();
        assert_eq!(ids(d.filtrar("", FiltroEstado::Todas, "", Orden::Vencimiento, hoy)), ["F-9", "F-2", "F-1"], "pagadas al final");
        assert_eq!(ids(d.filtrar("", FiltroEstado::Vencida, "", Orden::Vencimiento, hoy)), ["F-9"]);
        assert_eq!(ids(d.filtrar("", FiltroEstado::Pagada, "", Orden::Vencimiento, hoy)), ["F-1"]);
        assert_eq!(ids(d.filtrar("manten", FiltroEstado::Todas, "", Orden::Vencimiento, hoy)), ["F-9"]);
        assert_eq!(ids(d.filtrar("", FiltroEstado::Todas, "caro", Orden::Vencimiento, hoy)), ["F-2"]);
        assert_eq!(ids(d.filtrar("", FiltroEstado::Todas, "", Orden::ValorDesc, hoy)), ["F-1", "F-2", "F-9"]);
        assert_eq!(ids(d.filtrar("", FiltroEstado::Todas, "", Orden::Cliente, hoy)), ["F-9", "F-1", "F-2"]);
    }

    #[test]
    fn csv_ida_y_vuelta() {
        let hoy = dia(H);
        let mut d = Datos::default();
        let id = d.crear(Factura { descripcion: "Con; punto y coma".into(), categoria: "Servicios".into(), ..fac("Ana \"X\"", "F1", "2026-12-01", "2026-12-31", 1_234_567) }).unwrap();
        d.abonar(id, 234_567, H, "").unwrap();
        let csv = d.csv(Idioma::Es, hoy);
        let mut o = Datos::default();
        assert_eq!(o.importar(&csv, hoy), Ok(ResumenImport { nuevas: 1, omitidas: 0 }));
        let f = &o.facturas[0];
        assert_eq!((f.cliente.as_str(), f.valor, f.saldo(), f.descripcion.as_str()), ("Ana \"X\"", 1_234_567, 1_000_000, "Con; punto y coma"));
        assert_eq!(o.importar(&csv, hoy), Ok(ResumenImport { nuevas: 0, omitidas: 1 }), "reimportar no duplica");
        assert!(o.importar("a;b\n1;2", hoy).is_err());
        assert_eq!(o.importar("cliente;valor\nZed;abc\n;5\nOk;10", hoy), Ok(ResumenImport { nuevas: 1, omitidas: 2 }));
    }

    #[test]
    fn dinero_no_desborda() {
        let mut d = Datos::default();
        d.crear(fac("A", "1", "2026-12-01", "2026-12-31", i64::MAX)).unwrap();
        d.crear(fac("B", "1", "2026-12-01", "2026-12-31", i64::MAX)).unwrap();
        assert_eq!(d.por_cobrar(), i64::MAX);
    }
}
