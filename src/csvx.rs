//! CSV mínimo para Excel en español: separador «;», BOM UTF-8, comillas dobles.

pub fn escribir(filas: &[Vec<String>]) -> String {
    let mut s = String::from('\u{feff}');
    for f in filas {
        let celdas: Vec<String> = f.iter().map(|c| celda(c)).collect();
        s.push_str(&celdas.join(";"));
        s.push_str("\r\n");
    }
    s
}

fn celda(c: &str) -> String {
    // Evita que Excel ejecute «=...» como fórmula; los números negativos no se tocan.
    let c = if c.starts_with(['=', '@', '+', '\t']) { format!("'{c}") } else { c.to_string() };
    if c.contains([';', '"', '\n', '\r', ',']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c }
}

/// Detecta «;» o «,» por la primera línea.
pub fn leer(texto: &str) -> Vec<Vec<String>> {
    let t = texto.trim_start_matches('\u{feff}');
    let primera = t.lines().next().unwrap_or("");
    let sep = if primera.matches(';').count() >= primera.matches(',').count() && primera.contains(';') { ';' } else { ',' };
    let mut filas = vec![];
    let mut fila: Vec<String> = vec![];
    let mut actual = String::new();
    let mut comillas = false;
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match (c, comillas) {
            ('"', true) if it.peek() == Some(&'"') => {
                actual.push('"');
                it.next();
            }
            ('"', _) => comillas = !comillas,
            (c, false) if c == sep => fila.push(std::mem::take(&mut actual)),
            ('\r', false) => {}
            ('\n', false) => {
                fila.push(std::mem::take(&mut actual));
                if fila.iter().any(|c| !c.trim().is_empty()) {
                    filas.push(std::mem::take(&mut fila));
                } else {
                    fila.clear();
                }
            }
            (c, _) => actual.push(c),
        }
    }
    if !actual.is_empty() || !fila.is_empty() {
        fila.push(actual);
        if fila.iter().any(|c| !c.trim().is_empty()) {
            filas.push(fila);
        }
    }
    filas
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta_con_comillas_y_saltos() {
        let filas = vec![vec!["a;b".to_string(), "dice \"hola\"".into(), "dos\nlíneas".into()], vec!["1".into(), "".into(), "-5".into()]];
        assert_eq!(leer(&escribir(&filas)), filas);
    }

    #[test]
    fn lee_comas_y_protege_formulas() {
        assert_eq!(leer("a,b\r\n1,2\r\n"), vec![vec!["a", "b"], vec!["1", "2"]]);
        assert!(escribir(&[vec!["=SUM(A1)".into()]]).contains("'=SUM"));
    }
}
