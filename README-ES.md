<p align="center"><img src="assets/icon.png" width="96" alt="Icono de Facturalo"></p>

# Facturalo

[Web](https://eyversp.github.io/facturalo/es/) · [Descargar](https://github.com/eyversp/facturalo/releases/latest) · [Read in English](README.md)

Facturalo es una app gratuita para Windows que lleva el control de las facturas que te deben. Registra el cliente, el número, las fechas de emisión y vencimiento, el valor y los abonos, y calcula si cada factura está pendiente, pagada o vencida. Funciona sin conexión y guarda todo en tu equipo.

No emite facturas electrónicas ni es un software contable. Lleva el seguimiento de facturas que ya emitiste en otro sitio.

![Panel](assets/web/panel-claro-es.png)
![Detalle de factura](assets/web/factura-oscuro-es.png)

## Cómo funciona

Añade una factura con Ctrl+N o importa un CSV. El estado se deduce del vencimiento y de los abonos registrados, así que no hay nada que actualizar a mano. El panel suma lo que falta por cobrar, lo cobrado este mes, lo vencido y el saldo de cada cliente.

## Funciones

- Estado pendiente, pagada o vencida, calculado con fechas y abonos.
- Abonos parciales, cada uno con fecha y nota.
- Saldo por cliente, total por cobrar y cobrado del mes.
- Adjuntos de imagen o PDF: suelta el archivo en la ventana y se copia a la carpeta de la app. Quitar un adjunto nunca borra la copia.
- Búsqueda, filtros por estado y cliente, y orden por vencimiento.
- Importar y exportar CSV para Excel (se omiten duplicados por cliente y número) y copia JSON con confirmación al restaurar.
- El dinero se guarda en enteros: COP, USD, EUR o MXN.
- Español e inglés, tema claro y oscuro.
- Atajos: Ctrl+F buscar, Ctrl+N factura nueva, Esc cerrar el panel.

## Por qué Facturalo

Una hoja de cálculo puede hacerlo, pero el estado y los saldos dependen de fórmulas que escribes tú, y Google Sheets funciona sin conexión solo con la [extensión Docs Offline](https://support.google.com/docs/answer/6388102). Servicios en línea como Alegra emiten facturas electrónicas ante la DIAN, pero [no tienen plan gratuito permanente en Colombia](https://blog.alegra.com/es/cuanto-cuesta-programa-factura-electronica/) y guardan tus datos en la nube. Facturalo cubre solo el seguimiento de lo que te deben, en local y gratis. La comparativa está en la [web](https://eyversp.github.io/facturalo/es/#why).

## Privacidad y datos

Facturalo nunca se conecta a internet. Los datos están en `%APPDATA%\facturalo\datos.json` y los adjuntos en `%APPDATA%\facturalo\adjuntos`. No escribe nada más.

## Ejecutar en local

Baja el zip de la [última versión](https://github.com/eyversp/facturalo/releases/latest), descomprímelo y abre `facturalo.exe`. Para compilar desde el código, usa `start.bat` o `cargo run --release` (Rust estable).

## Compilar y probar

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

## Licencia

MIT. Consulta [LICENSE](LICENSE).
