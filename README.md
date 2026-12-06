<p align="center"><img src="assets/icon.png" width="96" alt="Facturalo icon"></p>

# Facturalo

[Website](https://eyversp.github.io/facturalo/) · [Download](https://github.com/eyversp/facturalo/releases/latest) · [Leer en español](README-ES.md)

Facturalo is a free Windows app that keeps track of the invoices you are owed. It records the customer, number, issue and due dates, amount and payments, and works out whether each invoice is pending, paid or overdue. It runs offline and stores everything on your computer.

It does not issue electronic invoices and it is not accounting software. It tracks invoices you have already issued elsewhere.

![Dashboard](assets/web/panel-claro-en.png)
![Invoice detail](assets/web/factura-oscuro-en.png)

## How it works

Add an invoice with Ctrl+N, or import a CSV. The status is derived from the due date and the payments recorded, so there is nothing to update by hand. The dashboard adds up what is left to collect, what was collected this month, what is overdue and the balance of each customer.

## Features

- Pending, paid and overdue status computed from dates and payments.
- Partial payments, each with a date and a note.
- Balance per customer, total to collect and collected this month.
- Image or PDF attachments: drop a file on the window and it is copied to the app folder. Removing an attachment never deletes the copy.
- Search, filters by status and customer, and sorting by due date.
- CSV import and export for Excel (duplicates by customer and number are skipped) and JSON backup with confirmation before restoring.
- Money is stored as integers: COP, USD, EUR or MXN.
- English and Spanish, light and dark themes.
- Shortcuts: Ctrl+F search, Ctrl+N new invoice, Esc close the panel.

## Why Facturalo

A spreadsheet can do this, but status and balances depend on formulas you write, and Google Sheets works offline only with the [Docs Offline extension](https://support.google.com/docs/answer/6388102). Online services such as Alegra issue electronic invoices for the Colombian tax authority, but [have no permanent free plan in Colombia](https://blog.alegra.com/es/cuanto-cuesta-programa-factura-electronica/) and keep your data in the cloud. Facturalo covers only the follow-up of what you are owed, locally and for free. The comparison is on the [website](https://eyversp.github.io/facturalo/#why).

## Privacy and data

Facturalo never connects to the internet. Data lives in `%APPDATA%\facturalo\datos.json` and attachments in `%APPDATA%\facturalo\adjuntos`. Nothing else is written.

## Run locally

Download the zip from the [latest release](https://github.com/eyversp/facturalo/releases/latest), unzip it and open `facturalo.exe`. To build from source, run `start.bat` or `cargo run --release` (Rust stable).

## Build and test

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

## License

MIT. See [LICENSE](LICENSE).
